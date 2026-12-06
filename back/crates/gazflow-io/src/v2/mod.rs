//! Lecteurs stricts destinés au modèle v2.

pub mod gaslib;
pub mod validation_case;
pub mod cartography;
pub mod tables;

use thiserror::Error;

/// Erreur de lecture ayant assez de contexte pour corriger la donnée source.
#[derive(Clone, Debug, Error, PartialEq, Eq)]
#[error("{object}.{field}: {message}")]
pub struct ImportError {
    pub object: String,
    pub field: String,
    pub message: String,
}

impl ImportError {
    pub(crate) fn new(object: &str, field: &str, message: impl Into<String>) -> Self {
        Self { object: object.into(), field: field.into(), message: message.into() }
    }
}

impl From<gazflow_core::network::NetworkError> for ImportError {
    fn from(error: gazflow_core::network::NetworkError) -> Self {
        Self::new(&error.object, error.field, error.message)
    }
}
