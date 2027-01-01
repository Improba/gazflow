//! Size bounds of a calculation, checked before the mesh or the time loop is built.
//!
//! The defaults admit every case of the repository by a wide margin (GasLib-4197
//! with 100 m cells holds about 44 000 cells; its default mesh, about 364 000 at
//! most) and refuse requests that would exhaust the server's memory or occupy
//! a calculation slot for days.

use anyhow::{Context, Result, ensure};
use gazflow_core::{
    network::{Element, Network},
    transient::mesh::PipeMesh,
};

use super::Problem;

/// Variable bounding the total number of pipe cells of one calculation.
pub const MAX_CELLS_VARIABLE: &str = "GAZFLOW_MAX_CELLS";
/// Variable bounding the simulated duration of one transient calculation, in seconds.
pub const MAX_DURATION_VARIABLE: &str = "GAZFLOW_MAX_DURATION_S";
/// Variable bounding the step count used for admission of one transient calculation.
pub const MAX_STEPS_VARIABLE: &str = "GAZFLOW_MAX_STEPS";

/// Bounds applied by the HTTP routes before any calculation.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StudyLimits {
    /// Total number of pipe cells, summed over the network.
    pub max_cells: u64,
    /// Simulated duration of a transient calculation, in seconds.
    pub max_duration_s: f64,
    /// Admission count, including local ceilings and window endpoints.
    pub max_steps: u64,
}

impl Default for StudyLimits {
    /// Two million cells, 31 days and two million steps.
    fn default() -> Self {
        Self {
            max_cells: 2_000_000,
            max_duration_s: 31.0 * 86_400.0,
            max_steps: 2_000_000,
        }
    }
}

impl StudyLimits {
    /// Reads [MAX_CELLS_VARIABLE], [MAX_DURATION_VARIABLE] and [MAX_STEPS_VARIABLE].
    /// An empty or absent variable keeps its default. Any other value must be a
    /// positive number, otherwise the server does not start.
    pub fn from_env() -> Result<Self> {
        Self::from_lookup(|name| std::env::var(name).ok())
    }

    fn from_lookup(lookup: impl Fn(&str) -> Option<String>) -> Result<Self> {
        let read = |name: &str| -> Result<Option<f64>> {
            let Some(raw) = lookup(name).filter(|raw| !raw.trim().is_empty()) else {
                return Ok(None);
            };
            let value = raw
                .trim()
                .replace('_', "")
                .parse::<f64>()
                .ok()
                .filter(|value| value.is_finite() && *value > 0.0);
            value
                .map(Some)
                .with_context(|| format!("{name} doit être un nombre strictement positif"))
        };
        let defaults = Self::default();
        let count = |name: &str, default: u64| -> Result<u64> {
            Ok(match read(name)? {
                Some(value) => {
                    ensure!(
                        value.fract() == 0.0 && value < u64::MAX as f64,
                        "{name} doit être un entier"
                    );
                    value as u64
                }
                None => default,
            })
        };
        Ok(Self {
            max_cells: count(MAX_CELLS_VARIABLE, defaults.max_cells)?,
            max_duration_s: read(MAX_DURATION_VARIABLE)?.unwrap_or(defaults.max_duration_s),
            max_steps: count(MAX_STEPS_VARIABLE, defaults.max_steps)?,
        })
    }

    /// Refuses a mesh whose total cell count exceeds the limit. The count follows
    /// [PipeMesh] (`max(1, ceil(L / Δx))` per pipe, one cell without `Δx`) and is
    /// computed without allocating the mesh.
    pub(super) fn check_mesh(
        &self,
        network: &Network,
        max_cell_length_m: Option<f64>,
    ) -> Result<(), Problem> {
        let cells = cell_count(network, max_cell_length_m);
        if cells <= self.max_cells {
            return Ok(());
        }
        Err(Problem::input(
            "closure.max_cell_length_m",
            format!(
                "maillage de {} mailles au-delà de la limite de {} du serveur ({MAX_CELLS_VARIABLE}) : allonger les mailles",
                if cells == u64::MAX {
                    "plus de 10^19".to_owned()
                } else {
                    cells.to_string()
                },
                self.max_cells
            ),
        ))
    }

    /// Account for calendar stops without turning a short window into a whole
    /// day at the same resolution. Conditional jump times are unknown, so the
    /// post-jump ceiling is charged throughout the horizon. As for unrefined
    /// requests, adaptive reductions and Newton retries cannot be predicted.
    pub(super) fn check_transient(
        &self,
        prepared: &gazflow_study::PreparedTransient,
    ) -> Result<(), Problem> {
        let duration = prepared.input().duration_s();
        let global = prepared.study().solver.step_control.max_seconds;
        self.check_duration(duration, global)?;
        let (jump, windows) = prepared.input().step_limits();
        if jump.is_none() && windows.is_empty() {
            return Ok(());
        }
        let cap = jump.map_or(global, |rule| rule.max_seconds);
        let mut start = 0.0;
        let mut count = 0.0;
        for window in windows {
            count += ((window.start_s - start) / cap).ceil();
            count += ((window.end_s - window.start_s) / cap.min(window.max_seconds)).ceil();
            start = window.end_s;
        }
        count += ((duration - start) / cap).ceil();
        if !count.is_finite() || count > self.max_steps as f64 {
            let field = if windows.is_empty() {
                "post_jump"
            } else {
                "step_windows"
            };
            return Err(Problem::input(
                field,
                format!(
                    "local step budget {count:.0} exceeds {} ({MAX_STEPS_VARIABLE})",
                    self.max_steps
                ),
            ));
        }
        Ok(())
    }

    /// Refuses a duration above the limit, or one that needs too many steps of at
    /// most `max_step_s` seconds.
    pub(super) fn check_duration(&self, duration_s: f64, max_step_s: f64) -> Result<(), Problem> {
        if duration_s > self.max_duration_s {
            return Err(Problem::input(
                "duration_s",
                format!(
                    "durée de {duration_s} s au-delà de la limite de {} s du serveur ({MAX_DURATION_VARIABLE})",
                    self.max_duration_s
                ),
            ));
        }
        let steps = (duration_s / max_step_s).ceil();
        if steps.is_finite() && steps <= self.max_steps as f64 {
            return Ok(());
        }
        Err(Problem::input(
            "solver_options.step_control.max_seconds",
            format!(
                "au moins {steps:.0} pas de {max_step_s} s au plus, au-delà de la limite de {} pas du serveur ({MAX_STEPS_VARIABLE}) : allonger le pas maximal ou raccourcir la durée",
                self.max_steps
            ),
        ))
    }
}

/// Total number of pipe cells, saturated at `u64::MAX`.
fn cell_count(network: &Network, max_cell_length_m: Option<f64>) -> u64 {
    network
        .elements
        .iter()
        .filter_map(|element| match element {
            Element::Pipe { length_m, .. } => Some(length_m.metres()),
            _ => None,
        })
        .map(
            |length| match PipeMesh::new(length, 0.0, max_cell_length_m) {
                Ok(mesh) => u64::try_from(mesh.cell_count()).unwrap_or(u64::MAX),
                // A valid length fails only beyond usize::MAX cells. The solver
                // diagnoses an invalid length or cell size itself.
                Err(_) if length.is_finite() && length > 0.0 => u64::MAX,
                Err(_) => 1,
            },
        )
        .fold(0, u64::saturating_add)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn limits(variables: &[(&str, &str)]) -> Result<StudyLimits> {
        let variables: HashMap<_, _> = variables
            .iter()
            .map(|(name, value)| (name.to_string(), value.to_string()))
            .collect();
        StudyLimits::from_lookup(|name| variables.get(name).cloned())
    }

    #[test]
    fn variables_override_the_defaults() {
        assert_eq!(limits(&[]).unwrap(), StudyLimits::default());
        assert_eq!(
            limits(&[(MAX_CELLS_VARIABLE, " ")]).unwrap(),
            StudyLimits::default()
        );
        let set = limits(&[
            (MAX_CELLS_VARIABLE, "5_000_000"),
            (MAX_DURATION_VARIABLE, "604800"),
            (MAX_STEPS_VARIABLE, "1e7"),
        ])
        .unwrap();
        assert_eq!(set.max_cells, 5_000_000);
        assert_eq!(set.max_duration_s, 604_800.0);
        assert_eq!(set.max_steps, 10_000_000);
        for (name, value) in [
            (MAX_CELLS_VARIABLE, "0"),
            (MAX_CELLS_VARIABLE, "1.5"),
            (MAX_DURATION_VARIABLE, "-1"),
            (MAX_DURATION_VARIABLE, "inf"),
            (MAX_STEPS_VARIABLE, "beaucoup"),
        ] {
            assert!(limits(&[(name, value)]).is_err(), "{name}={value}");
        }
    }

    #[test]
    fn duration_and_steps_are_bounded() {
        let limits = StudyLimits::default();
        // The finest documented grid: one GasLib-4197 day at 37.5 s.
        assert!(limits.check_duration(86_400.0, 37.5).is_ok());
        assert!(limits.check_duration(31.0 * 86_400.0, 300.0).is_ok());
        let error = limits.check_duration(1e12, 300.0).unwrap_err();
        assert_eq!(error.body.field, "duration_s");
        let error = limits.check_duration(86_400.0, 1e-3).unwrap_err();
        assert_eq!(error.body.field, "solver_options.step_control.max_seconds");
    }
}
