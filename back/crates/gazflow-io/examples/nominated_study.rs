//! Reproduce a full GasLib nomination with explicit research assumptions.
use anyhow::{Context, Result, ensure};
use gazflow_core::{
    gas::{
        composition::Preset,
        eos::{Eos, Gerg2008, IdealGas},
        table::{GasTable, GridAxis, TableSpec, TemperatureGrid},
    },
    network::{
        Element, RegulationControl, SimulationConditions, StationControl,
        regulation::ServiceControl,
    },
    nova::{
        enumerate::{Alternative, Switch},
        nlp::NlpOptions,
        search::{StudyOptions, explain_screen, search, search_fixed_controls},
        verify::FuelAllowance,
    },
    options::{EosModel, FrictionLaw, ModelOptions},
    units::{Pressure, Temperature},
};
use gazflow_io::{v2::gaslib, workspace};
use serde::Deserialize;
use serde_json::json;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::PathBuf,
};

#[derive(Deserialize)]
struct Scenario {
    network: String,
    nomination: PathBuf,
    anchor: String,
    initial_pressure_pa_abs: Pressure,
    normal_density_kg_m3: f64,
    temperature_k: Temperature,
    ideal_cp_over_cv: Option<f64>,
    table_pressure_pa: Option<[f64; 2]>,
    /// Station defaults refer to the operating commands published with the validation case.
    commands: Option<PathBuf>,
    #[serde(default)]
    stopped_or_active: bool,
    #[serde(default)]
    regulator_pressure_pa_abs: Option<Pressure>,
    /// GasLib `.cdf` (path from the repository root). Each decision group becomes a group of
    /// alternatives of the search, and replaces the station alternatives of the stations it fixes.
    #[serde(default)]
    decisions: Option<PathBuf>,
    /// Decisions tried first in a `.cdf` group (group to decision ids); the others follow in file order.
    #[serde(default)]
    decision_priority: BTreeMap<String, Vec<String>>,
    /// The anchor's rate may exceed its nomination by the fuel the stations burn (the published
    /// GasLib nominations balance entries and exits without fuel). Absent or false: every rate,
    /// the anchor's included, stays within its nomination.
    #[serde(default)]
    anchor_covers_fuel: bool,
    starts: u32,
    iterations: u32,
    seed: u64,
    configuration_budget: usize,
}

fn main() -> Result<()> {
    let mut args = std::env::args().skip(1);
    let path = args
        .next()
        .context("usage: nominated_study STUDY.json [--anchor NODE] [--published-only] [--fixed-controls] [--explain-screen GROUP=ALT,...]")?;
    let mut study: Scenario = serde_json::from_slice(&fs::read(path)?)?;
    let mut fixed_controls = false;
    let mut explore_equipment = true;
    let mut explain: Option<BTreeMap<String, String>> = None;
    while let Some(flag) = args.next() {
        match flag.as_str() {
            "--fixed-controls" => fixed_controls = true,
            "--anchor" => study.anchor = args.next().context("missing anchor identifier")?,
            "--published-only" => explore_equipment = false,
            "--explain-screen" => {
                // Diagnostic: GROUP=ALTERNATIVE,GROUP=ALTERNATIVE. Runs phase 1 on a configuration
                // that the balance filter rejects, and compares the arcs of the cut with the NLP.
                let list = args.next().context("missing GROUP=ALTERNATIVE list")?;
                explain = Some(
                    list.split(',')
                        .map(|item| {
                            let (group, alternative) = item
                                .split_once('=')
                                .context("expected GROUP=ALTERNATIVE")?;
                            Ok((group.to_owned(), alternative.to_owned()))
                        })
                        .collect::<Result<_>>()?,
                );
            }
            _ => anyhow::bail!("unexpected argument {flag}"),
        }
    }
    let data = workspace::data_dir();
    let dir = workspace::docs_dir().join("science/validation");
    let source = gaslib::load_network(
        &data.join(format!("{}.net", study.network)),
        Some(&data.join(format!("{}.cs", study.network))),
    )?;
    // Scenario paths are relative to the repository, including the two shared frontend fixtures.
    let nomination = gaslib::load_nomination(
        &workspace::docs_dir().join("..").join(&study.nomination),
        &source.network,
    )?;
    let densities = gaslib::FlowDensities {
        common_kg_m3: Some(study.normal_density_kg_m3),
        ..Default::default()
    };
    let raw_network = source.to_mass_flow_network(&densities)?;
    let (network, nominated) = nomination.to_nova_study(&raw_network, &densities, &study.anchor)?;
    let mut defaults = SimulationConditions::default();
    if let Some(path) = &study.commands {
        let v: serde_json::Value = serde_json::from_slice(&fs::read(dir.join(path))?)?;
        defaults =
            serde_json::from_value(v.get("conditions").context("missing conditions")?.clone())?;
    }
    defaults.pressure_pa_abs = [(study.anchor.clone(), study.initial_pressure_pa_abs)].into();
    defaults.mass_injection_kg_s.clear();
    for (id, rate) in nomination.to_mass_flows(&network, &densities)? {
        if id != study.anchor {
            defaults.mass_injection_kg_s.insert(
                id,
                rate.fixed_kg_s
                    .context("this fixture requires a fixed nominated rate")?,
            );
        }
    }
    let mut groups = BTreeMap::new();
    for e in &network.elements {
        match e {
            Element::CompressorStation { link, limits, .. } => {
                if !defaults.stations.contains_key(&link.id) {
                    ensure!(
                        limits.internal_bypass_required == Some(true),
                        "{} has no explicitly declared bypass or service command",
                        link.id
                    );
                    defaults
                        .stations
                        .insert(link.id.clone(), StationControl::ForcedBypass);
                }
                if study.stopped_or_active {
                    let active = defaults.stations[&link.id].clone();
                    groups.insert(
                        link.id.clone(),
                        [
                            ("default", active),
                            ("forced_bypass", StationControl::ForcedBypass),
                            ("stopped", StationControl::Stopped),
                        ]
                            .into_iter()
                            .map(|(id, command)| Alternative {
                                id: id.into(),
                                switches: [(
                                    link.id.clone(),
                                    Switch::Station {
                                        command,
                                        bypass_direction: None,
                                    },
                                )]
                                .into(),
                            })
                            .collect(),
                    );
                }
            }
            Element::Regulator { link, .. } => {
                defaults.regulation.entry(link.id.clone()).or_insert(
                    RegulationControl::InService(ServiceControl {
                        pressure_setpoint_pa_abs: study.regulator_pressure_pa_abs,
                        ..Default::default()
                    }),
                );
            }
            _ => {}
        }
    }
    let mut cdf_report = serde_json::Value::Null;
    if let Some(path) = &study.decisions {
        let text = fs::read_to_string(workspace::docs_dir().join("..").join(path))?;
        let published = gaslib::decisions::published_decision_ids(&text, &study.decision_priority)?;
        let mut cdf =
            gaslib::decisions::study_alternatives(&network, &text, &defaults, &study.decision_priority)?;
        if !explore_equipment {
            cdf.retain(|group, alternatives| {
                let Some(ids) = published.get(group) else { return false };
                alternatives.retain(|alternative| ids.contains(&alternative.id));
                true
            });
        }
        // A station governed by the selected decision groups has no separate generic group.
        let governed: BTreeSet<_> = cdf
            .values()
            .flatten()
            .flat_map(|alternative| alternative.switches.keys().cloned())
            .collect();
        groups.retain(|id, _| !governed.contains(id));
        ensure!(
            cdf.keys().all(|id| !groups.contains_key(id)),
            "decision group identifier clashes with a station group"
        );
        cdf_report = json!({
            "file": path,
            "groups": published,
            "combinations": published.values().map(Vec::len).product::<usize>(),
            "equipment_variants": explore_equipment.then(|| cdf.iter().map(|(g, a)| (g.clone(), a.len())).collect::<BTreeMap<_, _>>()),
        });
        groups.extend(cdf);
    }
    let mix = Preset::GazH.composition();
    let ideal;
    let (eos, model): (&(dyn Eos + Sync), EosModel) = if let Some(gamma) = study.ideal_cp_over_cv {
        ensure!(
            gamma > 1.0 && study.table_pressure_pa.is_none(),
            "invalid ideal gas options"
        );
        // GasLib normal-state convention; gas-specific R in the matched GasModels WP closure.
        let r = 101325.0 / (273.15 * study.normal_density_kg_m3);
        ideal = IdealGas::with_specific_gas_constant(gamma * r / (gamma - 1.), r)?;
        (&ideal, EosModel::IdealGas)
    } else {
        (&Gerg2008, EosModel::Gerg2008)
    };
    let mut config = gazflow_core::steady::SteadyConfig::new(eos, &mix, study.temperature_k);
    let table;
    if let Some([low, high]) = study.table_pressure_pa {
        table = GasTable::build(
            &Gerg2008,
            &TableSpec {
                pressure: GridAxis::new(low, high, 121)?,
                temperature: TemperatureGrid::Thermal(GridAxis::new(240., 500., 41)?),
                sources: vec![mix],
                simplex_degree: 0,
            },
        )?;
        config.table = Some((&table, &[1.]));
    }
    let opts = StudyOptions {
        hydraulic: &config,
        model: ModelOptions {
            eos: model,
            friction: if model == EosModel::IdealGas {
                FrictionLaw::Nikuradse
            } else {
                FrictionLaw::ColebrookWhite
            },
            ..Default::default()
        },
        solver: Default::default(),
        optimizer: NlpOptions {
            starts: study.starts,
            max_iterations: study.iterations,
            seed: study.seed,
            fuel: if study.anchor_covers_fuel {
                FuelAllowance::AnchorCoversFuel
            } else {
                FuelAllowance::Fixed
            },
            ..Default::default()
        },
        alternatives: &groups,
        configuration_budget: study.configuration_budget,
    };
    ensure!(!(fixed_controls && explain.is_some()), "screen explanation requires adjustable controls");
    if let Some(choices) = &explain {
        let all: BTreeSet<_> = groups.keys().collect();
        let given: BTreeSet<_> = choices.keys().collect();
        ensure!(all == given, "choices must cover exactly the groups {all:?}");
        let explanation = explain_screen(&network, &nominated, &defaults, &opts, choices)?;
        println!("{}", serde_json::to_string_pretty(&explanation)?);
        return Ok(());
    }
    let report = if fixed_controls {
        search_fixed_controls(&network, &nominated, &defaults, &opts)?
    } else {
        search(&network, &nominated, &defaults, &opts)?
    };
    println!(
        "{}",
        serde_json::to_string(
            &json!({"nomination":nomination.id,"anchor":study.anchor,"decisions":cdf_report,"report":report})
        )?
    );
    Ok(())
}
