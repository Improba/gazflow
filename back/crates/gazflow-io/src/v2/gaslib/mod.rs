//! Lecteurs stricts des fichiers GasLib `.net`, `.cs` et `.scn`.

mod compressors;
mod flow;
mod network;
mod nomination;
mod units;
mod xml;

use std::path::Path;

use super::ImportError;

pub use compressors::{load_compressor_catalog, parse_catalog as parse_compressor_catalog};
pub use flow::{DeclaredFlow, FlowDensities, FlowUnit};
pub use network::{GasLibNetwork, load_network, parse_network};
pub use nomination::{
    BoundaryDirection, BoundaryNomination, MassFlowNomination, Nomination, PipeNomination,
    load_nomination, parse_nomination,
};

/// Charge conjointement les trois fichiers choisis par l'appelant.
pub fn load_case(
    net: &Path,
    cs: Option<&Path>,
    scn: &Path,
) -> Result<(GasLibNetwork, Nomination), ImportError> {
    let network = load_network(net, cs)?;
    let nomination = load_nomination(scn, &network.network)?;
    Ok((network, nomination))
}
