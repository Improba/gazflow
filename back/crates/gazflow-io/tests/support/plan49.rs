//! R11 on the existing B14 GasLib-40 domain, with a single physical timeline.
use super::*;

const PLAN: Horizon = Horizon {
    hours: 49,
    cut_s: 25. * HOUR,
};

fn calendar() -> Value {
    json!({
        "zone": "Europe/Paris", "local_cutoff": "06:00",
        "start_utc": "2025-10-25T04:00:00Z", "j1_utc": "2025-10-26T05:00:00Z",
        "end_utc": "2025-10-27T05:00:00Z", "decision_s": PLAN.cut_s,
        "hours": [25, 24], "duration_s": PLAN.seconds(),
        "knots_s": (0..=PLAN.hours).map(|h| h as f64 * HOUR).collect::<Vec<_>>(),
    })
}

fn factor(t: f64) -> f64 {
    let phase = if t < PLAN.cut_s {
        t / PLAN.cut_s
    } else {
        (t - PLAN.cut_s) / (PLAN.seconds() - PLAN.cut_s)
    };
    1. + 0.01 * (std::f64::consts::TAU * phase).sin()
}

fn reference_plan(base: &SimulationConditions) -> Result<BoundarySchedule> {
    let mut knots = Vec::new();
    for h in 0..=PLAN.hours {
        let time_s = h as f64 * HOUR;
        let mut conditions = base.clone();
        for flow in conditions.mass_injection_kg_s.values_mut() {
            if flow.kg_per_second() < 0. {
                *flow = MassFlow::from_kg_per_second(factor(time_s) * flow.kg_per_second())?;
            }
        }
        knots.push(BoundaryKnot {
            time_s,
            conditions,
            transition: if h == 0 {
                Transition::Hold
            } else {
                Transition::Linear
            },
        });
    }
    Ok(BoundarySchedule::new(knots)?)
}

fn prepare(
    network: &Network,
    base: &SimulationConditions,
) -> Result<(BoundarySchedule, BoundarySchedule, Demand, Value)> {
    let a = reference_plan(base)?;
    let b = alternative(&a, PLAN)?;
    let nominal_kg = nominations(&a, &b, network, PLAN)?;
    let anchor = base
        .pressure_pa_abs
        .get("source_1")
        .context("ancre source_1 absente")?;
    ensure!(
        base.pressure_pa_abs.len() == 1 && anchor.pascals() == 6_000_000.,
        "ancre B14 différente"
    );
    let imposed_injection_kg_s: BTreeMap<_, _> = base
        .mass_injection_kg_s
        .iter()
        .filter(|(_, flow)| flow.kg_per_second() > 0.)
        .map(|(id, flow)| (id, flow.kg_per_second()))
        .collect();
    let mut withdrawal_kg_s: Demand = nominal_kg
        .keys()
        .map(|id| (id.clone(), Vec::new()))
        .collect();
    for h in 0..=PLAN.hours {
        let current = a.sample(h as f64 * HOUR)?;
        for (id, values) in &mut withdrawal_kg_s {
            values.push(-current.mass_injection_kg_s[id].kg_per_second());
        }
    }
    let nomination = workspace::data_dir().join("GasLib-40.scn");
    let input = json!({
        "network_sha256": hash(network), "calendar": calendar(),
        "source_nomination": {"file": "GasLib-40.scn", "sha256": Fingerprint::from_bytes(&fs::read(nomination)?),
            "fraction": 0.4, "profile": "nominal_linear_hourly_1pct_per_gas_day"},
        "anchor": {"node":"source_1", "pa_abs": anchor.pascals()},
        "imposed_injection_kg_s": imposed_injection_kg_s,
        "base_conditions_sha256": hash(base), "schedule_sha256": {"A": hash(&a), "B": hash(&b)},
        "command": {"station":CS, "configuration":"config_1", "machine":"compressor_4",
            "rpm":{"A":[7000,7000],"B":[7000,6500]}, "ramp_end_s":PLAN.cut_s + HOUR},
        "withdrawal_knots_kg_s": withdrawal_kg_s, "nominal_kg": nominal_kg,
        "cost": {"status":"unavailable", "purchase_eur_per_kg":null, "amount_eur":null,
            "reason":"price_and_supply_provenance_unavailable_at_pressure_anchor"},
    });
    Ok((a, b, nominal_kg, input))
}

#[test]
fn physical_grid_and_unchanged_boundary() {
    assert_eq!(PLAN.seconds(), 176_400.);
    assert_eq!(PLAN.steps(), 588);
    for t in [0., PLAN.cut_s, PLAN.seconds()] {
        assert_eq!(factor(t), 1.);
    }
    assert_eq!(rpm(PLAN.cut_s, true, PLAN), 7000.);
    assert_eq!(rpm(PLAN.cut_s + HOUR / 2., true, PLAN), 6750.);
    assert_eq!(rpm(PLAN.seconds(), true, PLAN), 6500.);
    let prefix = json!({"prefix": "identical", "steps": 300, "end_s": PLAN.cut_s});
    assert!(same_prefix(&prefix, &prefix, PLAN).is_ok());
    assert!(same_prefix(&prefix, &prefix, DAY).is_err());
}

#[test]
fn export_inputs() -> Result<()> {
    let (network, base) = inputs(40, 45, "nominal")?;
    let (a, b, _, input) = prepare(&network, &base)?;
    for step in 0..=PLAN.steps() {
        let t = step as f64 * IMPOSED_STEP_SECONDS;
        let expected = a.sample(t)?;
        let mut candidate = b.sample(t)?;
        if t <= PLAN.cut_s {
            assert_eq!(candidate, expected);
        }
        let speed = command(&mut candidate)?;
        assert!((*speed - rpm(t, true, PLAN) / 60.).abs() < 1e-10);
        *speed = 7000. / 60.;
        assert_eq!(candidate, expected);
    }
    println!(
        "PLAN49-INPUT {}",
        json!({"protocol":"gazflow-plan49/v1", "inputs":input})
    );
    Ok(())
}

fn experiment() -> Result<(Value, Result<()>)> {
    let (network, base) = inputs(40, 45, "nominal")?;
    let (a, b, demand, input) = prepare(&network, &base)?;
    let (initial, opening, a, b) = run_pair(&network, &base, &a, &b, &demand, PLAN)?;
    let admissibility = verify_common_service(&demand, &a, &b, PLAN);
    Ok((
        json!({"inputs":input, "initial_sha256":initial, "opening_kg":opening, "A":a, "B":b}),
        admissibility,
    ))
}

#[test]
#[ignore = "Two independent trajectories, each integrated continuously over 49 h on GasLib-40"]
fn run_plan49() -> Result<()> {
    let (evidence, admissibility) = match experiment() {
        Ok(report) => report,
        Err(error) => (json!({"setup_error":format!("{error:#}")}), Err(error)),
    };
    let reason = admissibility
        .as_ref()
        .err()
        .map(|error| format!("{error:#}"));
    println!(
        "PLAN49-RUN {}",
        json!({"protocol":"gazflow-plan49/v1", "evidence":evidence,
        "checks":if reason.is_some() { "refused" } else { "complete" }, "reason":reason})
    );
    admissibility
}
