//! Équation d'état de la façade historique.

pub mod gerg;

use serde::{Deserialize, Serialize};

/// Étiquette d'équation d'état pour les diagnostics historiques.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum EosModel {
    #[default]
    Gerg2008,
}
