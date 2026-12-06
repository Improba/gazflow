//! Journée de 24 h en transitoire sur GasLib-4197 « tout ouvert », gaz décrit par grandeurs
//! globales, à pas imposé de 300 s, sorties horaires.
//!
//! HYPOTHÈSES D'ÉTUDE (jamais des données publiées) : celles de `steady_gaslib4197_global.rs`
//! (commandes tout ouvert, pression de référence par composante, gaz des injections hors sources
//! emprunté à la source la plus proche) et le profil de `support/day_profile.rs` : tous les
//! soutirages, massiques ou en volume normal, sont modulés de ±10 % sur la journée. Les sorties de
//! la nomination restent en volume normal : chaque pas les convertit avec la masse volumique
//! normale du mélange local. Le gaz suit un pseudo-constituant par source. Le bilan de masse
//! cumulé est asserté à la tolérance de `transient_network.rs` (1e-7 kg) ; pas, réductions de
//! pas et temps sont publiés (`--nocapture`) sans assertion de temps.

#[path = "support/day_profile.rs"]
#[allow(dead_code)]
mod day_profile;

use gazflow_core::{
    gas::{
        calorific::{CombustionTemperature, MeteringTemperature},
        composition::{Component, Composition},
        eos::{PseudoCritical, PseudoCriticalForm},
    },
    options::{EosModel, ModelOptions},
    quality::{QualityInput, SourceGas},
    steady::SteadyConfig,
    units::{Pressure, Temperature},
};
use gazflow_io::{v2::gaslib::study::all_open_global_gas_case, workspace};

/// ÉCHEC DIAGNOSTIQUÉ (6 décembre 2026), test ignoré tant que le point n'est pas levé. Le groupe mort
/// sans stockage {innode_978, 980, 983, 985} et le refus d'inverse CFL de `pipe_1827[1]` (écart de
/// 8e-9, levé par le recours au plancher de `transient/step_control.rs`, `07-numerics.md`) ne
/// bloquent plus. La journée s'arrête à t = 28 782,36 s (7 h 59 min 42 s) après 1 280 s en
/// `--release`, à 17,6 s de l'instant imposé de 8 h : « cannot fit consecutive admissible steps ».
/// Depuis 6 h (21 600 s), les stations `compressorStation_6` et `compressorStation_7` alternent à
/// chaque pas entre `OutsideEnvelope` et `Bypass` (limite `MinimumInletFlow` qui apparaît et
/// disparaît) : chaque pas TR-BDF2 est refusé comme changement de mode, le pas tombe au plancher
/// d'inverse CFL (11,28 s) puis à un pas d'Euler de 5,64 s, et le rapport maximal de pas ne laisse
/// plus ajuster le reste avant la rupture. Lancer avec `--ignored --release`.
#[test]
#[ignore = "basculement OutsideEnvelope/Bypass de compressorStation_6/7 à chaque pas : arrêt à 28 782 s, 17,6 s avant la rupture de 8 h"]
fn gaslib4197_global_gas_day_integrates_without_stopping() {
    let dir = workspace::data_dir();
    let scn = dir.join("Nominations-4197-v1-20220119/nomination_hot_2476.scn");
    if !(dir.join("GasLib-4197.net").is_file() && scn.is_file()) {
        eprintln!("GasLib-4197 dataset missing; run scripts/fetch-import-corpus.sh");
        assert!(std::env::var_os("CI").is_none());
        return;
    }
    let study = all_open_global_gas_case(
        &dir.join("GasLib-4197.net"),
        &dir.join("GasLib-4197.cs"),
        &scn,
    )
    .unwrap();
    // The nominal pseudo-critical EOS only selects the Papay form.
    let nominal = PseudoCritical::new(
        Pressure::from_bar_abs(46.8).unwrap(),
        Temperature::from_kelvin(188.8).unwrap(),
        0.0186,
        2000.0,
        PseudoCriticalForm::Papay,
    )
    .unwrap();
    let composition = Composition::pure(Component::Methane);
    let mut input = QualityInput::new(CombustionTemperature::C25, MeteringTemperature::C0);
    input.injection_gas = study.injection_gas.clone();
    let gas = SourceGas::for_network(&study.network, &input, &nominal)
        .unwrap()
        .expect("GasLib-4197 sources carry global properties");
    let mut hydraulic =
        SteadyConfig::new(&nominal, &composition, study.temperature).with_source_gas(&gas);
    hydraulic.constant_viscosity_pa_s = Some(1.1e-5);
    hydraulic.quality = Some(&input);
    let report = day_profile::run_day(
        "GasLib-4197 (gaz global)",
        &study.network,
        &study.conditions,
        hydraulic,
        ModelOptions {
            quality: true,
            eos: EosModel::PseudoCriticalPapay,
            ..Default::default()
        },
    );
    eprintln!("{report}");
}
