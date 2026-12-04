//! Legacy hydraulic selection of GasLib routing decisions.

mod connectivity;
mod routing;

pub use gazflow_io::gaslib::*;
pub use routing::{
    CdfRoutingConfig, CdfRoutingOutcome, ResolvedCdfRouting, apply_cdf_routing_by_id,
    resolve_and_apply_cdf_routing,
};
