//! Two prespecified CS4 commands. The physical experiment is opt-in.
use super::*;
use gazflow_core::elements::station::law::StationEquation;
use serde::Serialize;

#[path = "plan49.rs"]
mod plan49;

#[test]
fn commands_do_not_change_any_nomination_or_the_morning() -> Result<()> {
    let (_, base) = inputs(40, 45, "nominal")?;
    let a = schedule(&base, "nominal")?;
    let b = alternative(&a, DAY)?;
    for tick in 0..=288 {
        let t = f64::from(tick) * 300.;
        let expected = a.sample(t)?;
        let mut candidate = b.sample(t)?;
        if t <= CUT {
            assert_eq!(candidate, expected);
        }
        let speed = command(&mut candidate)?;
        assert!((*speed - rpm(t, true, DAY) / 60.).abs() < 1e-10);
        *speed = 7000. / 60.;
        assert_eq!(candidate, expected);
    }
    Ok(())
}

#[test]
fn missing_or_compensated_service_cannot_establish_a_preference() {
    let demand = BTreeMap::from([("x".into(), vec![1.; 24]), ("y".into(), vec![1.; 24])]);
    let a = BTreeMap::from([
        ("x".into(), vec![Some(1.); 24]),
        ("y".into(), vec![Some(1.); 24]),
    ]);
    assert!(check_service(&demand, &a, &a).is_ok());
    let mut b = a.clone();
    b.get_mut("x").unwrap()[9] = None;
    assert!(check_service(&demand, &a, &b).is_err());
    b.get_mut("x").unwrap()[9] = Some(1.01);
    b.get_mut("y").unwrap()[9] = Some(0.99);
    assert!(check_service(&demand, &a, &b).is_err());
    let mut c = a.clone();
    let mut d = a.clone();
    c.get_mut("x").unwrap()[4] = Some(1. + 0.75e-6);
    d.get_mut("x").unwrap()[4] = Some(1. - 0.75e-6);
    assert!(check_service(&demand, &c, &d).is_err());
}

#[test]
fn opposite_pointwise_errors_fail_even_within_each_setpoint_tolerance() {
    let times: Vec<_> = (1..=288)
        .map(|i| f64::from(i) * IMPOSED_STEP_SECONDS)
        .collect();
    let demand = BTreeMap::from([("x".into(), vec![3600.; 24])]);
    let reference = BTreeMap::from([("x".into(), vec![Some(1.); 288])]);
    let mut a = reference.clone();
    let mut b = reference.clone();
    a.get_mut("x").unwrap()[153] = Some(1. + 0.75e-8);
    b.get_mut("x").unwrap()[153] = Some(1. - 0.75e-8);
    assert!(check_flows(&demand, &times, &a, &times, &reference, DAY).is_ok());
    assert!(check_flows(&demand, &times, &b, &times, &reference, DAY).is_ok());
    assert!(check_flows(&demand, &times, &a, &times, &b, DAY).is_err());
    b.get_mut("x").unwrap()[153] = None;
    assert!(check_flows(&demand, &times, &a, &times, &b, DAY).is_err());
    assert!(check_flows(&demand, &times, &a, &times[1..], &reference, DAY).is_err());
}

#[test]
fn no_credit_for_drawdown_overlap_or_incomplete_fuel() {
    let low = Some([9., 10., 9.5]);
    let high = Some([11., 12., 11.5]);
    assert_eq!(preference(100., [101., 102.], [high, low]).unwrap(), "B");
    assert_eq!(preference(100., [102., 102.], [low, high]).unwrap(), "A");
    assert!(preference(100., [101., 100.99999], [high, low]).is_err());
    assert!(preference(100., [99., 102.], [high, low]).is_err());
    assert!(preference(100., [101., 102.], [None, low]).is_err());
    assert!(preference(100., [101., 102.], [Some([10., 11., 10.5]), low]).is_err());
}

#[test]
fn a_changed_prefix_or_replay_blocks_ranking() {
    let a = json!({"prefix":"a","steps":144,"end_s":CUT});
    let b = json!({"prefix":"b","steps":144,"end_s":CUT});
    assert!(same_prefix(&a, &a, DAY).is_ok());
    assert!(same_prefix(&a, &b, DAY).is_err());
    let prior = format!(
        "test pair40::compare_days ... B14-PAIR40 {}",
        json!({"evidence":a, "replay":"pending"})
    );
    assert!(match_log(&prior, &a).is_ok());
    assert!(match_log(&prior, &b).is_err());
    assert!(match_log("", &a).is_err());
    assert!(match_log(&format!("{prior}\n{prior}"), &a).is_err());
}

const CS: &str = "compressorStation_4";
const CUT: f64 = 43_200.;
const HOUR: f64 = 3600.;
const MASS_KG: f64 = 1e-6;
const FLOW_KG_S: f64 = 1e-8;
type Demand = BTreeMap<String, Vec<f64>>;
type Measured = BTreeMap<String, Vec<Option<f64>>>;
type Withdrawals = BTreeMap<String, Vec<Option<f64>>>;

#[derive(Clone, Copy)]
struct Horizon {
    hours: usize,
    cut_s: f64,
}

impl Horizon {
    fn seconds(self) -> f64 {
        self.hours as f64 * HOUR
    }

    fn steps(self) -> usize {
        (self.seconds() / IMPOSED_STEP_SECONDS) as usize
    }
}

const DAY: Horizon = Horizon {
    hours: 24,
    cut_s: CUT,
};

fn hash(value: impl Serialize) -> Fingerprint {
    Fingerprint::from_bytes(&serde_json::to_vec(&value).expect("serializable B14 evidence"))
}

fn rpm(time: f64, changed: bool, horizon: Horizon) -> f64 {
    if changed {
        7000. - 500. * ((time - horizon.cut_s) / HOUR).clamp(0., 1.)
    } else {
        7000.
    }
}

fn command(c: &mut SimulationConditions) -> Result<&mut f64> {
    if let Some(StationControl::InService(s)) = c.stations.get_mut(CS)
        && s.configuration_id == "config_1"
        && let StationSetpoint::SpeedPerS { machine_id, value } = &mut s.setpoint
        && machine_id == "compressor_4"
    {
        return Ok(value);
    }
    anyhow::bail!("commande CS4 absente")
}

fn alternative(a: &BoundarySchedule, horizon: Horizon) -> Result<BoundarySchedule> {
    let mut knots = Vec::new();
    for h in 0..=horizon.hours {
        let time_s = h as f64 * HOUR;
        let mut conditions = a.sample(time_s)?;
        let speed = command(&mut conditions)?;
        ensure!(*speed == 7000. / 60., "référence CS4 différente");
        *speed = rpm(time_s, true, horizon) / 60.;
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

fn nominations(
    a: &BoundarySchedule,
    b: &BoundarySchedule,
    network: &Network,
    horizon: Horizon,
) -> Result<Demand> {
    let mut demand: Demand = (1..=29)
        .map(|i| (format!("sink_{i}"), vec![0.; horizon.hours]))
        .collect();
    let mut previous = a.sample(0.)?;
    for h in 0..=horizon.hours {
        let time = h as f64 * HOUR;
        let expected = a.sample(time)?;
        let mut plan = b.sample(time)?;
        network.validate_simulation(&plan)?;
        let speed = command(&mut plan)?;
        ensure!(
            *speed == rpm(time, true, horizon) / 60.,
            "consigne CS4 différente à {time}"
        );
        *speed = 7000. / 60.;
        ensure!(plan == expected, "autre commande modifiée à {time}");
        if h > 0 {
            for (id, masses) in &mut demand {
                let left = previous.mass_injection_kg_s[id].kg_per_second();
                let right = expected.mass_injection_kg_s[id].kg_per_second();
                ensure!(left < 0. && right < 0., "soutirage attendu pour {id}");
                masses[h - 1] = -0.5 * HOUR * (left + right);
            }
        }
        previous = expected;
    }
    Ok(demand)
}

fn check_service(demand: &Demand, a: &Measured, b: &Measured) -> Result<()> {
    ensure!(
        a.keys().eq(demand.keys()) && b.keys().eq(demand.keys()),
        "liste des clients"
    );
    for (id, target) in demand {
        ensure!(
            a[id].len() == target.len() && b[id].len() == target.len(),
            "créneaux manquants pour {id}"
        );
        for (h, mass) in target.iter().enumerate() {
            let (Some(x), Some(y)) = (a[id][h], b[id][h]) else {
                anyhow::bail!("masse absente pour {id} à {} h", h + 1)
            };
            ensure!(
                (x - mass).abs() <= MASS_KG
                    && (y - mass).abs() <= MASS_KG
                    && (x - y).abs() <= MASS_KG,
                "service différent pour {id} à {} h",
                h + 1
            );
        }
    }
    Ok(())
}

fn check_flows(
    demand: &Demand,
    times: &[f64],
    a: &Withdrawals,
    other_times: &[f64],
    b: &Withdrawals,
    horizon: Horizon,
) -> Result<()> {
    ensure!(
        times == other_times
            && times.len() == horizon.steps()
            && times
                .iter()
                .enumerate()
                .all(|(i, t)| *t == (i + 1) as f64 * IMPOSED_STEP_SECONDS),
        "les deux séries de débits doivent couvrir {} fins de pas de 300 s",
        horizon.steps()
    );
    ensure!(
        a.keys().eq(demand.keys()) && b.keys().eq(demand.keys()),
        "liste des clients des débits"
    );
    for id in demand.keys() {
        ensure!(
            a[id].len() == times.len() && b[id].len() == times.len(),
            "série de débits incomplète pour {id}"
        );
        for (i, t) in times.iter().enumerate() {
            let (Some(x), Some(y)) = (a[id][i], b[id][i]) else {
                anyhow::bail!("débit absent pour {id} à {t} s")
            };
            ensure!(
                x > 0. && y > 0. && (x - y).abs() <= FLOW_KG_S,
                "débits différents pour {id} à {t} s ({x} et {y} kg/s)"
            );
        }
    }
    Ok(())
}

fn preference(
    opening: f64,
    closing: [f64; 2],
    fuels: [Option<[f64; 3]>; 2],
) -> Result<&'static str> {
    ensure!(
        opening.is_finite()
            && opening > 0.
            && closing.iter().all(|x| x.is_finite() && *x >= opening),
        "stock terminal inférieur au départ ou absent"
    );
    let [Some(a), Some(b)] = fuels else {
        anyhow::bail!("combustible incomplet")
    };
    ensure!(
        a.iter().chain(&b).all(|x| x.is_finite() && *x > 0.),
        "combustible invalide"
    );
    let lower = |x: [f64; 3], y: [f64; 3]| x.iter().all(|u| y.iter().all(|v| u < v));
    let winner = if lower(a, b) {
        0
    } else if lower(b, a) {
        1
    } else {
        anyhow::bail!("estimations du combustible non séparées")
    };
    ensure!(
        closing[winner] >= closing[1 - winner],
        "stock final moindre avec moins de combustible"
    );
    Ok(["A", "B"][winner])
}

fn same_prefix(a: &Value, b: &Value, horizon: Horizon) -> Result<()> {
    ensure!(
        a == b
            && a["steps"]
                .as_u64()
                .is_some_and(|n| n as f64 >= horizon.cut_s / IMPOSED_STEP_SECONDS)
            && a["end_s"] == horizon.cut_s
            && a["prefix"].is_string(),
        "préfixes différents ou incomplets à {} s",
        horizon.cut_s
    );
    Ok(())
}

fn match_log(raw: &str, evidence: &Value) -> Result<()> {
    let mut rows = raw.lines().filter_map(|line| {
        line.strip_prefix("test pair40::compare_days ... ")
            .unwrap_or(line)
            .strip_prefix("B14-PAIR40 ")
    });
    let prior: Value = serde_json::from_str(rows.next().context("premier passage absent")?)?;
    ensure!(
        rows.next().is_none() && prior["replay"] == "pending" && prior["evidence"] == *evidence,
        "premier passage ambigu ou différent"
    );
    Ok(())
}

fn fuel_rate(h: &SteadyResult, required_rpm: f64) -> Option<f64> {
    let s = h.compressor_stations.get(CS)?;
    let [m] = s.machines.as_slice() else {
        return None;
    };
    if s.mode != StationMode::Compression
        || s.active_equation != StationEquation::Setpoint
        || s.configuration_id.as_deref() != Some("config_1")
        || m.machine_id != "compressor_4"
        || !m.speed_per_s.is_finite()
        || (60. * m.speed_per_s - required_rpm).abs() > 11600. * 1e-8
        || !s.fuel_kg_s.is_finite()
        || s.fuel_kg_s <= 0.
        || h.compressor_stations.len() != 6
        || h.compressor_stations
            .iter()
            .any(|(id, r)| id != CS && (r.mode != StationMode::Bypass || r.fuel_kg_s != 0.))
    {
        return None;
    }
    Some(s.fuel_kg_s)
}

#[derive(Serialize)]
struct Day {
    stamp: ModelStamp,
    prefix: Value,
    trace_sha256: Fingerprint,
    outcome: Value,
    balance: Value,
    failures: BTreeMap<String, f64>,
    margins: BTreeMap<String, (f64, f64)>,
    boundary_kg: Option<f64>,
    residual_kg: Option<f64>,
    final_kg: Option<f64>,
    measured_kg: Measured,
    covered_slots: usize,
    max_flow_error_kg_s: f64,
    accepted_times_s: Vec<f64>,
    withdrawal_kg_s: Withdrawals,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    supply_samples: Vec<Value>,
    fuel_samples_s_kg_s: Vec<(f64, Option<f64>)>,
    // Left, right, trapezoid. A partial run never publishes a daily estimate.
    fuel_kg: Option<[f64; 3]>,
}

struct Start<'a> {
    network: &'a Network,
    base: &'a SimulationConditions,
    initial: &'a TransientState,
    steady: &'a SteadyResult,
    opening: f64,
    demand: &'a Demand,
}

impl Start<'_> {
    fn run(
        &self,
        config: &TransientConfig<'_>,
        plan: &BoundarySchedule,
        changed: bool,
        horizon: Horizon,
    ) -> Result<Day> {
        let n = self.network;
        let duration = horizon.seconds();
        let expected_steps = horizon.steps();
        let stamp = ModelStamp::new(
            model(),
            day_solver(),
            hash(n),
            hash(plan),
            EosEvaluation::Direct,
        )?;
        let mut balance = TransientBalance::new(n, 0., duration, self.initial, Some(self.opening))?;
        let mut checks = Checks::default();
        checks.observe(n, self.base, self.initial, self.steady, 0.);
        let mut trace = Vec::new();
        let mut prefix = Vec::new();
        let mut prefix_end = 0.;
        let mut measured: Measured = self
            .demand
            .keys()
            .map(|id| (id.clone(), vec![Some(0.); horizon.hours]))
            .collect();
        let mut worst = 0f64;
        let mut accepted_times_s = Vec::new();
        let mut withdrawal_kg_s: Withdrawals = self
            .demand
            .keys()
            .map(|id| (id.clone(), Vec::with_capacity(expected_steps)))
            .collect();
        let mut previous = 0.;
        let initial_rate = fuel_rate(self.steady, 7000.);
        let mut supply_samples = Vec::new();
        plan49::record_supply(
            &mut supply_samples,
            horizon,
            0.,
            self.steady,
            self.initial,
            self.opening,
        );
        let mut rates = vec![(0., initial_rate)];
        let mut fuel = initial_rate.map(|q| (q, 0., 0.));
        let mut closing = None;
        let mut boundary = None;
        let mut residual = None;
        let run = simulate_observed_with_diagnostics(
            n,
            plan,
            config,
            self.initial,
            duration,
            stamp.clone(),
            |sample| {
                let t = sample.time_s;
                let v = &sample.values;
                let h = &v.hydraulics;
                let dt = t - previous;
                checks.require(
                    balance.observe_accepted(sample).is_ok(),
                    "balance".into(),
                    t,
                );
                checks.require(
                    dt > 0. && dt <= IMPOSED_STEP_SECONDS,
                    "step_length".into(),
                    t,
                );
                let accepted = hash((t, &v.state, &h.compressor_stations));
                if t <= horizon.cut_s {
                    prefix_end = t;
                    prefix.push(accepted.clone());
                }
                trace.push(accepted);
                accepted_times_s.push(t);
                for (id, series) in &mut withdrawal_kg_s {
                    let q = h
                        .net_injection_kg_s
                        .get(id)
                        .filter(|q| sample.detailed && q.is_finite())
                        .map(|q| -q);
                    series.push(q);
                }
                let complete = sample.detailed
                    && h.compressor_stations.keys().eq(self.base.stations.keys())
                    && n.nodes
                        .iter()
                        .all(|node| h.net_injection_kg_s.contains_key(&node.id))
                    && previous < t
                    && t <= duration;
                if !complete {
                    checks.require(false, "sample".into(), t);
                    fuel = None;
                    return;
                }
                let stock = checks.observe(n, self.base, &v.state, h, t);
                plan49::record_supply(&mut supply_samples, horizon, t, h, &v.state, stock);
                checks.require(
                    (stock - v.linepack_kg).abs() <= 1e-10 * stock,
                    "inventory".into(),
                    t,
                );
                let rate = fuel_rate(h, rpm(t, changed, horizon));
                rates.push((t, rate));
                fuel = fuel
                    .zip(rate)
                    .map(|((q, left, right), p)| (p, left + dt * q, right + dt * p));
                checks.require(fuel.is_some(), "station_command_or_fuel".into(), t);
                let hour = (previous / HOUR) as usize;
                checks.require(t <= (hour + 1) as f64 * HOUR, "hour_boundary".into(), t);
                let current = plan.sample(t).ok();
                for (id, masses) in &mut measured {
                    let error = current
                        .as_ref()
                        .and_then(|c| c.mass_injection_kg_s.get(id))
                        .zip(h.net_injection_kg_s.get(id))
                        .map(|(expected, q)| (q - expected.kg_per_second()).abs());
                    checks.require(
                        error.is_some_and(|e| e <= FLOW_KG_S),
                        format!("{id}/flow_error"),
                        t,
                    );
                    if let Some(e) = error {
                        worst = worst.max(e);
                    }
                    masses[hour] = masses[hour]
                        .zip(v.exit_mass_kg.as_ref().and_then(|m| m.get(id)))
                        .map(|(sum, kg)| sum + kg)
                        .filter(|kg| kg.is_finite());
                    if t == (hour + 1) as f64 * HOUR {
                        checks.require(
                            masses[hour]
                                .is_some_and(|x| (x - self.demand[id][hour]).abs() <= MASS_KG),
                            format!("{id}/hourly_mass"),
                            t,
                        );
                    }
                }
                previous = t;
                if t == duration {
                    closing = Some(v.linepack_kg);
                }
                boundary = Some(v.state.cumulative_boundary_mass_kg);
                residual = Some(v.state.cumulative_balance_error_kg);
            },
        );
        let outcome = match run {
            Ok(series) => {
                checks.require(
                    series.initial_equilibrium.is_equilibrium,
                    "initial_equilibrium".into(),
                    0.,
                );
                checks.require(
                    series.accepted_steps >= expected_steps && series.accepted_steps == trace.len(),
                    "accepted_steps".into(),
                    previous,
                );
                json!({"equilibrium":series.initial_equilibrium,"stages":series.implicit_stages,
                    "euler_steps":series.restart_euler_steps,"reductions":series.step_reductions,
                    "rejected":series.rejected_steps})
            }
            Err(e) => {
                checks.require(false, "interrupted".into(), previous);
                json!({"error":format!("{:?}",e.error),"diagnostics":e.diagnostics})
            }
        };
        let report = balance.summary();
        let steps = report.accepted_steps;
        let obs = &report.accepted;
        checks.require(
            steps >= expected_steps
                && report.last_accepted_time_s == Some(duration)
                && [
                    &obs.node_pressure_pa_abs,
                    &obs.element_inlet_flow_kg_s,
                    &obs.pipe_pressure_pa_abs,
                    &obs.pipe_flow_kg_s,
                    &obs.pipe_outlet_flow_kg_s,
                    &obs.linepack_kg,
                ]
                .iter()
                .all(|x| x.coverage.complete == steps)
                && report.residual.coverage.complete == steps,
            "coverage".into(),
            previous,
        );
        checks.require(
            report.stations.get(CS).is_some_and(|s| {
                !s.margins.is_empty()
                    && s.margins.iter().all(|m| {
                        m.observed_steps == steps && m.violated_steps == 0 && m.min_si.is_finite()
                    })
            }),
            "station_limits".into(),
            previous,
        );
        checks.require(
            residual
                .zip(report.residual.signed_kg)
                .is_some_and(|(x, y)| {
                    x.abs() <= day_profile::CUMULATIVE_BALANCE_TOLERANCE_KG
                        && (x - y).abs() <= 1e-12
                        && report
                            .residual
                            .absolute_kg
                            .is_some_and(|z| z.is_finite() && z >= y.abs())
                }),
            "mass_residual".into(),
            previous,
        );
        checks.require(
            closing.zip(boundary).is_some_and(|(end, net)| {
                (end - self.opening - net).abs() <= 1e-7 + 1e-10 * self.opening
            }),
            "stock_balance".into(),
            previous,
        );
        checks.require(
            closing.is_some_and(|end| end >= self.opening),
            "terminal_stock".into(),
            previous,
        );
        for masses in measured.values_mut() {
            for (hour, mass) in masses.iter_mut().enumerate() {
                if previous < (hour + 1) as f64 * HOUR {
                    *mass = None;
                }
            }
        }
        let covered_slots = measured.values().flatten().filter(|x| x.is_some()).count();
        Ok(Day {
            stamp,
            prefix: json!({"prefix":hash(&prefix),"steps":prefix.len(),"end_s":prefix_end}),
            trace_sha256: hash(trace),
            outcome,
            balance: json!(report),
            failures: checks.failures,
            margins: checks.margins,
            boundary_kg: boundary,
            residual_kg: residual,
            final_kg: closing,
            measured_kg: measured,
            covered_slots,
            max_flow_error_kg_s: worst,
            accepted_times_s,
            withdrawal_kg_s,
            supply_samples,
            fuel_samples_s_kg_s: rates,
            fuel_kg: closing.and(fuel).map(|(_, l, r)| [l, r, 0.5 * (l + r)]),
        })
    }
}

fn verify_common_service(demand: &Demand, a: &Day, b: &Day, horizon: Horizon) -> Result<()> {
    same_prefix(&a.prefix, &b.prefix, horizon)?;
    ensure!(
        a.stamp != b.stamp && a.trace_sha256 != b.trace_sha256,
        "commandes ou traces identiques"
    );
    ensure!(
        a.failures.is_empty() && b.failures.is_empty(),
        "refus dans A.failures ou B.failures"
    );
    check_service(demand, &a.measured_kg, &b.measured_kg)?;
    check_flows(
        demand,
        &a.accepted_times_s,
        &a.withdrawal_kg_s,
        &b.accepted_times_s,
        &b.withdrawal_kg_s,
        horizon,
    )
}

fn eligible(demand: &Demand, opening: f64, a: &Day, b: &Day) -> Result<&'static str> {
    verify_common_service(demand, a, b, DAY)?;
    let closing = [
        a.final_kg.context("stock A absent")?,
        b.final_kg.context("stock B absent")?,
    ];
    preference(opening, closing, [a.fuel_kg, b.fuel_kg])
}

fn run_pair(
    network: &Network,
    base: &SimulationConditions,
    a: &BoundarySchedule,
    b: &BoundarySchedule,
    demand: &Demand,
    horizon: Horizon,
) -> Result<(Fingerprint, f64, Day, Day)> {
    let eos = gas()?;
    let composition = Composition::pure(Component::Methane);
    let mut hydraulic = SteadyConfig::new(&eos, &composition, Temperature::from_kelvin(T_K)?);
    hydraulic.max_cell_length_m = Some(MAX_CELL_M);
    let mut config = TransientConfig::new(hydraulic);
    config.retain_outputs_only = true;
    config.measure_exit_masses = true;
    let solver = day_solver();
    let stamp = ModelStamp::new(
        model(),
        SolverOptions {
            relative_tolerance: solver.relative_tolerance,
            continuity_tolerance: solver.continuity_tolerance,
            ..SolverOptions::default()
        },
        hash(network),
        hash(base),
        EosEvaluation::Direct,
    )?;
    let steady = steady::solve(network, base, &config.hydraulic, None, stamp).context("steady")?;
    let initial = initial_state(network, &config, &steady)?;
    let opening = Checks::default().observe(network, base, &initial, steady.values(), 0.);
    let start = Start {
        network,
        base,
        initial: &initial,
        steady: steady.values(),
        opening,
        demand,
    };
    let first = start.run(&config, a, false, horizon)?;
    let second = start.run(&config, b, true, horizon)?;
    Ok((hash(&initial), opening, first, second))
}

fn experiment() -> Result<(Value, Result<&'static str>)> {
    let (network, base) = inputs(40, 45, "nominal")?;
    let a = schedule(&base, "nominal")?;
    let b = alternative(&a, DAY)?;
    let demand = nominations(&a, &b, &network, DAY)?;
    let (initial, opening, first, second) = run_pair(&network, &base, &a, &b, &demand, DAY)?;
    let verdict = eligible(&demand, opening, &first, &second);
    Ok((
        json!({"protocol":"b14-pair40/v1","cut_s":CUT,"ramp_end_s":CUT+HOUR,
        "rpm":{"A":[7000,7000],"B":[7000,6500]},"initial_sha256":initial,
        "nominal_kg":demand,"opening_kg":opening,"fuel_methods":["left","right","trapezoid"],
        "A":first,"B":second}),
        verdict,
    ))
}

#[test]
#[ignore = "Two full GasLib-40 days, repeat in another process with GAZFLOW_PAIR40_FIRST_LOG"]
fn compare_days() -> Result<()> {
    let (evidence, candidate) = match experiment() {
        Ok(pair) => pair,
        Err(error) => (json!({"setup_error":format!("{error:#}")}), Err(error)),
    };
    let comparison = std::env::var_os("GAZFLOW_PAIR40_FIRST_LOG").map(|path| {
        let log = fs::read_to_string(path).context("journal du premier passage")?;
        match_log(&log, &evidence)
    });
    let replay = match &comparison {
        Some(Ok(())) => "matched",
        Some(Err(_)) => "invalid",
        None => "pending",
    };
    let selection = if replay == "matched" {
        candidate.as_ref().ok().copied()
    } else {
        None
    };
    let reason = candidate.as_ref().err().map(|e| format!("{e:#}"));
    let replay_error = comparison
        .as_ref()
        .and_then(|r| r.as_ref().err())
        .map(|e| format!("{e:#}"));
    println!(
        "B14-PAIR40 {}",
        json!({"evidence":evidence,"replay":replay,
        "preferred":selection,"reason":reason,"replay_error":replay_error})
    );
    comparison.transpose()?;
    candidate?;
    Ok(())
}
