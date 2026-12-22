//! Replaying several open-loop plans on common time intervals around observed mode changes.
use std::collections::BTreeSet;

use gazflow_core::transient::{BoundaryKnot, BoundarySchedule};

/// Calendar shared by alternative programs. All dates are relative to the decision.
/// These are additional integration stops, never interpolated hydraulic observations.
#[derive(Clone, Debug)]
pub struct RegimeGrid {
    horizon_s: u32,
    stops_s: Vec<f64>,
}

impl RegimeGrid {
    /// Maximum number of distinct integration stops generated before expanding a schedule.
    pub const MAX_STOPS: usize = 100_000;

    /// Pool the end times of steps with a change of mode across all candidates. Subdivide
    /// each affected window (open on the left, closed on the right) into equal intervals.
    /// Include the following window as well. A mode restart can still constrain
    /// the first step after a switch at the very end of a window.
    /// The caller sets the window and subdivision to respect the solver's step limits.
    pub fn new(
        horizon_s: u32,
        window_s: u32,
        subdivisions: u16,
        changes_s: &[f64],
    ) -> Result<Self, String> {
        if horizon_s == 0
            || window_s == 0
            || !horizon_s.is_multiple_of(window_s)
            || subdivisions < 2
        {
            return Err("horizon, fenêtre ou nombre de subdivisions invalide".into());
        }
        let mut windows = BTreeSet::new();
        let excessive = "trop de dates sur la grille de reprise";
        for &t in changes_s {
            if !(t > 0. && t <= f64::from(horizon_s)) {
                return Err("changement de régime en dehors du programme".into());
            }
            // Round upwards to an integral second before indexing a right-closed window.
            let index = (t.ceil() as u32 - 1) / window_s;
            let start = index * window_s;
            windows.insert(start);
            if start + window_s < horizon_s {
                windows.insert(start + window_s);
            }
            // Each distinct window adds at least this many new endpoints.
            if windows.len() > Self::MAX_STOPS / usize::from(subdivisions) {
                return Err(excessive.into());
            }
        }
        let mut stops_s = Vec::new();
        for start in windows {
            for i in 0..=subdivisions {
                let t =
                    f64::from(start) + f64::from(i) * f64::from(window_s) / f64::from(subdivisions);
                if stops_s.last() != Some(&t) {
                    if stops_s.len() == Self::MAX_STOPS {
                        return Err(excessive.into());
                    }
                    stops_s.push(t);
                }
            }
        }
        Ok(Self { horizon_s, stops_s })
    }

    /// Sorted union including both edges of each affected window.
    pub fn stops_s(&self) -> &[f64] {
        &self.stops_s
    }

    /// Check the accepted times (excluding the initial state) before comparing deliveries.
    /// A shared schedule alone does not guarantee shared step lengths after a restart.
    /// This does not replace checking convergence, service and mass conservation.
    pub fn check_times(&self, reference: &[f64], candidate: &[f64]) -> Result<(), String> {
        let mut previous = 0.;
        let mut stops = self.stops_s.iter().copied().filter(|&t| t > 0.).peekable();
        for (i, &t) in reference.iter().enumerate() {
            if !t.is_finite() || t <= previous || candidate.get(i) != Some(&t) {
                return Err(format!("horloges incompatibles au pas {}", i + 1));
            }
            if let Some(stop) = stops.next_if(|&s| s <= t)
                && stop != t
            {
                return Err(format!("arrêt commun manquant à {stop} s"));
            }
            previous = t;
        }
        if previous != f64::from(self.horizon_s) || reference.len() != candidate.len() {
            return Err("programme incomplet ou pas supplémentaire".into());
        }
        Ok(())
    }

    /// Split holds and ramps in a plain knot program. The original breakpoints are kept,
    /// including any jump at the end of a hold. Supply no separate left limits, conditional
    /// commands or additional transport schedules through this interface. The hydraulic
    /// solver must still validate each run and the caller must check the actual time grids.
    pub fn schedule(&self, knots: &[BoundaryKnot]) -> Result<BoundarySchedule, String> {
        if knots
            .last()
            .is_none_or(|k| k.time_s != f64::from(self.horizon_s))
        {
            return Err("fin du programme différente de celle de la grille".into());
        }
        let base = BoundarySchedule::new(knots.to_vec()).map_err(|e| e.to_string())?;
        let mut refined = Vec::with_capacity(knots.len() + self.stops_s.len());
        let mut stops = self.stops_s().iter().copied().peekable();
        for knot in knots {
            while let Some(time_s) = stops.next_if(|&t| t <= knot.time_s) {
                if time_s < knot.time_s {
                    refined.push(BoundaryKnot {
                        time_s,
                        conditions: base.sample(time_s).map_err(|e| e.to_string())?,
                        transition: knot.transition,
                    });
                }
            }
            refined.push(knot.clone());
        }
        BoundarySchedule::new(refined).map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gazflow_core::{network::SimulationConditions, transient::Transition, units::MassFlow};

    fn knot(time_s: f64, rate: f64, transition: Transition) -> BoundaryKnot {
        let conditions = SimulationConditions {
            mass_injection_kg_s: [("s".to_owned(), MassFlow::from_kg_per_second(rate).unwrap())]
                .into(),
            ..Default::default()
        };
        BoundaryKnot {
            time_s,
            conditions,
            transition,
        }
    }

    #[test]
    fn union_is_order_independent_and_windows_end_on_the_right() {
        let grid = RegimeGrid::new(1200, 300, 3, &[900., 540., 900., 301.]).unwrap();
        assert_eq!(
            grid.stops_s(),
            [
                300., 400., 500., 600., 700., 800., 900., 1000., 1100., 1200.
            ]
        );
        let grid = RegimeGrid::new(1200, 300, 3, &[300., 1200.]).unwrap();
        assert_eq!(
            grid.stops_s(),
            [
                0., 100., 200., 300., 400., 500., 600., 900., 1000., 1100., 1200.
            ]
        );
        assert!(
            RegimeGrid::new(1200, 300, 3, &[])
                .unwrap()
                .stops_s()
                .is_empty()
        );
    }

    #[test]
    fn splitting_a_program_preserves_the_ramp_and_the_jump() {
        let grid = RegimeGrid::new(900, 300, 3, &[100., 400., 800.]).unwrap();
        let knots = [
            knot(0., 0., Transition::Hold),
            knot(350., 21., Transition::Linear),
            knot(700., 1., Transition::Hold),
            knot(900., 7., Transition::Linear),
        ];
        let original = BoundarySchedule::new(knots.to_vec()).unwrap();
        let replay = grid.schedule(&knots).unwrap();
        for t in 0..=1800 {
            let rate = |s: &BoundarySchedule| {
                s.sample(f64::from(t) / 2.).unwrap().mass_injection_kg_s["s"].kg_per_second()
            };
            assert!((rate(&replay) - rate(&original)).abs() < 1e-13);
        }
        let knots = serde_json::to_value(replay).unwrap();
        let times = knots["knots"]
            .as_array()
            .unwrap()
            .iter()
            .map(|k| k["time_s"].as_f64().unwrap())
            .collect::<Vec<_>>();
        assert_eq!(
            times,
            [
                0., 100., 200., 300., 350., 400., 500., 600., 700., 800., 900.
            ]
        );
    }

    #[test]
    fn restart_must_not_desynchronize_the_next_interval() {
        let grid = RegimeGrid::new(900, 300, 3, &[299.]).unwrap();
        let correct = [100., 200., 300., 400., 500., 600., 750., 900.];
        assert!(grid.check_times(&correct, &correct).is_ok());
        let shifted = [100., 200., 300., 450., 600., 750., 900.];
        assert!(grid.check_times(&correct, &shifted).is_err());
        assert!(grid.check_times(&shifted, &shifted).is_err());
        assert!(grid.check_times(&correct[..7], &correct[..7]).is_err());
        let duplicated = [100., 200., 300., 300., 400., 500., 600., 750., 900.];
        assert!(grid.check_times(&duplicated, &duplicated).is_err());
    }

    #[test]
    fn malformed_grids_and_programs_are_rejected() {
        for t in [f64::NAN, f64::INFINITY, -1., 0., 601.] {
            assert!(RegimeGrid::new(600, 300, 3, &[t]).is_err());
        }
        for (h, w, n) in [(0, 300, 3), (600, 0, 3), (601, 300, 3), (600, 300, 1)] {
            assert!(RegimeGrid::new(h, w, n, &[]).is_err());
        }
        assert!(RegimeGrid::new(u32::MAX, 1, u16::MAX, &[1.]).is_err());
        let grid = RegimeGrid::new(600, 300, 3, &[300.]).unwrap();
        assert!(grid.schedule(&[]).is_err());
        assert!(
            grid.schedule(&[knot(600., 1., Transition::Linear)])
                .is_err()
        );
        assert!(grid.schedule(&[knot(0., 1., Transition::Hold)]).is_err());
    }
}
