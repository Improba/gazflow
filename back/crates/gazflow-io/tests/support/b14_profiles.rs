//! Prepare a separate local bundle from the same frozen inputs as the B14-BIS trials.
use super::*;

pub(super) fn boundary_profiles(
    base: &SimulationConditions,
    plan: &BoundarySchedule,
) -> Result<Value> {
    ensure!(
        base.pressure_pa_abs.len() == 1,
        "one pressure anchor required"
    );
    let anchor = base
        .pressure_pa_abs
        .keys()
        .next()
        .context("missing anchor")?;
    let mut profiles = profiles(base, plan)?;
    let mut pressure = Vec::new();
    let mut rebuilt = Vec::new();
    for h in 0..=24 {
        let time_s = f64::from(h) * PROFILE_KNOT_SECONDS;
        let sample = plan.sample(time_s)?;
        if h == 0 {
            ensure!(&sample == base, "initial conditions changed");
        }
        let value = sample.pressure_pa_abs[anchor];
        pressure.push(json!({"time_s":time_s,"value":value}));
        // Refuse to silently discard a station change or a varying supply.
        let mut reconstructed = base.clone();
        reconstructed.pressure_pa_abs.insert(anchor.clone(), value);
        for (id, q) in &mut reconstructed.mass_injection_kg_s {
            if q.kg_per_second() < 0. {
                let point = &profiles["mass_injection_kg_s"][id]["points"][h as usize];
                ensure!(point["time_s"] == time_s, "wrong withdrawal timestamp");
                *q = serde_json::from_value(point["value"].clone())?;
            }
        }
        ensure!(sample == reconstructed, "unexported command at {time_s} s");
        rebuilt.push(BoundaryKnot {
            time_s,
            conditions: reconstructed,
            transition: if h == 0 {
                Transition::Hold
            } else {
                Transition::Linear
            },
        });
    }
    ensure!(
        serde_json::to_vec(&BoundarySchedule::new(rebuilt)?)? == serde_json::to_vec(plan)?,
        "unexported event, interpolation or calendar"
    );
    profiles["pressure_pa_abs"] = json!({(anchor):{"interpolation":"linear","points":pressure}});
    Ok(profiles)
}

#[test]
fn refuse_unrepresented_supply_change() -> Result<()> {
    let (_, base) = inputs(11, 11, "nominal")?;
    let mut changed = base.clone();
    let supply = changed
        .mass_injection_kg_s
        .get_mut("entry03")
        .context("missing supply")?;
    *supply = MassFlow::from_kg_per_second(supply.kg_per_second() + 1.)?;
    let plan = BoundarySchedule::new(vec![
        BoundaryKnot {
            time_s: 0.,
            conditions: base.clone(),
            transition: Transition::Hold,
        },
        BoundaryKnot {
            time_s: DAY_SECONDS,
            conditions: changed,
            transition: Transition::Linear,
        },
    ])?;
    let reason = boundary_profiles(&base, &plan).unwrap_err();
    assert!(reason.to_string().contains("unexported command"));
    Ok(())
}

#[test]
fn export_active_studies() -> Result<()> {
    let mut studies = Vec::new();
    for (n, edges) in CASES {
        for variant in VARIANTS {
            let (network, base, plan, solver, candidate_id, description) = if n == 135 {
                let (network, base) = active135::fixed(variant)?;
                let plan = schedule(&base, variant)?;
                (
                    network,
                    base,
                    plan,
                    day_solver(),
                    format!("135-{}", active135::SELECTED),
                    active135::description(variant),
                )
            } else {
                let (network, base, plan, solver) = calibration::fixed(n, edges, variant)?;
                (
                    network,
                    base,
                    plan,
                    solver,
                    calibration::candidate_id(n, variant),
                    calibration::description(n, variant),
                )
            };
            network.validate_simulation(&base)?;
            let active: Vec<_> = base
                .stations
                .iter()
                .filter_map(|(id, command)| {
                    matches!(command, StationControl::InService(_)).then_some(id.clone())
                })
                .collect();
            ensure!(!active.is_empty(), "no compression requested");
            let network_sha256 = Fingerprint::from_bytes(&serde_json::to_vec(&network)?);
            studies.push(json!({
                "network_sha256":network_sha256,"size":n,"variant":variant,
                "conditions":base,"boundary_profiles":boundary_profiles(&base,&plan)?,
                "candidate_id":candidate_id,"description":description,"active":active,
                "model":{"model_options":model(),"solver_options":solver,
                  "closure":{"temperature_k":T_K,"max_cell_length_m":MAX_CELL_M,
                   "mole_fractions":{"CH4":1.},"eos":gas()?.specification().context("missing gas model")?}}
            }));
        }
    }
    assert_eq!(studies.len(), 9);
    if let Some(path) = std::env::var_os("GAZFLOW_B14_BIS_OUTPUT") {
        use std::io::Write;
        let bundle = json!({"schema_version":"gazflow-active-day/v2","duration_s":DAY_SECONDS,"studies":studies});
        let bytes = serde_json::to_vec(&bundle)?;
        fs::File::create_new(path)?.write_all(&bytes)?;
        println!(
            "B14-BIS-SHA256 {}",
            Fingerprint::from_bytes(&bytes).as_str()
        );
    }
    Ok(())
}
