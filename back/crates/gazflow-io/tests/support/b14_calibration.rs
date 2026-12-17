//! Separate B14 screening. No 24-hour trajectory is used to select the settings.
use super::*;
use gazflow_core::elements::station::law::StationEquation;

const CS1: &str = "CS01_entry03_N01";
const CS2: &str = "CS02_N04_N05";
const CS4: &str = "compressorStation_4";

#[derive(Clone, Copy, Debug, serde::Serialize)]
struct Candidate {
    pressure_bar: f64,
    factor: f64,
    rpm1: u32,
    rpm2: u32,
}

impl Candidate {
    fn settings(self, n: usize, base: &SimulationConditions) -> Result<SimulationConditions> {
        let mut c = base.clone();
        let anchor = if n == 11 { "entry01" } else { "source_1" };
        *c.pressure_pa_abs
            .get_mut(anchor)
            .context("pressure anchor")? = Pressure::from_bar_abs(self.pressure_bar)?;
        for (id, q) in &mut c.mass_injection_kg_s {
            if n == 11 && id == "entry02" {
                continue;
            }
            *q = MassFlow::from_kg_per_second(q.kg_per_second() * self.factor)?;
        }
        for (id, command) in &mut c.stations {
            if let StationControl::InService(service) = command {
                let rpm = match id.as_str() {
                    CS1 => self.rpm1,
                    CS2 | CS4 => self.rpm2,
                    _ => anyhow::bail!("unexpected station"),
                };
                ensure!(rpm != 0, "missing speed");
                let StationSetpoint::SpeedPerS { value, .. } = &mut service.setpoint else {
                    anyhow::bail!("speed required")
                };
                *value = f64::from(rpm) / 60.;
            }
        }
        Ok(c)
    }
}

fn candidates(n: usize, outage: bool) -> Vec<Candidate> {
    let mut list = Vec::new();
    if n == 11 {
        let pressures: &[f64] = if outage {
            &[60., 63., 65., 67., 69.]
        } else {
            &[59., 60., 61.5]
        };
        let speeds: &[u32] = if outage { &[0] } else { &[3900, 4100] };
        for pressure_bar in pressures.iter().copied() {
            for factor in [1., 0.98, 0.96, 0.94] {
                for &rpm1 in speeds {
                    for rpm2 in [5500, 5200, 4900] {
                        list.push(Candidate {
                            pressure_bar,
                            factor,
                            rpm1,
                            rpm2,
                        });
                    }
                }
            }
        }
    } else {
        for rpm2 in [7000, 6500, 7500] {
            for factor in [1., 0.95] {
                list.push(Candidate {
                    pressure_bar: 60.,
                    factor,
                    rpm1: 0,
                    rpm2,
                });
            }
        }
    }
    list
}

fn screen(network: &Network, c: &SimulationConditions, solver: SolverOptions) -> Result<Value> {
    screen_with_origin(network, c, solver, None)
}

fn screen_with_origin(
    network: &Network,
    c: &SimulationConditions,
    solver: SolverOptions,
    origin: Option<&SimulationConditions>,
) -> Result<Value> {
    let eos = gas()?;
    let mixture = Composition::pure(Component::Methane);
    let mut hydraulic = SteadyConfig::new(&eos, &mixture, Temperature::from_kelvin(T_K)?);
    hydraulic.max_cell_length_m = Some(MAX_CELL_M);
    let config = TransientConfig::new(hydraulic);
    let stamp = ModelStamp::new(
        model(),
        solver,
        Fingerprint::from_bytes(&serde_json::to_vec(network)?),
        Fingerprint::from_bytes(&serde_json::to_vec(c)?),
        EosEvaluation::Direct,
    )?;
    let warm = if let Some(base) = origin {
        let initial_stamp = ModelStamp::new(
            model(),
            solver,
            Fingerprint::from_bytes(&serde_json::to_vec(network)?),
            Fingerprint::from_bytes(&serde_json::to_vec(base)?),
            EosEvaluation::Direct,
        )?;
        let initial = steady::solve(network, base, &config.hydraulic, None, initial_stamp)?;
        Some(steady::WarmStart::from(initial.values()))
    } else {
        None
    };
    let result = steady::solve(network, c, &config.hydraulic, warm.as_ref(), stamp)?;
    let state = initial_state(network, &config, &result)?;
    let v = result.values();
    let mut checks = Checks::default();
    checks.observe(network, c, &state, v, 0.);
    let pressure = checks
        .margins
        .iter()
        .filter(|(k, _)| k.ends_with("_pa"))
        .min_by(|a, b| a.1.0.total_cmp(&b.1.0))
        .map(|(key, v)| (key, v.0));
    let mut machines = BTreeMap::new();
    for (id, station) in &v.compressor_stations {
        let margin = |eq| {
            station
                .margins
                .iter()
                .find(|m| m.equation == eq)
                .map(|m| m.value_si)
        };
        let point = json!({"mode":station.mode,"inlet":station.m_in_kg_s,"outlet":station.m_out_kg_s,
           "rpm":station.machines.first().map(|m|m.speed_per_s*60.),"equation":station.active_equation,
           "surge":margin(StationEquation::Surge),"choke":margin(StationEquation::Choke),
           "power":margin(StationEquation::MaximumPower)});
        machines.insert(id, point);
    }
    Ok(
        json!({"ok":checks.failures.is_empty(),"issues":checks.failures,"pressure":pressure,"machines":machines}),
    )
}

#[test]
#[ignore = "stationary B14 screening only"]
fn stationary_candidates() -> Result<()> {
    let mut count = 0;
    for (n, edges) in [(11, 11), (40, 45)] {
        for outage in [false, true] {
            let (network, base) = inputs(n, edges, if outage { "outage" } else { "nominal" })?;
            let mut retained = 0;
            let controls = candidates(n, outage);
            for (index, candidate) in controls.iter().enumerate() {
                let conditions = candidate.settings(n, &base)?;
                let profile = schedule(&conditions, if outage { "outage" } else { "peak" })?;
                let mut points = Vec::new();
                for hour in [0, 6, 18] {
                    let c = profile.sample(f64::from(hour) * PROFILE_KNOT_SECONDS)?;
                    let mut row = screen(&network, &c, SolverOptions::default())
                        .unwrap_or_else(|e| json!({"ok":false,"error":format!("{e:#}")}));
                    row["hour"] = json!(hour);
                    let ok = row["ok"] == true;
                    points.push(row);
                    if !ok {
                        break;
                    }
                }
                let pass = points.len() == 3 && points.iter().all(|r| r["ok"] == true);
                retained += usize::from(pass);
                count += 1;
                println!(
                    "B14-SCREEN {}",
                    json!({"size":n,"outage":outage,"index":index,"settings":candidate,"points":points,"pass":pass})
                );
            }
            println!(
                "B14-SCAN {n} outage={outage} candidates={} retained={retained}",
                controls.len()
            );
        }
    }
    assert_eq!(count, 144);
    Ok(())
}

fn tuned_solver(n: usize) -> SolverOptions {
    let mut solver = day_solver();
    if n == 11 {
        solver.relative_tolerance = 1e-10;
        solver.continuity_tolerance = 1e-13;
    }
    solver
}

fn schedule_candidates(n: usize, outage: bool) -> Vec<Candidate> {
    if n == 40 {
        return (55..=65)
            .flat_map(|p| {
                [6500, 7000, 7500].map(|rpm2| Candidate {
                    pressure_bar: f64::from(p),
                    factor: 1.,
                    rpm1: 0,
                    rpm2,
                })
            })
            .collect();
    }
    let mut list = Vec::new();
    let controls = if outage {
        vec![(0, 4700), (0, 4900), (0, 5100), (0, 5200), (0, 5300)]
    } else {
        vec![
            (3800, 4700),
            (3900, 4900),
            (3900, 5100),
            (4000, 4900),
            (4000, 5100),
            (4000, 5300),
            (4100, 5100),
            (4100, 5200),
            (4100, 5300),
            (4100, 5500),
        ]
    };
    for (rpm1, rpm2) in controls {
        for factor in [0.94, 0.95, 0.96, 0.97, 0.98] {
            let pressures = if outage { 130..=139 } else { 112..=122 };
            for p in pressures {
                list.push(Candidate {
                    pressure_bar: 0.5 * f64::from(p),
                    factor,
                    rpm1,
                    rpm2,
                });
            }
        }
    }
    list
}

fn eligible(p: &Value, c: &SimulationConditions) -> bool {
    p["ok"] == true
        && p["pressure"][1].as_f64().is_some_and(|v| v > 0.)
        && c.stations.iter().all(|(id, command)| {
            if !matches!(command, StationControl::InService(_)) {
                return true;
            }
            let m = &p["machines"][id];
            m["mode"] == "compression"
                && m["equation"] == "setpoint"
                && ["inlet", "outlet", "surge", "choke", "power"]
                    .into_iter()
                    .all(|key| m[key].as_f64().is_some_and(|v| v > 0.))
        })
}

#[test]
#[ignore = "stationary pressure control search, no 24-hour integration"]
fn pressure_controls() -> Result<()> {
    for (n, edges) in [(11, 11), (40, 45)] {
        for outage in [false, true] {
            let (network, base) = inputs(n, edges, if outage { "outage" } else { "nominal" })?;
            let candidates = schedule_candidates(n, outage);
            let mut start_count = 0;
            let mut count = 0;
            for (index, setting) in candidates.iter().enumerate() {
                let c = setting.settings(n, &base)?;
                let mut initial = screen(&network, &c, tuned_solver(n))
                    .unwrap_or_else(|e| json!({"ok":false,"error":format!("{e:#}")}));
                initial["percent"] = json!(0);
                initial["bar"] = json!(setting.pressure_bar);
                let mut pass = eligible(&initial, &c);
                if pass {
                    start_count += 1;
                }
                let mut points = vec![initial];
                for percent in [-1, 1, 3] {
                    if !pass || (outage && percent == 3) {
                        break;
                    }
                    let profile = schedule(&c, if percent == 3 { "peak" } else { "nominal" })?;
                    let hour = if percent < 0 { 18. } else { 6. };
                    let mut trial = profile.sample(hour * PROFILE_KNOT_SECONDS)?;
                    let deltas = if n == 40 {
                        0..=0
                    } else {
                        match percent {
                            -1 => -6..=0,
                            1 => 0..=6,
                            _ => 0..=16,
                        }
                    };
                    pass = false;
                    for delta in deltas {
                        let bar = setting.pressure_bar + 0.25 * f64::from(delta);
                        if bar >= 70. {
                            continue;
                        }
                        *trial
                            .pressure_pa_abs
                            .values_mut()
                            .next()
                            .context("missing anchor")? = Pressure::from_bar_abs(bar)?;
                        let mut result = screen(&network, &trial, tuned_solver(n))
                            .unwrap_or_else(|e| json!({"ok":false,"error":format!("{e:#}")}));
                        result["percent"] = json!(percent);
                        result["bar"] = json!(bar);
                        pass |= eligible(&result, &trial);
                        points.push(result);
                    }
                }
                count += usize::from(pass);
                println!(
                    "B14-CONTROL {}",
                    json!({"size":n,"outage":outage,"index":index,"settings":setting,"points":points,"pass":pass})
                );
            }
            println!(
                "B14-PRESSURE {n} outage={outage} candidates={} stationaries={start_count} retained={count}",
                candidates.len()
            );
        }
    }
    Ok(())
}

fn chosen(n: usize, outage: bool) -> (usize, Candidate, [f64; 4]) {
    let (index, controls) = match (n, outage) {
        (11, false) => (237, [58.25, 59., 59.5, 61.]),
        (11, true) => (66, [67.25, 68., 68.75, 68.75]),
        (40, _) => (16, [60.; 4]),
        _ => unreachable!(),
    };
    let setting = schedule_candidates(n, outage)[index];
    let (factor, speed) = match (n, outage) {
        (11, false) => (0.95, (4000, 5100)),
        (11, true) => (0.95, (0, 4900)),
        (40, _) => (1., (0, 7000)),
        _ => unreachable!(),
    };
    assert_eq!(
        (setting.factor, setting.rpm1, setting.rpm2),
        (factor, speed.0, speed.1)
    );
    (index, setting, controls)
}

fn anchor_at(factor: f64, [low, base, nominal, peak]: [f64; 4]) -> f64 {
    if factor == 1.01 {
        return nominal;
    }
    let x = ((factor - 1.) * 100.).clamp(-1., 3.);
    if x < 0. {
        base + x * (base - low)
    } else if x <= 1. {
        base + x * (nominal - base)
    } else {
        nominal + (x - 1.) * (peak - nominal) / 2.
    }
}

#[test]
fn pressure_support_preserves_selected_anchors() {
    for n in [11, 40] {
        for outage in [false, true] {
            let (_, setting, controls) = chosen(n, outage);
            assert_eq!(setting.pressure_bar, controls[1]);
            assert!(controls.windows(2).all(|p| p[0] <= p[1]));
            for (factor, expected) in [0.99, 1., 1.01, 1.03].into_iter().zip(controls) {
                assert!((anchor_at(factor, controls) - expected).abs() < 1e-10);
            }
        }
    }
}

#[test]
#[ignore = "six separate B14-BIS 24 hour studies, inspect failures and compare a cold replay"]
fn days_11_40() -> Result<()> {
    let mut rejected = Vec::new();
    for (n, edges) in [(11, 11), (40, 45)] {
        for variant in VARIANTS {
            let start = Instant::now();
            let outage = variant == "outage";
            let (_, setting, controls) = chosen(n, outage);
            let (network, settings, plan, solver) = fixed(n, edges, variant)?;
            let active: Vec<_> = settings
                .stations
                .iter()
                .filter_map(|(id, command)| {
                    matches!(command, StationControl::InService(_)).then_some(id.clone())
                })
                .collect();
            ensure!(!active.is_empty(), "no compression requested");
            let mut row = run_schedule(network, settings, plan, solver)
                .unwrap_or_else(|e| json!({"error":format!("{e:#}")}));
            row["size"] = json!(n);
            row["variant"] = json!(variant);
            row["elapsed_s"] = json!(start.elapsed().as_secs_f64());
            row["active"] = json!(active);
            row["candidate_id"] = json!(candidate_id(n, variant));
            row["settings"] = json!(setting);
            row["anchor_bar"] = json!(controls);
            println!("B14-BIS {row}");
            if !accepts_day(&row) {
                rejected.push((n, variant))
            }
        }
    }
    ensure!(rejected.is_empty(), "refused studies: {rejected:?}");
    Ok(())
}

pub(super) fn candidate_id(n: usize, variant: &str) -> String {
    let outage = variant == "outage";
    let (index, _, _) = chosen(n, outage);
    format!("{n}-{}-{index}", if outage { "outage" } else { "service" })
}

pub(super) fn fixed(
    n: usize,
    edges: usize,
    variant: &str,
) -> Result<(
    Network,
    SimulationConditions,
    BoundarySchedule,
    SolverOptions,
)> {
    let (_, setting, controls) = chosen(n, variant == "outage");
    let (network, base) = inputs(n, edges, variant)?;
    let settings = setting.settings(n, &base)?;
    network.validate_simulation(&settings)?;
    ensure!(
        setting.pressure_bar == controls[1],
        "incorrect initial pressure"
    );
    let plan = schedule_with_anchor(&settings, variant, |factor| {
        Some(anchor_at(factor, controls))
    })?;
    Ok((network, settings, plan, tuned_solver(n)))
}

pub(super) fn description(n: usize, variant: &str) -> String {
    let outage = variant == "outage";
    let (_, setting, controls) = chosen(n, outage);
    let wave = if variant == "peak" {
        "Pointe de +3 % à 6 h et creux de −1 % à 18 h."
    } else {
        "Modulation de ±1 % des soutirages."
    };
    let percent = (setting.factor * 100.).round();
    if n == 11 {
        let mode = if outage {
            "CS01 en dérivation sur 24 h, CS02 en service."
        } else {
            "CS01 et CS02 en service."
        };
        let pmax = controls[if variant == "peak" { 3 } else { 2 }];
        let range = format!("{} à {pmax}", controls[0]).replace('.', ",");
        format!(
            "Soutirages de base et injection à entry03 à {percent} % du cas de service. {wave} {mode} Pression à entry01 de {range} bar absolus."
        )
    } else {
        let mode = if outage {
            "Injection nulle à source_2 sur 24 h."
        } else {
            "Injections imposées constantes."
        };
        format!(
            "Débits de base à 40 % de la nomination. {wave} {mode} Station 4 en service, cinq autres en dérivation."
        )
    }
}

#[test]
fn unchanged_40_controls_including_zero_supply() -> Result<()> {
    for variant in VARIANTS {
        let (_, original) = inputs(40, 45, variant)?;
        let (_, base, plan, solver) = fixed(40, 45, variant)?;
        assert_eq!(original, base);
        assert_eq!(solver, day_solver());
        assert_eq!(
            serde_json::to_vec(&plan)?,
            serde_json::to_vec(&schedule(&original, variant)?)?
        );
    }
    Ok(())
}

#[test]
#[ignore = "independent witness, does not alter the cold screening"]
fn outage_40_from_initial() -> Result<()> {
    let (network, base, plan, solver) = fixed(40, 45, "outage")?;
    let mut refused = Vec::new();
    for hour in [0, 6, 18] {
        let c = plan.sample(f64::from(hour) * PROFILE_KNOT_SECONDS)?;
        let q = c.mass_injection_kg_s["source_2"].kg_per_second();
        ensure!(q == 0., "outage was not maintained");
        let origin = (hour != 0).then_some(&base);
        let row = screen_with_origin(&network, &c, solver, origin)
            .unwrap_or_else(|e| json!({"ok":false,"error":format!("{e:#}")}));
        let pass = eligible(&row, &c);
        println!(
            "B14-ORIGIN {}",
            json!({"hour":hour,"warm":origin.is_some(),
            "source_2_kg_s":q,"point":row,"pass":pass})
        );
        if !pass {
            refused.push(hour);
        }
    }
    ensure!(refused.is_empty(), "refused hours: {refused:?}");
    Ok(())
}
