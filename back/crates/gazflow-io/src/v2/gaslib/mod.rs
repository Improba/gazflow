//! Lecteurs stricts des fichiers GasLib `.net`, `.cs` et `.scn`.

mod compressors;
pub mod decisions;
mod flow;
mod network;
mod nomination;
mod review;
pub mod study;
mod units;
mod xml;

use std::path::Path;

use gazflow_core::units::{Pressure, ReferenceConditions};

use super::ImportError;

pub use compressors::{load_compressor_catalog, parse_catalog as parse_compressor_catalog};
pub use flow::{DeclaredFlow, FlowDensities, FlowUnit};
pub use network::{
    GasLibNetwork, load_network, load_network_with_options, parse_network,
    parse_network_with_options, parse_network_with_pressure_review,
};
pub use nomination::{
    BoundaryDirection, BoundaryNomination, MassFlowNomination, Nomination, PipeNomination,
    load_nomination, load_nomination_with_options, parse_nomination, parse_nomination_with_options,
};
pub use review::{
    InletPressureDecision, InletPressureInterpretation, InletPressureReview, ReviewVersion,
    ReviewedInletPressure,
};

/// Convention d'import pour les pressions relatives. Les pressions absolues sont indépendantes de cette référence.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ReadOptions {
    pub gauge_atmosphere: Pressure,
}

impl ReadOptions {
    /// Convention de benchmark à 101 325 Pa.
    pub fn benchmark() -> Self {
        Self {
            gauge_atmosphere: ReferenceConditions::default().pressure_pa,
        }
    }
}

/// Charge conjointement les trois fichiers choisis par l'appelant.
pub fn load_case(
    net: &Path,
    cs: Option<&Path>,
    scn: &Path,
) -> Result<(GasLibNetwork, Nomination), ImportError> {
    load_case_with_options(net, cs, scn, ReadOptions::benchmark())
}

/// Charge les fichiers retenus avec une même référence atmosphérique explicite.
pub fn load_case_with_options(
    net: &Path,
    cs: Option<&Path>,
    scn: &Path,
    options: ReadOptions,
) -> Result<(GasLibNetwork, Nomination), ImportError> {
    let network = load_network_with_options(net, cs, options)?;
    let nomination = load_nomination_with_options(scn, &network.network, options)?;
    Ok((network, nomination))
}
