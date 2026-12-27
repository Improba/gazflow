//! Shared uniform partition of a pipe, with two distinct terminal points.

use crate::{
    elements::pipe::{ElementError, IsothermalGas},
    network::{Element, Network},
    options::{Integrator, PipeStorage, SolverOptions},
    real::Dual,
    steady::SteadyConfig,
};

use super::integrator::IMPLICIT_WEIGHT;

/// Upper bound on the number of cells given to one pipe by the default mesh.
pub const DEFAULT_MESH_MAX_CELLS_PER_PIPE: f64 = 1_000.0;
/// Fraction of the declared sound speed retained: covers real-gas variation and the
/// convective term `c - |v|` of the slowest characteristic.
pub const DEFAULT_MESH_SOUND_SPEED_MARGIN: f64 = 0.8;
/// Fraction of the maximal step the default mesh is sized for, leaving room for the
/// step-ratio limit and for breakpoints that shorten steps.
pub const DEFAULT_MESH_STEP_SHARE: f64 = 0.5;

/// Default maximal cell length `Δx = 2·c·f·Δt` ensuring that the inverse-CFL floor
/// `Δx/(2Λ)/f` of the step controller stays below the maximal step.
///
/// `c` is the smallest isothermal sound speed over `pressures_pa_abs`, reduced by
/// [`DEFAULT_MESH_SOUND_SPEED_MARGIN`]. `f` is the smallest implicit fraction of one stage
/// (halved by the adaptive mode), `Δt` is [`DEFAULT_MESH_STEP_SHARE`] of the maximal step.
/// The length is raised so that no pipe exceeds [`DEFAULT_MESH_MAX_CELLS_PER_PIPE`] cells;
/// the study then fails explicitly rather than building an unbounded system.
pub fn default_max_cell_length_m(
    network: &Network,
    config: &SteadyConfig<'_>,
    solver: &SolverOptions,
    pressures_pa_abs: &[f64],
) -> Result<f64, ElementError> {
    default_max_cell_length_m_for_storage(
        network,
        config,
        solver,
        pressures_pa_abs,
        PipeStorage::Isothermal,
    )
}

/// Same rule with the sound speed of the selected pipe storage: `c_T` for
/// [`PipeStorage::Isothermal`], the adiabatic `c_s` of the EOS at each declared pressure
/// and the reference temperature for [`PipeStorage::Isentropic`] and
/// [`PipeStorage::ThermalRelaxation`].
pub fn default_max_cell_length_m_for_storage(
    network: &Network,
    config: &SteadyConfig<'_>,
    solver: &SolverOptions,
    pressures_pa_abs: &[f64],
    storage: PipeStorage,
) -> Result<f64, ElementError> {
    let step = DEFAULT_MESH_STEP_SHARE * solver.step_control.max_seconds;
    let target = cell_length_for_step(config, solver, pressures_pa_abs, storage, step)?;
    let longest = network
        .elements
        .iter()
        .filter_map(|element| match element {
            Element::Pipe { length_m, .. } => Some(length_m.metres()),
            _ => None,
        })
        .fold(0.0, f64::max);
    let length = target.max(longest / DEFAULT_MESH_MAX_CELLS_PER_PIPE);
    if length.is_finite() && length > 0.0 {
        Ok(length)
    } else {
        Err(ElementError::InvalidParameter("default mesh cell length"))
    }
}

/// Uncapped axial target for a physical step. The caller budgets the total cell count.
pub(super) fn cell_length_for_step(
    config: &SteadyConfig<'_>,
    solver: &SolverOptions,
    pressures_pa_abs: &[f64],
    storage: PipeStorage,
    step: f64,
) -> Result<f64, ElementError> {
    let gas = IsothermalGas::new(config.eos, config.composition, config.temperature);
    let mut sound_speed = f64::INFINITY;
    for &pressure in pressures_pa_abs {
        if !(pressure.is_finite() && pressure > 0.0) {
            continue;
        }
        let speed = match storage {
            PipeStorage::Isothermal => gas
                .density_only(Dual::<1>::variable(pressure, 0))?
                .gradient()[0]
                .recip()
                .sqrt(),
            // The relaxation is adiabatic for a stage short against the exchange time:
            // the fastest possible speed is c_s, as in its inverse-CFL floor.
            PipeStorage::Isentropic | PipeStorage::ThermalRelaxation => {
                gas.isentropic_sound_speed(pressure)?
            }
        };
        sound_speed = sound_speed.min(speed);
    }
    if !(sound_speed.is_finite() && sound_speed > 0.0) {
        return Err(ElementError::InvalidParameter("default mesh sound speed"));
    }
    let control = solver.step_control;
    let stage = match solver.integrator {
        Integrator::TrBdf2 => IMPLICIT_WEIGHT,
        Integrator::ImplicitEuler => 1.0,
    };
    let fraction = if control.adaptive { stage / 2.0 } else { stage };
    Ok(2.0 * DEFAULT_MESH_SOUND_SPEED_MARGIN * sound_speed * fraction * step)
}

/// A uniform pipe partition along the declared orientation.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PipeMesh {
    length_m: f64,
    elevation_change_m: f64,
    cells: usize,
}

impl PipeMesh {
    /// Creates one or more cells with at most the requested length if a limit is supplied.
    pub fn new(
        length_m: f64,
        elevation_change_m: f64,
        max_cell_length_m: Option<f64>,
    ) -> Result<Self, ElementError> {
        if !length_m.is_finite() || length_m <= 0.0 {
            return Err(ElementError::InvalidParameter("pipe length"));
        }
        if !elevation_change_m.is_finite() || elevation_change_m.abs() > length_m {
            return Err(ElementError::InvalidParameter("pipe elevation change"));
        }
        let count = if let Some(maximum) = max_cell_length_m {
            if !maximum.is_finite() || maximum <= 0.0 {
                return Err(ElementError::InvalidParameter("maximum cell length"));
            }
            (length_m / maximum).ceil().max(1.0)
        } else {
            1.0
        };
        if count >= usize::MAX as f64 {
            return Err(ElementError::InvalidParameter("pipe mesh cell count"));
        }
        Ok(Self {
            length_m,
            elevation_change_m,
            cells: count as usize,
        })
    }

    /// Same partition in the stationary solve, departure history and implicit stages.
    pub(crate) fn for_pipe(
        length_m: f64,
        elevation_change_m: f64,
        config: &SteadyConfig<'_>,
        id: &str,
    ) -> Result<Self, ElementError> {
        let mut mesh = Self::new(length_m, elevation_change_m, config.max_cell_length_m)?;
        if let Some(counts) = config.pipe_cells {
            let Some(&cells) = counts.get(id) else {
                return Err(ElementError::InvalidParameter("missing pipe partition"));
            };
            if cells < mesh.cells || cells == usize::MAX {
                return Err(ElementError::InvalidParameter("refined pipe cell count"));
            }
            mesh.cells = cells;
        }
        Ok(mesh)
    }

    pub fn cell_count(self) -> usize {
        self.cells
    }

    pub fn point_count(self) -> usize {
        self.cells + 1
    }

    pub fn cell_length_m(self) -> f64 {
        self.length_m / self.cells as f64
    }

    pub fn cell_elevation_change_m(self) -> f64 {
        self.elevation_change_m / self.cells as f64
    }
}
