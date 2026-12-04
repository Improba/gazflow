//! Compressor map evaluation and network integration.

mod flow_topology;
mod map;

use gazflow_io::compressor as station;
pub use gazflow_io::compressor::*;
pub use map::{
    CompressorOperatingContext, OperatingPoint, effective_ratio_from_flow,
    effective_ratio_from_operating_point, effective_ratio_with_nominal,
    effective_ratio_with_nominal_for_mode, eval_biquadratic_head, eval_quadratic,
    find_operating_point, find_operating_point_for_mode, had_to_pressure_ratio,
    head_required_from_pressures, interpolate_head, map_head_kj_per_kg_for_mode,
    coupled_compressor_head_kj_per_kg, effective_ratio_energy_closure_for_mode,
    compressor_energy_head_mismatch_kj_per_kg, head_mismatch_penalty_psq,
    isentropic_outlet_temperature_k,
};
pub use flow_topology::estimated_map_flow_m3s;
pub(crate) use flow_topology::{downstream_bounded_sinks, downstream_bounded_sinks_from};
