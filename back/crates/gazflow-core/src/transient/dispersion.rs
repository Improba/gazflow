//! Opt-in plane-wave screening of fixed TR-BDF2 grids. Assumes horizontal
//! frictionless linear acoustics at constant speed, continuous loads, uniform
//! pipe partitions and no events. No defaults or solver checks are modified.
//! A score describes freely propagating modes, not forced boundary signals,
//! scattering, inventory or a bound on solution error.

use super::{integrator::IMPLICIT_WEIGHT, mesh::PipeMesh};
use serde::Serialize;
use std::f64::consts::TAU;

/// Trial settings for fixed stepping and the global maximum cell length.
/// The caller applies these to the solver, without per-pipe overrides.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Grid {
    pub step_s: f64,
    pub max_cell_length_m: f64,
}

/// Inputs shared by all candidates. Supply all pipe lengths and all mandatory
/// times including zero and the end. Use exactly aligned dates (e.g. dyadic
/// seconds). Include any solver minimum step in the lower limit.
pub struct Screen<'a> {
    pub speed_m_s: f64,
    pub lengths_m: &'a [f64],
    pub dates_s: &'a [f64],
    pub frequencies_hz: &'a [f64],
    pub min_step_s: f64,
    pub max_cells: usize,
    pub max_steps: usize,
}

/// Worst sampled logarithmic error rate and its location.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Mode {
    /// Index in the supplied lengths.
    pub pipe: usize,
    pub frequency_hz: f64,
    /// Positive when the numerical wave lags.
    pub lag_rad_s: f64,
    /// Nonnegative decay rate of the amplitude.
    pub attenuation_per_s: f64,
    /// Euclidean norm of lag and attenuation per second.
    pub error_per_s: f64,
}

/// Predicted cost and error of one feasible grid.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Assessment {
    pub grid: Grid,
    pub cells: usize,
    pub steps: usize,
    /// Strict lower bound on the full step, using the largest actual cell.
    pub floor_s: f64,
    pub worst: Mode,
}

impl Assessment {
    /// Number of cells advanced over all full steps. Excludes factorization,
    /// network size effects and implementation overhead.
    pub fn cell_steps(&self) -> u128 {
        self.steps as u128 * self.cells as u128
    }

    fn rank(&self, other: &Self) -> std::cmp::Ordering {
        self.worst
            .error_per_s
            .total_cmp(&other.worst.error_per_s)
            .then_with(|| self.cell_steps().cmp(&other.cell_steps()))
    }
}

/// First reason a candidate cannot be evaluated.
#[derive(Clone, Copy, Debug, PartialEq, thiserror::Error, Serialize)]
pub enum Refusal {
    #[error("invalid grid, geometry, speed, frequencies, calendar or numerical range")]
    Invalid,
    #[error("step below the declared minimum")]
    MinimumStep,
    #[error("mandatory time {time_s} s is off the uniform calendar")]
    OffGrid { time_s: f64 },
    #[error("step budget exceeded")]
    Steps,
    #[error("total cell budget exceeded")]
    Cells,
    #[error("step must exceed {floor_s} s for pipe {pipe}")]
    InverseCourant { pipe: usize, floor_s: f64 },
    #[error("frequency {frequency_hz} Hz reaches a Nyquist limit on pipe {pipe}")]
    Aliasing { pipe: usize, frequency_hz: f64 },
}

fn positive(v: f64) -> bool {
    v.is_finite() && v > 0.
}

impl Screen<'_> {
    /// Evaluate the realized mesh, without allocating cells or solving.
    pub fn assess(&self, grid: Grid) -> Result<Assessment, Refusal> {
        let dt = grid.step_s;
        if ![dt, grid.max_cell_length_m, self.min_step_s, self.speed_m_s]
            .into_iter()
            .all(positive)
            || self.lengths_m.is_empty()
            || self.frequencies_hz.is_empty()
            || self.frequencies_hz.iter().any(|&f| !positive(f))
            || self.dates_s.len() < 2
            || self.dates_s[0] != 0.
        {
            return Err(Refusal::Invalid);
        }
        if dt < self.min_step_s {
            return Err(Refusal::MinimumStep);
        }
        let mut steps = 0;
        for pair in self.dates_s.windows(2) {
            let time_s = pair[1];
            if !time_s.is_finite() || time_s <= pair[0] {
                return Err(Refusal::Invalid);
            }
            let n = time_s / dt;
            if n >= usize::MAX as f64 || n > self.max_steps as f64 {
                return Err(Refusal::Steps);
            }
            if n.fract() != 0. || n * dt != time_s || n as usize <= steps {
                return Err(Refusal::OffGrid { time_s });
            }
            steps = n as usize;
        }
        let mut cells = 0usize;
        let mut floor_s = 0.0_f64;
        let mut worst: Option<Mode> = None;
        for (pipe, &length) in self.lengths_m.iter().enumerate() {
            let mesh = PipeMesh::new(length, 0., Some(grid.max_cell_length_m))
                .map_err(|_| Refusal::Invalid)?;
            cells = cells.checked_add(mesh.cell_count()).ok_or(Refusal::Cells)?;
            if cells > self.max_cells {
                return Err(Refusal::Cells);
            }
            let transit = mesh.cell_length_m() / self.speed_m_s;
            if !positive(transit) {
                return Err(Refusal::Invalid);
            }
            floor_s = floor_s.max(transit / (2. * IMPLICIT_WEIGHT));
            if dt <= floor_s {
                return Err(Refusal::InverseCourant { pipe, floor_s });
            }
            for &frequency_hz in self.frequencies_hz {
                let mode = plane_wave(pipe, frequency_hz, dt, transit)?;
                if worst.is_none_or(|w| mode.error_per_s > w.error_per_s) {
                    worst = Some(mode);
                }
            }
        }
        Ok(Assessment {
            grid,
            cells,
            steps,
            floor_s,
            worst: worst.ok_or(Refusal::Invalid)?,
        })
    }

    /// Minimize the worst sampled error rate over the supplied grids.
    /// Ties prefer fewer cell-steps, then input order. Returns no grid if
    /// none qualify. Use [Self::assess] for individual refusals.
    pub fn choose(&self, grids: &[Grid]) -> Option<Assessment> {
        grids
            .iter()
            .filter_map(|&g| self.assess(g).ok())
            .min_by(Assessment::rank)
    }

    /// Assess one fixed step with a cell cap just below the inverse Courant
    /// limit. For long waves, increasing the cell length reduces the leading
    /// phase lag throughout the admissible range. The small clearance assumes
    /// constant speed and no shortened steps. See [Self::assess] for checks.
    pub fn assess_step(&self, step_s: f64) -> Result<Assessment, Refusal> {
        self.assess(Grid {
            step_s,
            max_cell_length_m: 2. * IMPLICIT_WEIGHT * self.speed_m_s * step_s / (1. + 1e-6),
        })
    }

    /// Plan a fixed grid from a list of trial steps and a cell-step ceiling.
    /// Uses one cap per step from [Self::assess_step], with the same ranking
    /// as [Self::choose]. Returns None if no trial qualifies. Inspect each
    /// assessment and [Assessment::cell_steps] to diagnose rejected trials.
    /// This does not change solver settings or guarantee a network accuracy.
    pub fn plan(&self, steps_s: &[f64], max_cell_steps: u128) -> Option<Assessment> {
        steps_s
            .iter()
            .filter_map(|&dt| self.assess_step(dt).ok())
            .filter(|a| a.cell_steps() <= max_cell_steps)
            .min_by(Assessment::rank)
    }
}

// For the mode exp(i k x), the box derivative has symbol 2i tan(k dx/2)/dx.
// The TR-BDF2 multiplier is (1 - i b x)/(1 + i a x)^2. Since b² = 2a²,
// |R|² = 1 - (u²/(1+u²))² for u = a x. Avoid cancellation near |R|=1.
fn plane_wave(pipe: usize, frequency_hz: f64, dt: f64, transit: f64) -> Result<Mode, Refusal> {
    let time = frequency_hz * dt;
    let space = frequency_hz * transit;
    if time >= 0.5 || space >= 0.5 {
        return Err(Refusal::Aliasing { pipe, frequency_hz });
    }
    let z = TAU * time;
    let h = TAU * space / 2.;
    if !positive(z) || !positive(h) {
        return Err(Refusal::Invalid);
    }
    // Compute the small dispersive corrections separately for long waves.
    let advance = z * if h < 0.001 {
        h * h * (1. / 3. + 2. / 15. * h * h)
    } else {
        h.tan() / h - 1.
    };
    let x = z + advance;
    let u = IMPLICIT_WEIGHT * x;
    let v = (1. - 2. * IMPLICIT_WEIGHT) * x;
    let delay = |t: f64| {
        if t < 0.001 {
            t * t * t * (1. / 3. - t * t / 5.)
        } else {
            t - t.atan()
        }
    };
    let lag_rad_s = (delay(v) + 2. * delay(u) - advance) / dt;
    let attenuation_per_s = -0.5 * (-(u * u / (1. + u * u)).powi(2)).ln_1p() / dt;
    let error_per_s = lag_rad_s.hypot(attenuation_per_s);
    if !positive(error_per_s) {
        return Err(Refusal::Invalid);
    }
    Ok(Mode {
        pipe,
        frequency_hz,
        lag_rad_s,
        attenuation_per_s,
        error_per_s,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn budget_uses_realized_cells_and_whole_calendar() {
        let screen = Screen {
            speed_m_s: 400.,
            lengths_m: &[625., 12.],
            dates_s: &[0., 0.5, 1.],
            frequencies_hz: &[0.25, 1.],
            min_step_s: 0.001,
            max_cells: 1024,
            max_steps: 128,
        };
        let slow = screen.assess_step(0.125).unwrap();
        let fast = screen.assess_step(0.0625).unwrap();
        assert_eq!(slow.cell_steps(), (22 + 1) * 8);
        assert_eq!(fast.cell_steps(), (43 + 1) * 16);
        let steps = [0.0625, 0.125, 0.3, f64::NAN];
        assert_eq!(screen.plan(&steps, 183), None);
        assert_eq!(screen.plan(&steps, 184), Some(slow));
        assert_eq!(screen.plan(&steps, 703), Some(slow));
        assert_eq!(screen.plan(&steps, 704), Some(fast));
        assert_eq!(screen.plan(&[], 704), None);
        assert_eq!(
            screen.assess_step(0.3),
            Err(Refusal::OffGrid { time_s: 0.5 })
        );
        let higher = Screen {
            frequencies_hz: &[4.],
            ..screen
        };
        assert_eq!(higher.plan(&steps, 703), None);
        assert!(matches!(
            higher.assess_step(0.125),
            Err(Refusal::Aliasing { .. })
        ));
    }
}
