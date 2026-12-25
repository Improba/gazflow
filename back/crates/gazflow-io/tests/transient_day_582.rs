//! Journée de 24 h en transitoire sur GasLib-582 complet, à pas imposé de 300 s, sorties horaires.
//!
//! Ce que le test fixe, et ce qui est une HYPOTHÈSE D'ÉTUDE (jamais une donnée publiée) :
//! - topologie : fichiers GasLib-582 `.net` et `.cs`, tous les arcs conservés ;
//! - commandes, ancre de pression et soutirages : ceux du scénario « faible débit synthétique »
//!   du banc D14 (`benches/support/full_network.rs`), le seul dont le stationnaire converge sur
//!   582 (la nomination publiée `nomination_mild_618` est rejetée : rang structurel 574/575) ;
//!   chaque sortie soutire 0,02 kg/s, une seconde entrée injecte 0,02 kg/s, gaz : méthane pur,
//!   débits volumiques convertis à 101 325 Pa et 273,15 K avec la masse volumique GERG-2008 ;
//! - profil de soutirage : modulation journalière sinusoïdale de ±10 % appliquée à tous les
//!   soutirages des sorties, `1 + 0,1·sin(2πt/86 400)`, nœuds de profil toutes les heures
//!   (interpolation linéaire entre eux), bilan équilibré par l'ancre de pression ;
//! - intégration : TR-BDF2, pas imposé de 300 s (`adaptive = false`), mailles d'au plus 2 km,
//!   résultats détaillés demandés aux heures rondes (`output_times_s`).
//!
//! Le bilan de masse cumulé est asserté au plafond relatif de `transient_mass_carry.rs`
//! (4e-14 du stock, voir `day_profile::run_methane_day`) ; le bilan de chaque pas est publié sans
//! assertion (la tolérance de 1e-8 kg de `transient_network.rs` est celle de petits réseaux).
//! Compteurs et temps sont publiés par `--nocapture`, sans assertion de temps.

#[path = "../benches/support/full_network.rs"]
#[allow(dead_code)]
mod full_network;
#[path = "support/day_profile.rs"]
#[allow(dead_code)]
mod day_profile;

use full_network::{DATASETS, FullNetwork, Scenario};
use gazflow_core::{
    gas::composition::{Component, Composition},
    units::Temperature,
};
use gazflow_io::workspace;

#[test]
fn gaslib582_day_imposed_step_integrates_without_stopping() {
    let dir = workspace::data_dir();
    if !dir.join("GasLib-582.net").is_file() {
        eprintln!("GasLib-582 dataset missing; run scripts/fetch-import-corpus.sh");
        assert!(std::env::var_os("CI").is_none());
        return;
    }
    let dataset = DATASETS
        .into_iter()
        .find(|d| d.name == "GasLib-582")
        .unwrap();
    let composition = Composition::pure(Component::Methane);
    let temperature = Temperature::from_kelvin(288.15).unwrap();
    let case = FullNetwork::load(
        &dir,
        dataset,
        Scenario::SyntheticLightFlow,
        &composition,
        temperature,
    )
    .unwrap();
    let report = day_profile::run_methane_day(
        "GasLib-582",
        &case.network,
        &case.conditions,
        &composition,
        temperature,
    );
    eprintln!("{report}");
}
