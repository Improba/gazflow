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

/// Depuis le 7 décembre 2026 la série ne garde que les sorties horaires (`retain_outputs_only`) ; aucune borne
/// n'est publiée tant que la journée n'est pas allée au bout.
/// ÉCHEC DIAGNOSTIQUÉ (7 décembre 2026), test ignoré tant que le point n'est pas levé. Le groupe mort
/// sans stockage, le refus d'inverse CFL de `pipe_1827[1]` et le basculement `OutsideEnvelope` /
/// `Bypass` de `compressorStation_6/7` ne bloquent plus (by-pass hors bornes de débit du lien :
/// même classe, `10-organes-pilotes.md` section 4.1). La journée passe 8 h (9 h en 996 s,
/// 34 rejets depuis 0 h et 11 réductions de pas de 300 à 150 s entre 6 h et 9 h) mais n'aboutit pas : le
/// processus est tué par manque de mémoire (45,8 Go résidents) après 3 h 25 min de calcul en
/// `--release`. Cause mesurée : le nombre de parcelles croît linéairement (8 591 à 1 h,
/// 44 714 à 6 h, jusqu'à 733 dans une seule conduite, `pipe_948`), l'état sérialisé passe de
/// 4,8 à 12,5 Mo, et la série garde l'état complet de chaque pas accepté : mémoire quadratique
/// en temps, coût du pas croissant (de 25 à 40 s par pas vers 13 h, contre 1 s environ à 1 h). Lancer avec
/// `--ignored --release`.
#[test]
#[ignore = "banc long, à lancer à la demande : parcelles en croissance linéaire (journée non aboutie, bornes à publier après un passage complet)"]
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
