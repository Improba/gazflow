//! Stationnaire de bout en bout sur le réseau COMPLET de GasLib-4197, gaz décrit par grandeurs
//! globales (aucune composition molaire), nomination publiée `hot_2476` (ou celle passée en
//! argument).
//!
//! Hypothèses d'étude, toutes construites par `gazflow_io::v2::gaslib::study` et listées au
//! lancement (aucune n'est une donnée publiée) :
//! - commandes « tout ouvert » : vannes ouvertes, stations et régulateurs en by-pass ;
//! - une pression de référence par composante connexe ;
//! - gaz des nœuds qui injectent sans être des sources : celui de la source la plus proche ;
//! - viscosité dynamique constante de 1,1e-5 Pa·s (la corrélation de la composition ne
//!   s'applique pas aux pseudo-constituants) ;
//! - EOS pseudo-critique de Papay, dont les constantes nominales ne servent qu'à choisir la forme.
//!
use anyhow::Result;
use gazflow_core::{
    gas::{
        calorific::{CombustionTemperature, MeteringTemperature},
        composition::{Component, Composition},
        eos::{PseudoCritical, PseudoCriticalForm},
    },
    options::{EosModel, ModelOptions, SolverOptions},
    quality::QualityInput,
    result::{EosEvaluation, Fingerprint, ModelStamp},
    steady::{AssemblyMode, SteadyConfig, solve},
    units::{Pressure, Temperature},
};
use gazflow_io::{
    v2::gaslib::study::{AllOpenGlobalGasCase, all_open_global_gas_case},
    workspace,
};

fn main() -> Result<()> {
    let dir = workspace::data_dir();
    let scn = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "Nominations-4197-v1-20220119/nomination_hot_2476.scn".into());
    let AllOpenGlobalGasCase {
        network,
        conditions,
        injection_gas,
        anchors,
        assumptions,
        temperature,
        ..
    } = all_open_global_gas_case(
        &dir.join("GasLib-4197.net"),
        &dir.join("GasLib-4197.cs"),
        &dir.join(scn),
    )?;
    for line in &assumptions {
        eprintln!("{line}");
    }
    for (id, p) in &anchors {
        eprintln!("ancre {id} : {:.2} bar", p.pascals() / 1e5);
    }
    eprintln!(
        "{} soutirages en volume, {} injections en masse, {} pressions imposées",
        conditions.normal_volume_flow.len(),
        conditions.mass_injection_kg_s.len(),
        conditions.pressure_pa_abs.len()
    );
    let nominal = PseudoCritical::new(
        Pressure::from_bar_abs(46.8)?,
        Temperature::from_kelvin(188.8)?,
        0.0186,
        2000.0,
        PseudoCriticalForm::Papay,
    )?;
    let composition = Composition::pure(Component::Methane);
    let mut config = SteadyConfig::new(&nominal, &composition, temperature);
    config.assembly = AssemblyMode::Parallel;
    config.constant_viscosity_pa_s = Some(1.1e-5);
    let mut input = QualityInput::new(CombustionTemperature::C25, MeteringTemperature::C0);
    input.injection_gas = injection_gas;
    config.quality = Some(&input);
    let stamp = ModelStamp::new(
        ModelOptions {
            quality: true,
            eos: EosModel::PseudoCriticalPapay,
            ..Default::default()
        },
        SolverOptions::default(),
        Fingerprint::from_bytes(&serde_json::to_vec(&network)?),
        Fingerprint::from_bytes(&serde_json::to_vec(&(&conditions, &input))?),
        EosEvaluation::Direct,
    )?;
    let started = std::time::Instant::now();
    match solve(&network, &conditions, &config, None, stamp) {
        Ok(solution) => {
            let state = solution.values();
            let mut below = 0;
            let mut above = 0;
            for node in &network.nodes {
                let p = state.pressure_pa_abs[&node.id];
                below += usize::from(node.pressure_bounds_pa_abs.min.is_some_and(|b| p < b.pascals()));
                above += usize::from(node.pressure_bounds_pa_abs.max.is_some_and(|b| p > b.pascals()));
            }
            let p: Vec<f64> = state.pressure_pa_abs.values().copied().collect();
            println!(
                "CONVERGE en {:?} : {} iterations qualite, {} iterations du dernier Newton, p min {:.2} bar, p max {:.2} bar, desequilibre {:e}, {} pressions sous la borne min, {} au-dessus de la borne max (sur {} noeuds)",
                started.elapsed(),
                state.quality.as_ref().map_or(0, |q| q.iterations),
                solution.report().iterations,
                p.iter().copied().fold(f64::INFINITY, f64::min) / 1e5,
                p.iter().copied().fold(0.0, f64::max) / 1e5,
                solution.report().relative_mass_imbalance,
                below,
                above,
                network.nodes.len()
            );
        }
        Err(error) => println!("ECHEC en {:?} : {error:?}", started.elapsed()),
    }
    Ok(())
}
