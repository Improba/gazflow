//! B14-135. The original matrix and thresholds are deliberately unchanged.
use super::*;
use gazflow_core::{result::SolveError, steady::WarmStart};

const CS: &str = "compressorStation_2";

// (withdrawal scale, upstream anchor in absolute bar, rotor speed in rpm,
//  unscaled injection at source_4). The other sources use the rounded passive
//  six-pressure solution, not equal injections at geographically different ports.
const CANDIDATES: [(f64, f64, f64, f64); 10] = [
    (0.4, 60., 5000., 51.),
    (0.4, 60., 4000., 51.),
    (0.4, 60., 5000., 100.),
    (0.4, 60., 4000., 100.),
    (0.4, 56., 4000., 75.),
    (0.4, 56., 5500., 75.),
    (0.3, 60., 4000., 100.),
    (0.3, 56., 5000., 100.),
    (0.5, 60., 4000., 75.),
    (0.5, 60., 5000., 75.),
];

fn controls(
    mut base: SimulationConditions,
    index: usize,
    outage: bool,
) -> Result<SimulationConditions> {
    let &(factor, anchor, rpm, supply4) = CANDIDATES.get(index).context("invalid candidate")?;
    for q in base.mass_injection_kg_s.values_mut() {
        if q.kg_per_second() < 0. {
            *q = MassFlow::from_kg_per_second(q.kg_per_second() * (factor / 0.4))?;
        }
    }
    let supply2 = if outage { 0. } else { 124. };
    for (id, flow) in [
        ("source_2", supply2),
        ("source_3", 70.),
        ("source_4", supply4),
        ("source_5", 323. - supply2),
        ("source_6", 299.),
    ] {
        *base
            .mass_injection_kg_s
            .get_mut(id)
            .context("source missing")? = MassFlow::from_kg_per_second(factor * flow)?;
    }
    base.pressure_pa_abs
        .insert("source_1".into(), Pressure::from_bar_abs(anchor)?);
    let Some(StationControl::InService(service)) = base.stations.get_mut(CS) else {
        anyhow::bail!("CS2 is not active")
    };
    service.setpoint = StationSetpoint::SpeedPerS {
        machine_id: "compressor_2".into(),
        value: rpm / 60.,
    };
    Ok(base)
}

fn initial(
    network: &Network,
    base: &SimulationConditions,
    mesh: Option<f64>,
    warm: bool,
) -> Result<Value> {
    let eos = gas()?;
    let composition = Composition::pure(Component::Methane);
    let mut hydraulic = SteadyConfig::new(&eos, &composition, Temperature::from_kelvin(T_K)?);
    hydraulic.max_cell_length_m = mesh;
    let config = TransientConfig::new(hydraulic);
    let stamp = |c: &SimulationConditions| -> Result<_> {
        Ok(ModelStamp::new(
            model(),
            SolverOptions::default(),
            Fingerprint::from_bytes(&serde_json::to_vec(network)?),
            Fingerprint::from_bytes(&serde_json::to_vec(c)?),
            EosEvaluation::Direct,
        )?)
    };
    let seed = if warm {
        let mut passive = base.clone();
        passive
            .stations
            .insert(CS.into(), StationControl::ForcedBypass);
        let reference = steady::solve(network, &passive, &config.hydraulic, None, stamp(&passive)?)
            .context("passive start")?;
        Some(WarmStart::from(reference.values()))
    } else {
        None
    };
    let steady = match steady::solve(
        network,
        base,
        &config.hydraulic,
        seed.as_ref(),
        stamp(base)?,
    ) {
        Ok(steady) => steady,
        Err(SolveError::NotConverged { reason, report, .. }) => {
            return Ok(json!({"reason":reason, "report":report}));
        }
        Err(error) => return Err(error.into()),
    };
    let mut checks = Checks::default();
    let state = initial_state(network, &config, &steady)?;
    let result = steady.values();
    checks.observe(network, base, &state, result, 0.);
    let port = &result.compressor_stations[CS];
    let limit = checks
        .margins
        .iter()
        .filter(|(k, _)| k.ends_with("_pa"))
        .min_by(|a, b| a.1.0.total_cmp(&b.1.0));
    Ok(
        json!({"ok":checks.failures.is_empty(),"failures":checks.failures,"pressure_margin":limit,
        "mode":port.mode,"fuel_kg_s":port.fuel_kg_s, "flow_kg_s":port.m_out_kg_s,
        "machine":port.machines.first(),"source_1_kg_s":result.net_injection_kg_s["source_1"],
        "limits":port.violated_limits}),
    )
}

#[test]
#[ignore = "B14-135 bounded stationary screening"]
fn search() -> Result<()> {
    for variant in ["nominal", "outage"] {
        let (network, base) = inputs(135, 170, variant)?;
        let mut certified = 0;
        for id in 0..=CANDIDATES.len() {
            let study = if id == CANDIDATES.len() {
                base.clone()
            } else {
                controls(base.clone(), id, variant == "outage")?
            };
            network.validate_simulation(&study)?;
            for (mesh, warm) in [
                (None, false),
                (Some(MAX_CELL_M), false),
                (Some(MAX_CELL_M), true),
            ] {
                let info = initial(&network, &study, mesh, warm)
                    .unwrap_or_else(|e| json!({"error":format!("{e:#}")}));
                println!(
                    "B14-SCREEN {}",
                    json!({"id":id,"original":id==CANDIDATES.len(),
                    "variant":variant,"mesh_m":mesh,"warm":warm,"report":info})
                );
                if id == CANDIDATES.len() {
                    continue;
                }
                if mesh.is_none() && (info["ok"] != true || certified >= 3) {
                    break;
                }
                if mesh.is_some() && info["ok"] == true {
                    if !warm {
                        certified += 1;
                    }
                    break;
                }
            }
        }
    }
    Ok(())
}

// Second, independent screen. A pressure-controlled station on a bridge needs
// the network pressure reference on the other side of the controlled port.
const PRESSURE_CASES: [(usize, f64, f64); 12] = [
    // first screen index, absolute pressure at source 4 (bar), outlet pressure (bar)
    (2, 50., 61.),
    (0, 50., 62.),
    (4, 48., 61.),
    (2, 48., 63.),
    (6, 48., 61.),
    (8, 48., 61.),
    // If source 4 is zero in this table, source 1 remains the reference,
    // the setpoint targets suction pressure, not outlet pressure.
    (0, 0., 48.),
    (2, 0., 48.),
    (4, 0., 46.),
    (6, 0., 48.),
    // Same suction reference at source 4, nominal machine speed, no outlet setpoint.
    (2, 47., 0.),
    (0, 47., 0.),
];

fn pressure_controls(
    base: SimulationConditions,
    i: usize,
    outage: bool,
) -> Result<SimulationConditions> {
    let &(index, supply_bar, set_bar) = PRESSURE_CASES.get(i).context("invalid pressure case")?;
    let (factor, _, _, supply4) = CANDIDATES[index];
    let mut study = controls(base, index, outage)?;
    if supply_bar > 0. {
        study
            .pressure_pa_abs
            .remove("source_1")
            .context("missing anchor")?;
        study
            .mass_injection_kg_s
            .remove("source_4")
            .context("missing source 4")?;
        study
            .pressure_pa_abs
            .insert("source_4".to_owned(), Pressure::from_bar_abs(supply_bar)?);
        let supply1 = 863.5 - (323. + 70. + 299. + supply4);
        study.mass_injection_kg_s.insert(
            "source_1".to_owned(),
            MassFlow::from_kg_per_second(factor * supply1)?,
        );
    }
    let Some(StationControl::InService(service)) = study.stations.get_mut(CS) else {
        anyhow::bail!("CS2 not active")
    };
    service.setpoint = if supply_bar == 0. {
        StationSetpoint::InletPressurePaAbs {
            value: Pressure::from_bar_abs(set_bar)?,
        }
    } else if set_bar > 0. {
        StationSetpoint::OutletPressurePaAbs {
            value: Pressure::from_bar_abs(set_bar)?,
        }
    } else {
        StationSetpoint::SpeedPerS {
            machine_id: "compressor_2".into(),
            value: 7000. / 60.,
        }
    };
    Ok(study)
}

#[test]
#[ignore = "B14-135 pressure controls, second bounded screen"]
fn pressure_screen() -> Result<()> {
    screen_energy(false)
}

#[test]
#[ignore = "B14-135 synthetic drive energy curve, same controls"]
fn drive_screen() -> Result<()> {
    screen_energy(true)
}

fn screen_energy(derived: bool) -> Result<()> {
    let label = if derived { "B14-DRIVE" } else { "B14-PRESSURE" };
    for variant in ["nominal", "outage"] {
        let (original, base) = inputs(135, 170, variant)?;
        let network = if derived {
            synthetic(&original)?
        } else {
            original
        };
        let digest = Fingerprint::from_bytes(&serde_json::to_vec(&network)?);
        let mut certified = 0;
        for (i, candidate) in PRESSURE_CASES.iter().enumerate() {
            let study = pressure_controls(base.clone(), i, variant == "outage")?;
            network.validate_simulation(&study)?;
            for (mesh, warm) in [
                (None, false),
                (Some(MAX_CELL_M), false),
                (Some(MAX_CELL_M), true),
            ] {
                let info = initial(&network, &study, mesh, warm)
                    .unwrap_or_else(|e| json!({"error":format!("{e:#}")}));
                println!(
                    "{label} {}",
                    json!({"id":11+i,"candidate":candidate,"network_sha256":digest,
                    "variant":variant,"mesh_m":mesh,"warm":warm,"report":info})
                );
                // Keep one full-mesh diagnostic even if the coarse screening fails.
                if mesh.is_none() && i != 0 && (info["ok"] != true || certified >= 3) {
                    break;
                }
                if mesh.is_some() && info["ok"] == true {
                    if !warm {
                        certified += 1;
                    }
                    break;
                }
            }
        }
    }
    Ok(())
}

// Explicit synthetic drive on a new network. The public file and its 29
// original curves are always checked before running this counterfactual.
fn synthetic(original: &Network) -> Result<Network> {
    let mut network = original.clone();
    let mut count = 0;
    for element in &mut network.elements {
        if let Element::CompressorStation {
            link,
            equipment: Some(equipment),
            ..
        } = element
        {
            ensure!(equipment.drives.len() == 1, "unexpected drive count");
            let drive = &mut equipment.drives[0];
            ensure!(
                drive.energy_rate_coefficients.as_deref() == Some(&[0.01, 0., 0.][..]),
                "re-examine the public catalogue before using this hypothesis"
            );
            if link.id == CS {
                ensure!(drive.id == "drive_2", "unexpected drive");
                drive.energy_rate_coefficients = Some(vec![0., 3., 0.]);
            }
            count += 1;
        }
    }
    ensure!(
        count == 29 && network != *original,
        "unexpected GasLib-135 equipment"
    );
    network.validate()?;
    Ok(network)
}

#[test]
fn drive_energy_counterexample() -> Result<()> {
    use gazflow_core::elements::station::drive::{
        DriveEnergy, DriveError, DriveLaw, DriveOperation,
    };
    let (public, _) = inputs(135, 170, "nominal")?;
    let derived = synthetic(&public)?;
    let digest = |network: &Network| Fingerprint::from_bytes(&serde_json::to_vec(network).unwrap());
    assert_ne!(digest(&public), digest(&derived));
    let evaluate = |network: &Network, power: f64| {
        let drive = network
            .elements
            .iter()
            .find_map(|e| match e {
                Element::CompressorStation {
                    link,
                    equipment: Some(eq),
                    ..
                } if link.id == CS => Some(&eq.drives[0]),
                _ => None,
            })
            .unwrap();
        DriveLaw::from_gaslib(drive)?.evaluate(
            DriveOperation::Running {
                shaft_power_w: power,
                speed_per_s: 5300. / 60.,
                ambient_temperature_k: Some(Temperature::from_kelvin(T_K).unwrap()),
            },
            Some(DriveEnergy::NetworkGasLhv { net_j_kg: 50e6 }),
        )
    };
    assert_eq!(evaluate(&public, 10.)?.input_power_w, 10.);
    assert_eq!(
        evaluate(&public, 11.).unwrap_err(),
        DriveError::InputBelowShaftPower
    );
    assert_eq!(
        evaluate(&public, 1e6).unwrap_err(),
        DriveError::InputBelowShaftPower
    );
    let point = evaluate(&derived, 1e6)?;
    assert_eq!(point.input_power_w, 3e6);
    assert!((point.mass_fuel_kg_s - 0.06).abs() < 1e-12);
    println!(
        "B14-ENERGY public={} derived={}",
        digest(&public).as_str(),
        digest(&derived).as_str()
    );
    Ok(())
}

// Fixed before launching any daily integration. Same controls for all three variants
// except for the declared reallocation of source_2 during the outage.
pub(super) const SELECTED: usize = 11;

pub(super) fn description(variant: &str) -> String {
    let (parent, supply_bar, set_bar) = PRESSURE_CASES[SELECTED - 11];
    let (factor, anchor, _, _) = CANDIDATES[parent];
    let command = if supply_bar == 0. {
        format!("source_1 à {anchor} bar absolus et aspiration à {set_bar} bar absolus")
    } else if set_bar > 0. {
        format!("source_4 à {supply_bar} bar absolus et refoulement à {set_bar} bar absolus")
    } else {
        format!("source_4 à {supply_bar} bar absolus et vitesse à 7 000 tr/min")
    };
    let demand = match variant {
        "nominal" => "Les retraits varient de ±1 %.",
        "peak" => "Les retraits culminent à +3 % à 6 h et diminuent de 1 % à 18 h.",
        "outage" => {
            "Les retraits varient de ±1 %. L’injection de source_2 est nulle pendant 24 h et son apport est reporté sur source_5."
        }
        _ => unreachable!("checked study"),
    };
    format!(
        "Étude synthétique à {:.0} % des retraits nominés. Station 2 commandée en compression, {command}. Les 28 autres stations restent en by-pass. {demand} Refus attendu à l’initialisation. Selon les unités du moteur, la courbe fournie pour l’entraînement 2 donne 10 W de puissance chimique, insuffisants pour la puissance demandée à l’arbre.",
        factor * 100.
    )
}

pub(super) fn fixed(variant: &str) -> Result<(Network, SimulationConditions)> {
    ensure!(VARIANTS.contains(&variant), "unknown study");
    let (network, base) = inputs(135, 170, variant)?;
    let study = pressure_controls(base, SELECTED - 11, variant == "outage")?;
    network.validate_simulation(&study)?;
    Ok((network, study))
}

#[test]
fn command_orientation_and_independent_supply_controls() -> Result<()> {
    let (parent, supply_bar, set_bar) = PRESSURE_CASES[SELECTED - 11];
    let (factor, anchor, _, supply4) = CANDIDATES[parent];
    for variant in VARIANTS {
        let (network, study) = fixed(variant)?;
        // Confirm that the station is the only arc across this two-node cut.
        let branch = ["source_4", "sink_71"];
        let mut crossing = network.elements.iter().map(Element::link).filter(|link| {
            branch.contains(&link.from.as_str()) != branch.contains(&link.to.as_str())
        });
        let link = crossing.next().context("missing bridge")?;
        assert_eq!(link.id, CS);
        assert_eq!(link.from, "sink_71");
        assert_eq!(link.to, "innode_1");
        assert!(crossing.next().is_none());
        assert_eq!(study.stations.len(), 29);
        assert_eq!(study.pressure_pa_abs.len(), 1);
        let (reference, pressure) = if supply_bar > 0. {
            ("source_4", supply_bar)
        } else {
            ("source_1", anchor)
        };
        assert_eq!(
            study.pressure_pa_abs[reference].pascals(),
            pressure * 100_000.
        );
        assert!(!study.mass_injection_kg_s.contains_key(reference));
        let StationControl::InService(service) = &study.stations[CS] else {
            anyhow::bail!("no service on CS2")
        };
        assert_eq!(service.configuration_id, "config_1");
        let command = if supply_bar == 0. {
            StationSetpoint::InletPressurePaAbs {
                value: Pressure::from_bar_abs(set_bar)?,
            }
        } else if set_bar > 0. {
            StationSetpoint::OutletPressurePaAbs {
                value: Pressure::from_bar_abs(set_bar)?,
            }
        } else {
            StationSetpoint::SpeedPerS {
                machine_id: "compressor_2".into(),
                value: 7000. / 60.,
            }
        };
        assert_eq!(service.setpoint, command);
        assert!(description(variant).contains("Station 2"));
        assert!(
            study
                .stations
                .iter()
                .all(|(id, c)| id == CS || *c == StationControl::ForcedBypass)
        );
        let plan = schedule(&study, variant)?;
        for (t, ratio) in [
            (0., 1.),
            (21_600., if variant == "peak" { 1.03 } else { 1.01 }),
            (64_800., 0.99),
            (86_400., 1.),
        ] {
            let at = plan.sample(t)?;
            let q = |id: &str| at.mass_injection_kg_s[id].kg_per_second();
            assert_eq!(q("source_2") == 0., variant == "outage");
            assert!((q("source_2") + q("source_5") - 323. * factor).abs() < 1e-10);
            let branch = if supply_bar == 0. {
                q("source_4")
            } else {
                // Static balance before fuel. Actual hydraulic delivery also covers linepack changes.
                -at.mass_injection_kg_s
                    .values()
                    .map(|q| q.kg_per_second())
                    .sum::<f64>()
            };
            if t == 0. {
                assert!((branch - factor * supply4).abs() < 1e-9);
            }
            assert!((q("sink_71") + factor * ratio * 40. * 0.785 / 3.6).abs() < 1e-9);
            assert!(branch + q("sink_71") > 0.);
        }
    }
    Ok(())
}

#[test]
#[ignore = "B14-BIS GasLib-135 full daily integration"]
fn days_135() -> Result<()> {
    let mut refused = Vec::new();
    for variant in VARIANTS {
        let (network, base) = fixed(variant)?;
        let active: Vec<String> = base
            .stations
            .iter()
            .filter_map(|(id, c)| {
                if matches!(c, StationControl::InService(_)) {
                    Some(id.clone())
                } else {
                    None
                }
            })
            .collect();
        ensure!(active == [CS], "unexpected active station");
        let start = Instant::now();
        let mut row = run_inputs(network, base, variant, day_solver())
            .unwrap_or_else(|e| json!({"error":format!("{e:#}")}));
        row["size"] = json!(135);
        row["variant"] = json!(variant);
        row["elapsed_s"] = json!(start.elapsed().as_secs_f64());
        row["active"] = json!(active);
        row["candidate_id"] = json!(format!("135-{SELECTED}"));
        row["candidate"] = json!(PRESSURE_CASES[SELECTED - 11]);
        println!("B14-BIS {row}");
        let accepted = accepts_day(&row);
        if !accepted {
            refused.push(variant);
        }
    }
    assert!(refused.is_empty(), "refused studies: {refused:?}");
    Ok(())
}

#[path = "synthetic_days.rs"]
mod synthetic_days;
