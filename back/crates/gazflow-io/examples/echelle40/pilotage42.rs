//! Pilotage horaire optionnel de la journée R08. Toutes les pressions sont absolues.
use super::{BoundEdit, day_profile, fingerprint};
use gazflow_core::{
    network::{Network, SimulationConditions},
    result::{EosEvaluation, ModelStamp},
    transient::{
        BoundaryKnot, BoundarySchedule, TransientConfig, TransientSeries, TransientState,
        Transition, simulate,
    },
    units::{MassFlow, Pressure},
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{collections::BTreeMap, time::Instant};

#[derive(Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Action {
    delta_kg_s: BTreeMap<String, f64>,
    delta_pa: f64,
}

pub(super) fn controlled_schedule(
    conditions: &SimulationConditions,
    actions: &[Action; 24],
) -> (BoundarySchedule, Vec<f64>) {
    let mut knots = vec![BoundaryKnot {
        time_s: 0.,
        conditions: conditions.clone(),
        transition: Transition::Hold,
    }];
    let mut times = Vec::new();
    for (i, action) in actions.iter().enumerate() {
        let time_s = (i + 1) as f64 * 3600.;
        let mut next = day_profile::modulated(conditions, time_s);
        for (id, delta) in &action.delta_kg_s {
            let q = next
                .mass_injection_kg_s
                .get_mut(id)
                .unwrap_or_else(|| panic!("unknown injection {id}"));
            assert!(
                matches!(
                    id.as_str(),
                    "source_1" | "source_2" | "source_7" | "source_10"
                ) && q.kg_per_second() + delta >= 0.,
                "unsupported injection at {id}"
            );
            *q = MassFlow::from_kg_per_second(q.kg_per_second() + delta).unwrap();
        }
        let p = next.pressure_pa_abs.get_mut("source_11").unwrap();
        *p = Pressure::from_pascals(p.pascals() + action.delta_pa).unwrap();
        knots.push(BoundaryKnot {
            time_s,
            conditions: next,
            transition: Transition::Linear,
        });
        times.push(time_s);
    }
    (BoundarySchedule::new(knots).unwrap(), times)
}

/// Check both ends of each pipe and every internal face, including sign changes.
/// A bypass may carry a reverse flow even when its published lower bound is zero.
pub(super) fn original_limits(step: &mut Value, network: &Network, state: &TransientState) {
    let mut violations = Vec::new();
    for element in &network.elements {
        let link = element.link();
        let bounds = link.mass_flow_bounds_kg_s;
        let mut check = |flow: f64| {
            if bounds.min.is_some_and(|b| flow < b.kg_per_second() - 1e-8)
                || bounds.max.is_some_and(|b| flow > b.kg_per_second() + 1e-8)
            {
                violations.push((&link.id, flow));
            }
        };
        if let Some(points) = state.pipes.get(&link.id) {
            for point in points {
                check(point.mass_flow_kg_s);
            }
        } else {
            check(state.element_inlet_flow_kg_s[&link.id]);
        }
    }
    step["flow_violations_kg_s"] = json!(violations);
    for id in ["controlValve_80", "controlValve_86", "controlValve_91"] {
        step[id] = json!(state.element_inlet_flow_kg_s[id]);
    }
    step["p_source_7_pa"] = json!(state.pressure_pa_abs["source_7"]);
}

pub(super) fn annotate(
    step: &mut Value,
    network: &Network,
    adjustments: &[BoundEdit],
    state: &TransientState,
    high_nodes: usize,
) {
    let mut margins = Vec::new();
    let mut original_high = high_nodes;
    for edit in adjustments
        .iter()
        .filter(|e| e.path == "/pressure_bounds_pa_abs/max")
    {
        let p = state.pressure_pa_abs[&edit.object];
        if p > edit.before + 1. && p <= edit.after + 1. {
            original_high += 1;
        }
    }
    for n in &network.nodes {
        let pressure = state.pressure_pa_abs[&n.id];
        for (kind, margin) in [
            (
                "min",
                n.pressure_bounds_pa_abs.min.map(|b| pressure - b.pascals()),
            ),
            (
                "max",
                n.pressure_bounds_pa_abs.max.map(|b| b.pascals() - pressure),
            ),
        ] {
            if let Some(m) = margin.filter(|m| *m < 100000.) {
                margins.push((m, kind, &n.id));
            }
        }
    }
    margins.sort_by(|a, b| a.0.total_cmp(&b.0));
    step["original_high_nodes"] = json!(original_high);
    step["q_1_kg_s"] = json!(state.element_inlet_flow_kg_s["controlValve_1"]);
    step["closest_pa"] = json!(margins.into_iter().take(15).collect::<Vec<_>>());

    step["p_677_pa"] = json!(state.pressure_pa_abs["sink_677"]);
    step["p_309_pa"] = json!(state.pressure_pa_abs["sink_309"]);
}

// Résident maximal du processus sur Linux, hors compilation et essais de la sécante.
pub(super) fn peak_rss_kib() -> Option<u64> {
    let status = std::fs::read_to_string("/proc/self/status").ok()?;
    let field = status.lines().find_map(|s| s.strip_prefix("VmHWM:"))?;
    field.strip_suffix("kB")?.trim().parse().ok()
}

// Ajustement de la seule consigne à 24 h par la sécante. Repartir de 23 h
// économise le préfixe. Seul un rejeu continu peut valider une proposition.
pub(super) fn tune_terminal(
    network: &Network,
    schedule: &BoundarySchedule,
    config: &TransientConfig<'_>,
    series: &TransientSeries,
    initial_mass: f64,
) -> Value {
    let started = Instant::now();
    let at_23h = &series
        .samples
        .iter()
        .find(|s| s.time_s == 82800.)
        .unwrap()
        .values
        .state;
    let last = series.samples.last().unwrap();
    let mut previous = (0., last.values.linepack_kg - initial_mass);
    let mut offset = if previous.1 > 0. { -10000. } else { 10000. };
    let mut trials = Vec::new();
    for _ in 0..6 {
        let mut end = schedule.sample(86400.).unwrap();
        let p = end.pressure_pa_abs.get_mut("source_11").unwrap();
        *p = Pressure::from_pascals(p.pascals() + offset).unwrap();
        let suffix = BoundarySchedule::new(vec![
            BoundaryKnot {
                time_s: 0.,
                conditions: schedule.sample(82800.).unwrap(),
                transition: Transition::Hold,
            },
            BoundaryKnot {
                time_s: 3600.,
                conditions: end,
                transition: Transition::Linear,
            },
        ])
        .unwrap();
        let stamp = ModelStamp::new(
            *series.model_stamp.model_options(),
            *series.model_stamp.solver_options(),
            fingerprint(network),
            fingerprint(&suffix),
            EosEvaluation::Direct,
        )
        .unwrap();
        let result = simulate(network, &suffix, config, at_23h, 3600., stamp);
        let suffix = match result {
            Ok(s) => s,
            Err(e) => {
                trials.push(json!({"offset_pa":offset,"refusal":e}));
                break;
            }
        };
        let difference = suffix.samples.last().unwrap().values.linepack_kg - initial_mass;
        let trial = json!({"offset_pa":offset,"difference_kg":difference});
        eprintln!("AJUSTEMENT {trial}");
        trials.push(trial);
        if difference.abs() < 1e-4 || difference == previous.1 {
            break;
        }
        let next = offset - difference * (offset - previous.0) / (difference - previous.1);
        if !next.is_finite() || next.abs() > 300000. {
            break;
        }
        previous = (offset, difference);
        offset = next;
    }
    json!({"elapsed_s":started.elapsed().as_secs_f64(),"trials":trials})
}

#[cfg(test)]
mod tests {
    use super::*;
    use gazflow_core::units::{NormalVolumeFlow, ReferenceConditions};
    fn fixture() -> (SimulationConditions, [Action; 24]) {
        let mut base = SimulationConditions::default();
        base.mass_injection_kg_s.insert(
            "source_1".into(),
            MassFlow::from_kg_per_second(10.).unwrap(),
        );
        base.pressure_pa_abs.insert(
            "source_11".into(),
            Pressure::from_pascals(5_601_325.).unwrap(),
        );
        for (id, q) in [("sink_1", -10.), ("sink_2", 1.)] {
            base.normal_volume_flow.insert(
                id.into(),
                NormalVolumeFlow::from_cubic_metres_per_second(q, ReferenceConditions::default())
                    .unwrap(),
            );
        }
        let actions = std::array::from_fn(|_| Action {
            delta_kg_s: BTreeMap::new(),
            delta_pa: 0.,
        });
        (base, actions)
    }
    #[test]
    fn zero_actions_reproduce_c05_schedule() {
        let (base, actions) = fixture();
        let (actual, times) = controlled_schedule(&base, &actions);
        let (reference, expected) = day_profile::day_schedule(&base);
        assert_eq!(times, expected);
        assert_eq!(fingerprint(&actual), fingerprint(&reference));
    }

    #[test]
    fn ramp_preserves_withdrawals_and_reverse_exits() {
        let (base, mut actions) = fixture();
        actions[0].delta_kg_s.insert("source_1".into(), 6.);
        actions[0].delta_pa = 20_000.;
        let (actual, _) = controlled_schedule(&base, &actions);
        let (reference, _) = day_profile::day_schedule(&base);
        assert_eq!(actual.sample(0.).unwrap(), base);
        for t in (0..=288).map(|i| f64::from(i) * 300.) {
            assert_eq!(
                actual.sample(t).unwrap().normal_volume_flow,
                reference.sample(t).unwrap().normal_volume_flow
            );
        }
        let sample = actual.sample(1800.).unwrap();
        assert_eq!(sample.mass_injection_kg_s["source_1"].kg_per_second(), 13.);
        assert_eq!(sample.pressure_pa_abs["source_11"].pascals(), 5_611_325.);
        assert_eq!(
            actual.sample(7200.).unwrap(),
            reference.sample(7200.).unwrap()
        );
    }

    #[test]
    #[should_panic(expected = "source_1")]
    fn cannot_reverse_an_injection() {
        let (base, mut actions) = fixture();
        actions[1].delta_kg_s.insert("source_1".into(), -11.);
        controlled_schedule(&base, &actions);
    }
    #[test]
    fn incomplete_schedule_is_rejected() {
        let (_, actions) = fixture();
        let v = json!(&actions[..23]);
        assert!(serde_json::from_value::<[Action; 24]>(v).is_err());
    }
}
