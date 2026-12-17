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
