//! GasLib-11. Independent stationary bounds and a separate pressure-only experiment.
use super::*;

#[test]
fn stationary_bounds_without_fuel() -> Result<()> {
    let (network, base) = inputs(11, 11, "outage")?;
    assert!(matches!(
        base.stations["CS01_entry03_N01"],
        StationControl::ForcedBypass
    ));
    assert!(base.closed_elements.is_empty());
    assert!(network.nodes.iter().all(|n| n.elevation_m == 0.));
    let bar = |id: &str, upper: bool| {
        let limits = network
            .nodes
            .iter()
            .find(|node| node.id == id)
            .unwrap()
            .pressure_bounds_pa_abs;
        (if upper { limits.max } else { limits.min })
            .unwrap()
            .pascals()
            / 1e5
    };
    let suction = bar("N04", false);
    let source_max = bar("entry02", true);

    // Flat isothermal pipe, p_up^2 - p_down^2 = k q^2 in bar² and (kg/s)².
    let area = std::f64::consts::FRAC_PI_4 * 0.5_f64.powi(2);
    let friction = (-2. * (0.0001_f64 / (3.7 * 0.5)).log10()).powi(-2);
    let k = friction * 55_000. / 0.5 * (101_325. / DENSITY) * T_K / 273.15 / (area * 1e5).powi(2);
    assert!((k - 0.53340495598847).abs() < 1e-12);

    for (variant, hour, required, ceiling) in [
        ("outage", 0., 68.480452, 43.067898),
        ("outage", 6., 69.153084, 42.419934),
        ("peak", 6., 70.532594, 41.073241),
    ] {
        let (_, initial) = inputs(11, 11, variant)?;
        let c = schedule(&initial, variant)?.sample(hour * PROFILE_KNOT_SECONDS)?;
        let q = |id: &str| c.mass_injection_kg_s[id].kg_per_second();
        let a = -q("exit01");
        let d = -q("exit02") - q("exit03");
        let x = (2. * d * (d + a)).sqrt() - (d + a);
        let y = d - x;
        let supply = a + d - q("entry02") - q("entry03");
        assert!(x > 0. && y > 0. && supply > 0.);
        assert!(((a + x).powi(2) + x.powi(2) - y.powi(2)).abs() < 1e-9);
        let bypass_min = (suction.powi(2) + k * (y.powi(2) + supply.powi(2))).sqrt();
        let suction_max = (source_max.powi(2) - k * (y.powi(2) + q("entry02").powi(2))).sqrt();
        assert!((bypass_min - required).abs() < 1e-6);
        assert!((suction_max - ceiling).abs() < 1e-6);
        if variant == "outage" {
            assert!(bypass_min > c.pressure_pa_abs["entry01"].pascals() / 1e5);
        } else {
            // Counterfactual simultaneous outage and peak at steady state.
            assert!(bypass_min > bar("entry01", true));
        }
    }
    Ok(())
}

fn pressure_trial(base: &SimulationConditions, variant: &str) -> Result<BoundarySchedule> {
    let p0 = match variant {
        "peak" => 60.,
        "outage" => 69.25,
        _ => anyhow::bail!("unsupported trial"),
    };
    schedule_with_anchor(base, variant, |factor| Some(p0 * factor))
}

fn check_only_anchor(reference: &BoundarySchedule, trial: &BoundarySchedule) -> Result<()> {
    let mut observed = serde_json::to_value(trial)?;
    let expected = serde_json::to_value(reference)?;
    let knots = observed["knots"]
        .as_array_mut()
        .context("missing calendar")?;
    ensure!(knots.len() == 25, "missing hour");
    for knot in knots {
        let p = &mut knot["conditions"]["pressure_pa_abs"]["entry01"];
        ensure!(
            p.as_f64().is_some_and(|pa| (4e6..=7e6).contains(&pa)),
            "entry01 limit"
        );
        *p = json!(6e6);
    }
    ensure!(observed == expected, "non-pressure command changed");
    Ok(())
}

#[test]
fn withdrawal_calendar_and_modes_are_frozen() -> Result<()> {
    for (variant, min, max) in [("peak", 59.4, 61.8), ("outage", 68.5575, 69.9425)] {
        let (_, mut base) = inputs(11, 11, variant)?;
        let reference = schedule(&base, variant)?;
        let trial = pressure_trial(&base, variant)?;
        check_only_anchor(&reference, &trial)?;
        for (h, target) in [(6., max), (18., min)] {
            let c = trial.sample(h * PROFILE_KNOT_SECONDS)?;
            assert!((c.pressure_pa_abs["entry01"].pascals() - target * 1e5).abs() < 1e-7);
        }
        base.mass_injection_kg_s
            .insert("exit02".into(), MassFlow::from_kg_per_second(-52.)?);
        assert!(check_only_anchor(&reference, &pressure_trial(&base, variant)?).is_err());
    }
    Ok(())
}

// The original 60 bar controls may fail. Always emit both arms for both variants.
#[test]
#[ignore = "B14 full GasLib-11 days, run twice in release and audit the logs"]
fn pressure_only_days() -> Result<()> {
    let mut refused = Vec::new();
    for variant in ["peak", "outage"] {
        let (network, base) = inputs(11, 11, variant)?;
        let reference = schedule(&base, variant)?;
        let trial = pressure_trial(&base, variant)?;
        check_only_anchor(&reference, &trial)?;
        for (arm, plan) in [("fixed", reference), ("support", trial)] {
            let solver = SolverOptions {
                relative_tolerance: 1e-10,
                continuity_tolerance: 1e-12,
                ..day_solver()
            };
            let initial = plan.sample(0.)?;
            network.validate_simulation(&initial)?;
            let digest = Fingerprint::from_bytes(&serde_json::to_vec(&plan)?);
            let mut row = run_schedule(network.clone(), initial, plan, solver)
                .unwrap_or_else(|e| json!({"error": format!("{e:#}")}));
            row["size"] = json!(11);
            row["variant"] = json!(variant);
            row["arm"] = json!(arm);
            row["plan_sha256"] = json!(digest);
            println!("B14-P11 {row}");
            if arm == "support" && !accepts_day(&row) {
                refused.push(variant);
            }
        }
    }
    ensure!(refused.is_empty(), "refused supported studies: {refused:?}");
    Ok(())
}

mod speed_support {
    use super::*;
    const CS2: &str = "CS02_N04_N05";

    fn with_speed(reference: &BoundarySchedule) -> Result<BoundarySchedule> {
        let mut knots = Vec::new();
        for hour in 0..=24 {
            let time_s = f64::from(hour) * PROFILE_KNOT_SECONDS;
            let mut conditions = reference.sample(time_s)?;
            let factor = conditions.pressure_pa_abs["entry01"].pascals() / 6e6;
            let Some(StationControl::InService(service)) = conditions.stations.get_mut(CS2) else {
                anyhow::bail!("CS02 must be in service");
            };
            let StationSetpoint::SpeedPerS { machine_id, value } = &mut service.setpoint else {
                anyhow::bail!("expected a speed command");
            };
            ensure!(
                machine_id.as_str() == "T_CS2_M4_2" && *value == 5500. / 60.,
                "unexpected machine or baseline speed"
            );
            *value *= 1. + 0.5 * (factor - 1.).max(0.);
            knots.push(BoundaryKnot {
                time_s,
                conditions,
                transition: if hour == 0 {
                    Transition::Hold
                } else {
                    Transition::Linear
                },
            });
        }
        Ok(BoundarySchedule::new(knots)?)
    }

    fn check_change(reference: &BoundarySchedule, trial: &BoundarySchedule) -> Result<()> {
        let mut data = serde_json::to_value(trial)?;
        let knots = data["knots"].as_array_mut().context("missing calendar")?;
        ensure!(knots.len() == 25, "missing hour");
        for (hour, knot) in knots.iter_mut().enumerate() {
            let value = &mut knot["conditions"]["stations"][CS2]["setpoint"]["value"];
            let rpm = 60. * value.as_f64().context("missing speed")?;
            let crest = (std::f64::consts::TAU * hour as f64 / 24.).sin().max(0.);
            ensure!((rpm - (5500. + 82.5 * crest)).abs() < 1e-8, "wrong ramp");
            *value = json!(5500. / 60.);
        }
        ensure!(
            data == serde_json::to_value(reference)?,
            "another input changed"
        );
        Ok(())
    }

    #[test]
    fn only_cs02_speed_may_change() -> Result<()> {
        let (_, mut base) = inputs(11, 11, "peak")?;
        let reference = pressure_trial(&base, "peak")?;
        check_only_anchor(&schedule(&base, "peak")?, &reference)?;
        let plan = with_speed(&reference)?;
        check_change(&reference, &plan)?;
        for h in [0., 12., 17.5, 24.] {
            assert_eq!(
                plan.sample(h * PROFILE_KNOT_SECONDS)?,
                reference.sample(h * PROFILE_KNOT_SECONDS)?
            );
        }
        assert!(check_change(&reference, &reference).is_err());
        base.mass_injection_kg_s
            .insert("exit03".into(), MassFlow::from_kg_per_second(-52.)?);
        assert!(check_change(&reference, &with_speed(&pressure_trial(&base, "peak")?)?).is_err());
        Ok(())
    }

    #[test]
    #[ignore = "GasLib-11 peak, two controls, run twice in release and audit stderr"]
    fn peak_days() -> Result<()> {
        let (network, base) = inputs(11, 11, "peak")?;
        let reference = pressure_trial(&base, "peak")?;
        check_only_anchor(&schedule(&base, "peak")?, &reference)?;
        let trial = with_speed(&reference)?;
        check_change(&reference, &trial)?;
        let mut passed = false;
        for (arm, plan) in [("pressure", reference), ("pressure_speed", trial)] {
            let solver = SolverOptions {
                relative_tolerance: 1e-10,
                continuity_tolerance: 1e-12,
                ..day_solver()
            };
            ensure!(plan.sample(0.)? == base, "different initial state");
            let digest = Fingerprint::from_bytes(&serde_json::to_vec(&plan)?);
            let mut row = run_schedule(network.clone(), base.clone(), plan, solver)
                .unwrap_or_else(|e| json!({"error": format!("{e:#}")}));
            row["size"] = json!(11);
            row["variant"] = json!("peak");
            row["arm"] = json!(arm);
            row["plan_sha256"] = json!(digest);
            eprintln!("B14-P11B {row}");
            let steps = &row["balance"]["accepted_steps"];
            let follows_speed = row["balance"]["stations"][CS2]["margins"]
                .as_array()
                .is_some_and(|margins| {
                    margins.iter().any(|m| {
                        m["equation"] == "setpoint"
                            && m["subject"] == "T_CS2_M4_2"
                            && m["active_steps"] == *steps
                            && m["observed_steps"] == *steps
                    })
                });
            if arm == "pressure_speed" {
                passed = accepts_day(&row) && follows_speed;
            }
        }
        ensure!(passed, "speed support refused");
        Ok(())
    }

    #[test]
    #[ignore = "B14 service 11, three time steps and three meshes on the import corpus"]
    fn refine_service_days() -> Result<()> {
        for variant in VARIANTS {
            let (network, base) = inputs(11, 11, variant)?;
            let plan = match variant {
                "nominal" => schedule(&base, variant)?,
                "peak" => {
                    let reference = pressure_trial(&base, variant)?;
                    let plan = with_speed(&reference)?;
                    check_change(&reference, &plan)?;
                    plan
                }
                "outage" => pressure_trial(&base, variant)?,
                _ => anyhow::bail!("unexpected variant"),
            };
            let initial = plan.sample(0.)?;
            network.validate_simulation(&initial)?;
            for (step, mesh, cells) in [
                (300, 2000, 28),
                (150, 2000, 28),
                (75, 2000, 28),
                (150, 990, 56),
                (75, 990, 56),
                (75, 495, 112),
            ] {
                let mut solver = SolverOptions {
                    relative_tolerance: 1e-10,
                    continuity_tolerance: 1e-12,
                    ..day_solver()
                };
                solver.step_control.max_seconds = f64::from(step);
                let mut series = Vec::new();
                let result = run_on_mesh(
                    network.clone(),
                    initial.clone(),
                    plan.clone(),
                    solver,
                    f64::from(mesh),
                    |time, values, state, stock| {
                        assert_eq!(state.pipes.len(), 8);
                        assert!(state.pipes.values().all(|points| points.len() == cells + 1));
                        let fuel: BTreeMap<_, _> = values
                            .compressor_stations
                            .iter()
                            .map(|(id, c)| (id.clone(), c.fuel_kg_s))
                            .collect();
                        series.push(json!({
                            "time_s":time, "pressure_pa":state.pressure_pa_abs,
                            "flow_kg_s":values.mass_flow_kg_s, "stock_kg":stock, "fuel_kg_s":fuel,
                        }));
                    },
                );
                let mut row = result.unwrap_or_else(|e| json!({"error":format!("{e:#}")}));
                row["size"] = json!(11);
                row["variant"] = json!(variant);
                row["step_s"] = json!(step);
                row["cells_per_pipe"] = json!(cells);
                row["series"] = json!(series);
                eprintln!("B14-GRID11 {row}");
            }
        }
        Ok(())
    }

    #[test]
    #[ignore = "B14 solver precision, replay twice in release and audit the six rows"]
    fn precision_days() -> Result<()> {
        for case in ["nominal", "peak", "pressure"] {
            let variant = if case == "nominal" { "nominal" } else { "peak" };
            let (network, base) = inputs(11, 11, variant)?;
            let original = schedule(&base, variant)?;
            let plan = if case == "nominal" {
                original
            } else {
                let pressure = pressure_trial(&base, variant)?;
                check_only_anchor(&original, &pressure)?;
                if case == "peak" {
                    let trial = with_speed(&pressure)?;
                    check_change(&pressure, &trial)?;
                    trial
                } else {
                    pressure
                }
            };
            ensure!(plan.sample(0.)? == base, "different initial conditions");
            for (arm, relative_tolerance, continuity_tolerance) in
                [("service", 1e-10, 1e-12), ("strict", 2e-13, 1e-14)]
            {
                let solver = SolverOptions {
                    relative_tolerance,
                    continuity_tolerance,
                    ..day_solver()
                };
                let mut series = Vec::new();
                let result = run_schedule_observing(
                    network.clone(),
                    base.clone(),
                    plan.clone(),
                    solver,
                    |time, values, state, stock| {
                        assert_eq!(state.pipes.len(), 8);
                        assert!(state.pipes.values().all(|points| points.len() == 29));
                        let mut fuel = BTreeMap::new();
                        let mut speeds = BTreeMap::new();
                        for (id, station) in &values.compressor_stations {
                            fuel.insert(id, station.fuel_kg_s);
                            speeds.insert(
                                id,
                                station
                                    .machines
                                    .iter()
                                    .map(|m| m.speed_per_s)
                                    .collect::<Vec<_>>(),
                            );
                        }
                        series.push(json!({
                            "time_s":time, "pressure_pa":state.pressure_pa_abs,
                            "flow_kg_s":values.mass_flow_kg_s, "stock_kg":stock, "fuel_kg_s":fuel,
                            "speed_per_s":speeds, "injection_kg_s":values.net_injection_kg_s,
                            "modes":state.modes, "cumulative_kg":state.cumulative_balance_error_kg
                        }));
                    },
                );
                let mut row = result.unwrap_or_else(|e| json!({"error":format!("{e:#}")}));
                row["size"] = json!(11);
                row["case"] = json!(case);
                row["variant"] = json!(variant);
                row["arm"] = json!(arm);
                row["plan_sha256"] = json!(Fingerprint::from_bytes(&serde_json::to_vec(&plan)?));
                row["step_s"] = json!(IMPOSED_STEP_SECONDS as usize);
                row["series"] = json!(series);
                // Keep both members of every pair, including refused attempts.
                eprintln!("B14-PRECISION11 {row}");
            }
        }
        Ok(())
    }

    #[test]
    fn export_service_days() -> Result<()> {
        let mut studies = Vec::new();
        for (variant, description) in [
            (
                "nominal",
                "Débits de service, modulation de ±1 %. Pression à 60 bar et vitesses fixes.",
            ),
            (
                "peak",
                "Soutirages à +3 % à 6 h. Pression à 61,8 bar et CS02 à 5 582,5 tr/min à cette heure.",
            ),
            (
                "outage",
                "CS01 en dérivation sur 24 h. Pression initiale à 69,25 bar, modulation de ±1 %.",
            ),
        ] {
            let (network, base) = inputs(11, 11, variant)?;
            let original = schedule(&base, variant)?;
            let reference = if variant == "nominal" {
                original
            } else {
                let plan = pressure_trial(&base, variant)?;
                check_only_anchor(&original, &plan)?;
                plan
            };
            let initial = reference.sample(0.)?;
            network.validate_simulation(&initial)?;
            let mut profiles = b14_profiles::boundary_profiles(&initial, &reference)?;
            if variant == "peak" {
                let plan = with_speed(&reference)?;
                check_change(&reference, &plan)?;
                // The old two-profile exporter must not silently drop a change of speed.
                assert!(b14_profiles::boundary_profiles(&initial, &plan).is_err());
                let mut points = Vec::new();
                for hour in 0..=24 {
                    let time_s = f64::from(hour) * PROFILE_KNOT_SECONDS;
                    let conditions = plan.sample(time_s)?;
                    let StationControl::InService(service) = &conditions.stations[CS2] else {
                        anyhow::bail!("missing CS02");
                    };
                    let StationSetpoint::SpeedPerS { value, .. } = &service.setpoint else {
                        anyhow::bail!("missing speed");
                    };
                    points.push(json!({"time_s":time_s,"value":value}));
                }
                profiles["station_speed_per_s"] =
                    json!({(CS2):{"interpolation":"linear","points":points}});
            }
            let active: Vec<_> = initial
                .stations
                .iter()
                .filter_map(|(id, c)| matches!(c, StationControl::InService(_)).then_some(id))
                .collect();
            assert_eq!(active.len(), if variant == "outage" { 1 } else { 2 });
            let solver = SolverOptions {
                relative_tolerance: 1e-10,
                continuity_tolerance: 1e-12,
                ..day_solver()
            };
            studies.push(json!({
                "network_sha256":Fingerprint::from_bytes(&serde_json::to_vec(&network)?),
                "size":11,"variant":variant,"conditions":initial,"boundary_profiles":profiles,
                "candidate_id":format!("11-service-{variant}"),"description":description,"active":active,
                "model":{"model_options":model(),"solver_options":solver,
                  "closure":{"temperature_k":T_K,"max_cell_length_m":MAX_CELL_M,
                   "mole_fractions":{"CH4":1.},"eos":gas()?.specification().context("missing gas model")?}}
            }));
        }
        let bundle = json!({"schema_version":"gazflow-active-day/v3","duration_s":DAY_SECONDS,"studies":studies});
        let bytes = serde_json::to_vec(&bundle)?;
        assert_eq!(bundle, serde_json::from_slice::<Value>(&bytes)?);
        if let Some(path) = std::env::var_os("GAZFLOW_B14_SERVICE11_OUTPUT") {
            use std::io::Write;
            fs::File::create_new(path)?.write_all(&bytes)?;
            eprintln!(
                "B14-SERVICE-SHA256 {}",
                Fingerprint::from_bytes(&bytes).as_str()
            );
        }
        Ok(())
    }
}
