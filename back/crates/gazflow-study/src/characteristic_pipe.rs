//! Isolated ideal pipe, independent of the network time integrator.
use super::{Result, StudyError};
use gazflow_core::transient::characteristic_pipe::{Pipe, PipeConfig, Step};
use serde::{Deserialize, Serialize};

/// One irreversible closure, scheduled or triggered at a sampled outlet pressure.
#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Closure {
    At { time_s: f64 },
    Below { outlet_pa: f64 },
    Never {},
}

/// Initially static pipe and input calendar in SI units.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Study {
    pub pipe: PipeConfig,
    pub cells: usize,
    pub friction: bool,
    pub duration_s: f64,
    pub max_step_s: f64,
    pub closure: Closure,
    #[serde(default)]
    pub profile_times_s: Vec<f64>,
}

/// Cell averages at an explicitly requested time.
#[derive(Serialize)]
pub struct Profile {
    pub time_s: f64,
    pub relative_pressure_pa_and_flow_kg_s: Vec<[f64; 2]>,
}

/// Completed trajectory including the initial equilibrium in the invariant range.
#[derive(Serialize)]
pub struct ResultSeries {
    pub method: &'static str,
    pub initial_mass_kg: f64,
    pub action_s: Option<f64>,
    pub samples: Vec<Step>,
    pub profiles: Vec<Profile>,
    pub invariant_range_pa: [f64; 2],
}

/// Run a complete study with the offline solver budget.
pub fn simulate(s: Study) -> Result<ResultSeries> {
    simulate_with_limits(s, 100_000, 50_000_000)
}

/// Enforce tighter computation limits on actual steps, including all restarts
/// and calendar splits. An exhausted budget never returns a truncated series.
pub fn simulate_with_limits(
    s: Study,
    max_steps: usize,
    max_cell_steps: usize,
) -> Result<ResultSeries> {
    let end = s.duration_s;
    let dt = s.max_step_s;
    if !(end > 0. && dt > 0. && end.is_finite() && dt.is_finite())
        || s.profile_times_s.iter().any(|&t| !(t > 0. && t <= end))
        || s.profile_times_s.windows(2).any(|w| w[0] >= w[1])
        || s.cells.saturating_mul(s.profile_times_s.len()) > 1_000_000
    {
        return Err(StudyError::input(
            "calendar",
            "invalid horizon, step or profile calendar",
        ));
    }
    let mut breaks = s.profile_times_s.clone();
    breaks.push(end);
    match s.closure {
        Closure::At { time_s } if time_s > 0. && time_s <= end => breaks.push(time_s),
        Closure::Below { outlet_pa } if outlet_pa > 0. && outlet_pa < s.pipe.p0_pa => {}
        Closure::Never {} => {}
        _ => {
            return Err(StudyError::input(
                "closure",
                "invalid closure time or threshold for initial pressure",
            ));
        }
    }
    let c = (s.pipe.specific_gas_constant_j_kg_k * s.pipe.temperature_k).sqrt();
    let z = c / (std::f64::consts::PI * s.pipe.diameter_m.powi(2) / 4.);
    let cell_s = s.pipe.length_m / s.cells as f64 / c;
    let source: Vec<_> = s.pipe.source_pa.iter().map(|p| p[0]).collect();
    let mut pipe =
        Pipe::new(s.pipe, s.cells, s.friction).map_err(|why| StudyError::input("pipe", why))?;
    let required = match s.closure {
        Closure::At { time_s } => time_s,
        _ => end,
    };
    if source.last().is_none_or(|&t| t < required) {
        return Err(StudyError::input(
            "pipe.source_pa",
            "incomplete pressure schedule",
        ));
    }
    breaks.sort_by(f64::total_cmp);
    let mut out = ResultSeries {
        method: "isolated_characteristic_pipe/v1",
        initial_mass_kg: pipe.stock(),
        action_s: None,
        samples: vec![],
        profiles: vec![],
        invariant_range_pa: [0., 0.],
    };
    let mut t = 0.;
    let mut profile = 0;
    while t < end {
        let count = out.samples.len() + 1;
        if count > max_steps.min(100_000)
            || count.saturating_mul(s.cells) > max_cell_steps.min(50_000_000)
        {
            return Err(StudyError::input(
                "budget",
                "study exceeds the isolated solver budget",
            ));
        }
        let mut stop = breaks[breaks.partition_point(|&b| b <= t)];
        if out.action_s.is_none() {
            stop = stop.min(source[source.partition_point(|&b| b <= t)]);
        }
        let remaining = stop - t;
        let mut h = dt.min(remaining);
        // Match the imposed calendar around a sampled intervention. This is
        // a calendar choice, not a stability limit of characteristic transport.
        if matches!(s.closure, Closure::Below { .. }) && out.action_s.is_some() {
            if out.action_s == Some(t) {
                h = h.min(0.5 * dt);
            } else {
                let tail = remaining - h;
                let floor = 0.5 / (1. - 0.5_f64.sqrt()) * cell_s;
                if tail < floor * (tail / dt).ceil() {
                    h = remaining / (remaining / dt).ceil();
                }
            }
        }
        let next = if h >= remaining {
            stop
        } else {
            (t + h).min(stop)
        };
        let sample = pipe
            .advance(next, out.action_s.is_some())
            .map_err(|why| StudyError::input("pipe", why))?;
        let values = pipe.fields();
        for &[p, q] in &values {
            let v = (z * q).abs();
            out.invariant_range_pa[0] = out.invariant_range_pa[0].min(p - v);
            out.invariant_range_pa[1] = out.invariant_range_pa[1].max(p + v);
        }
        if s.profile_times_s.get(profile) == Some(&next) {
            out.profiles.push(Profile {
                time_s: next,
                relative_pressure_pa_and_flow_kg_s: values,
            });
            profile += 1;
        }
        let close = match s.closure {
            Closure::At { time_s } => next == time_s,
            Closure::Below { outlet_pa } => sample.outlet_pa < outlet_pa,
            Closure::Never {} => false,
        };
        if close && out.action_s.is_none() {
            out.action_s = Some(next);
        }
        out.samples.push(sample);
        t = next;
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn study() -> Study {
        serde_json::from_value(json!({
            "pipe": {
                "length_m":1600, "diameter_m":0.8, "roughness_m":0.00001,
                "p0_pa":3000000, "temperature_k":320, "specific_gas_constant_j_kg_k":500,
                "source_pa":[[0,3000000],[1,2999900],[8,2999900]]
            },
            "cells":64, "duration_s":8, "friction":false, "max_step_s":0.125,
            "closure":{"kind":"below","outlet_pa":2999900},
            "profile_times_s":[4,8]
        }))
        .unwrap()
    }

    #[test]
    fn closing_is_strict_and_applies_to_the_following_step() {
        let series = simulate(study()).unwrap();
        assert_eq!(series.action_s, Some(4.625));
        assert_eq!(series.samples[35].outlet_pa, 2_999_900.);
        assert!(series.samples[36].flow < 0.);
        assert_eq!(series.samples[37].t, 4.6875);
        assert!(series.samples[37..].iter().all(|s| s.flow == 0.));
        assert_eq!(series.profiles.len(), 2);
        assert_eq!(series.profiles[1].time_s, 8.);
        assert_eq!(series.samples.last().unwrap().t, 8.);
    }

    #[test]
    fn scheduled_closure_can_end_source_and_preserves_output_calendar() {
        let mut s = study();
        s.closure = Closure::At { time_s: 1. };
        s.pipe.source_pa.pop();
        s.profile_times_s = vec![0.7, 1., 1.01, 8.];
        let result = simulate(s).unwrap();
        assert_eq!(result.action_s, Some(1.));
        assert_eq!(
            result.profiles.iter().map(|p| p.time_s).collect::<Vec<_>>(),
            [0.7, 1., 1.01, 8.]
        );
        assert!(
            result
                .samples
                .iter()
                .filter(|s| s.t > 1.)
                .all(|s| s.flow == 0.)
        );
    }

    #[test]
    fn refuses_unsupported_inputs_without_truncating_the_study() {
        let mut s = study();
        s.pipe.source_pa.pop();
        assert!(simulate(s).is_err());
        let mut s = study();
        s.profile_times_s = vec![0.2, 0.2];
        assert!(simulate(s).is_err());
        let mut s = study();
        s.cells = 0;
        assert!(simulate(s).is_err());
        let mut s = study();
        s.closure = Closure::Below { outlet_pa: 3e6 };
        assert!(simulate(s).is_err());
        let mut s = study();
        s.max_step_s = 4.;
        s.profile_times_s.clear();
        assert!(simulate(s).is_err());
        assert!(
            serde_json::from_value::<Closure>(json!({"kind":"at","time_s":1,"delay":1})).is_err()
        );
    }

    #[test]
    fn rejects_spurious_parameters_even_without_a_closure() {
        for value in [
            json!({"kind":"never","time_s":1}),
            json!({"kind":"below","outlet_pa":2e6,"time_s":1}),
            json!({"kind":"at","time_s":1,"outlet_pa":2e6}),
        ] {
            assert!(serde_json::from_value::<Closure>(value).is_err());
        }
    }

    #[test]
    fn real_step_count_includes_restart_and_profile_splits() {
        let n = simulate(study()).unwrap().samples.len();
        assert!(n > 64);
        assert!(simulate_with_limits(study(), n, 64 * n).is_ok());
        assert!(simulate_with_limits(study(), n - 1, 64 * n).is_err());
        assert!(simulate_with_limits(study(), n, 64 * n - 1).is_err());
    }
}
