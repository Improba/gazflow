//! Tentative de stationnaire de bout en bout sur GasLib-4197 avec un gaz décrit par grandeurs
//! globales (aucune composition molaire). Hors de la suite de tests : voir `limitations.md`.
//!
//! Hypothèses d'étude, toutes déclarées ici :
//! - la nomination `hot_2476` publiée fixe les débits (soutirages en volume normal) ;
//! - réseau passif du banc publié `gaslib4197-passive` : stations et régulateurs coupés (débits
//!   aux ports du banc), 152 robinets fermés, une pression de référence par composante connexe ;
//! - la nomination d'un nœud ancré est retirée (le nœud absorbe le bilan) ;
//! - viscosité dynamique constante de 1,1e-5 Pa·s (la corrélation de la composition ne
//!   s'applique pas aux pseudo-constituants) ;
//! - les injections en volume aux sorties n'ont aucun gaz déclaré : elles sont annulées.
//!
//! Résultat du 6 décembre 2026 : le calcul s'arrête avant le solveur avec « innode_1134: positive
//! gas injection requires a composition ». Ce nœud est un port de station coupée qui injecte du
//! gaz sans être une source ; son gaz n'est déclaré nulle part. Le réseau complet échoue plus
//! tôt, faute de commande pour `controlValve_1`.
#[path = "../benches/support/gaslib4197.rs"]
mod gaslib4197;

use anyhow::{Context, Result};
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
use gazflow_io::{v2::gaslib, workspace};

fn main() -> Result<()> {
    let dir = workspace::data_dir();
    let scn = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "Nominations-4197-v1-20220119/nomination_hot_2476.scn".into());
    let (source, nomination) = gaslib::load_case(
        &dir.join("GasLib-4197.net"),
        Some(&dir.join("GasLib-4197.cs")),
        &dir.join(scn),
    )?;
    // Débits des sources : leur masse volumique normale publiée. Aucune densité commune, afin
    // que les soutirages des sorties restent des débits en volume normal.
    let densities = gaslib::FlowDensities {
        common_kg_m3: None,
        by_id_kg_m3: source
            .network
            .gas_sources
            .iter()
            .filter_map(|(id, gas)| Some((id.clone(), gas.normal_density_kg_m3?)))
            .collect(),
    };
    let case = gaslib4197::Case::load(&dir);
    let network = case.network.clone();
    let mut nomination = nomination;
    for id in case.conditions.pressure_pa_abs.keys() {
        nomination.boundaries.remove(id);
    }
    let mut conditions = nomination.to_simulation_conditions(
        &network,
        &densities,
        case.conditions.pressure_pa_abs.clone(),
    )?;
    for id in case.conditions.pressure_pa_abs.keys() {
        conditions.mass_injection_kg_s.remove(id);
        conditions.normal_volume_flow.remove(id);
    }
    // Débits aux ports des stations coupées : ceux du banc publié.
    for (id, flow) in &case.conditions.mass_injection_kg_s {
        if !nomination.boundaries.contains_key(id)
            && !conditions.mass_injection_kg_s.contains_key(id)
            && !conditions.pressure_pa_abs.contains_key(id)
        {
            conditions.mass_injection_kg_s.insert(id.clone(), *flow);
        }
    }
    conditions.closed_elements = case.conditions.closed_elements.clone();
    let before = conditions.normal_volume_flow.len();
    conditions
        .normal_volume_flow
        .retain(|_, flow| flow.cubic_metres_per_second() <= 0.0);
    eprintln!(
        "{} injections en volume annulées, {} soutirages en volume, {} injections en masse",
        before - conditions.normal_volume_flow.len(),
        conditions.normal_volume_flow.len(),
        conditions.mass_injection_kg_s.len()
    );

    let temperature = source
        .network
        .gas_sources
        .values()
        .find_map(|gas| gas.temperature_k)
        .context("température du gaz")?;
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
    let input = QualityInput::new(CombustionTemperature::C25, MeteringTemperature::C0);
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
            let p: Vec<f64> = state.pressure_pa_abs.values().copied().collect();
            println!(
                "CONVERGE en {:?} : {} iterations, p min {:.2} bar, p max {:.2} bar, desequilibre {:e}",
                started.elapsed(),
                solution.report().iterations,
                p.iter().copied().fold(f64::INFINITY, f64::min) / 1e5,
                p.iter().copied().fold(0.0, f64::max) / 1e5,
                solution.report().relative_mass_imbalance
            );
        }
        Err(error) => println!("ECHEC en {:?} : {error:?}", started.elapsed()),
    }
    Ok(())
}
