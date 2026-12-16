//! Fixed-command gas studies. No HTTP, storage, network catalog or configuration search.
mod config;
mod reservoir;
mod schedule;
mod transient;

pub use config::{Study, StudyInput};
use gazflow_core::{network::NetworkError, result::Fingerprint};
pub use reservoir::ReservoirStudy;
use serde::Serialize;
pub use transient::{Execution, OutputMode, PreparedTransient, TransientInput, normal_density};

type Result<T> = std::result::Result<T, StudyError>;

/// Invalid study data are distinct from a numerical failure during integration.
#[derive(Debug, thiserror::Error)]
pub enum StudyError {
    #[error("{field}: {reason}")]
    Input {
        field: String,
        reason: String,
        object: Option<String>,
    },
    #[error("{field}: identifiant inconnu {id}")]
    NotFound { field: String, id: String },
    #[error("étude incohérente : {0}")]
    Internal(String),
}
impl StudyError {
    fn input(field: impl Into<String>, reason: impl Into<String>) -> Self {
        Self::Input {
            field: field.into(),
            reason: reason.into(),
            object: None,
        }
    }
    fn with_object(mut self, id: String) -> Self {
        if let Self::Input { object, .. } = &mut self {
            *object = (!id.is_empty()).then_some(id);
        }
        self
    }
    fn not_found(field: &str, id: &str) -> Self {
        Self::NotFound {
            field: field.to_owned(),
            id: id.to_owned(),
        }
    }
    fn internal(error: impl std::fmt::Display) -> Self {
        Self::Internal(error.to_string())
    }
}
impl From<NetworkError> for StudyError {
    fn from(error: NetworkError) -> Self {
        Self::input(error.field, error.message).with_object(error.object)
    }
}
fn fingerprint(value: &impl Serialize) -> Result<Fingerprint> {
    serde_json::to_vec(value)
        .map(|bytes| Fingerprint::from_bytes(&bytes))
        .map_err(StudyError::internal)
}
