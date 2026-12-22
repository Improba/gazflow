//! Comparative discharge of a single ideal-gas vessel. No pipe or accident model.
use crate::{Result, StudyError};
use gazflow_core::blowdown::{
    Blowdown, BlowdownError, IsothermalBlowdown, Segment, State, WallBlowdown,
};
use serde::{Deserialize, Serialize};

const INTERVALS: usize = 120;

/// Constant effective area and downstream pressure. SI, absolute pressures.
#[derive(Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Study {
    volume_m3: f64,
    area_m2: f64,
    gas_constant_j_kg_k: f64,
    gamma: f64,
    pressure_pa_abs: f64,
    temperature_k: f64,
    back_pressure_pa_abs: f64,
    target_pa_abs: f64,
    duration_s: f64,
    #[serde(default, deserialize_with = "conductance")]
    wall_conductance_w_k: Option<f64>,
}

// Omission keeps the original response. Explicit null is not a conductance.
fn conductance<'de, D: serde::Deserializer<'de>>(
    data: D,
) -> std::result::Result<Option<f64>, D::Error> {
    f64::deserialize(data).map(Some)
}

/// All series start with the same inventory and follow the same schedule.
#[derive(Serialize)]
pub struct Comparison {
    method: &'static str,
    initial_mass_kg: f64,
    adiabatic: Series,
    isothermal: Series,
    #[serde(skip_serializing_if = "Option::is_none")]
    finite_exchange: Option<Series>,
}

#[derive(Default, Serialize)]
struct Series {
    target_s: Option<f64>,
    sonic_end_s: Option<f64>,
    equalization_s: Option<f64>,
    samples: Vec<Sample>,
}

#[derive(Serialize)]
struct Sample {
    time_s: f64,
    pressure_pa_abs: f64,
    temperature_k: f64,
    discharged_mass_kg: f64,
    mass_flow_kg_s: f64,
    wall_heat_j: f64,
}

fn invalid(error: BlowdownError) -> StudyError {
    let field = match error {
        BlowdownError::Invalid(name) => name,
        _ => "vessel",
    };
    StudyError::input(field, error.to_string())
}

impl Study {
    /// Compare the requested hypotheses, or reject the whole request on any failure.
    pub fn compare(self) -> Result<Comparison> {
        let a = Blowdown::new(
            self.volume_m3,
            self.gas_constant_j_kg_k,
            self.gamma,
            self.pressure_pa_abs,
            self.temperature_k,
        )
        .map_err(invalid)?;
        let i = IsothermalBlowdown::new(
            self.volume_m3,
            self.gas_constant_j_kg_k,
            self.gamma,
            self.pressure_pa_abs,
            self.temperature_k,
        )
        .map_err(invalid)?;
        if !(self.back_pressure_pa_abs > 0.
            && self.back_pressure_pa_abs < self.target_pa_abs
            && self.target_pa_abs < self.pressure_pa_abs)
        {
            return Err(StudyError::input(
                "target_pa_abs",
                "Il faut 0 < contre-pression < pression cible < pression initiale.",
            ));
        }
        if !(self.area_m2 > 0. && self.area_m2.is_finite()) {
            return Err(StudyError::input(
                "area_m2",
                "Section effective positive requise.",
            ));
        }
        let sound = (self.gamma * self.gas_constant_j_kg_k * self.temperature_k).sqrt();
        let scale = self.volume_m3 / (self.area_m2 * sound);
        let step = scale / 256.;
        if !step.is_normal()
            || !(self.duration_s / INTERVALS as f64).is_normal()
            || self.duration_s <= 0.
            || self.duration_s / scale > 64.
        {
            return Err(StudyError::input(
                "duration_s",
                "Durée positive limitée à 64 fois V/(A a₀). Vérifier les unités.",
            ));
        }
        let initial_mass_kg = a.state().mass_kg;
        let adiabatic = self.series(a, a, |tank, dt| {
            let r = tank.advance(self.segment(dt), step)?;
            let q = tank.outlet(self.area_m2, self.back_pressure_pa_abs)?;
            Ok(End {
                state: r.state,
                flow: q.mass_flow_kg_s,
                heat: 0.,
                sonic: r.sonic_end_s,
                equal: r.equalization_s,
            })
        })?;
        let isothermal = self.series(a, i, |tank, dt| {
            let r = tank.advance(self.segment(dt))?;
            let q = tank.outlet(self.area_m2, self.back_pressure_pa_abs)?;
            Ok(End {
                state: r.state,
                flow: q.mass_flow_kg_s,
                heat: r.wall_heat_j,
                sonic: r.sonic_end_s,
                equal: r.equalization_s,
            })
        })?;
        let finite_exchange = if let Some(ua) = self.wall_conductance_w_k {
            let tank = WallBlowdown::new(a, self.area_m2, self.back_pressure_pa_abs, ua)
                .map_err(invalid)?;
            Some(self.series(a, tank, |tank, dt| {
                let r = tank.advance(dt, step)?;
                Ok(End {
                    state: r.state,
                    flow: tank.outlet()?.mass_flow_kg_s,
                    heat: r.wall_heat_j,
                    sonic: r.sonic_end_s,
                    equal: None,
                })
            })?)
        } else {
            None
        };
        Ok(Comparison {
            method: "isolated_vessel_comparison/v1",
            initial_mass_kg,
            adiabatic,
            isothermal,
            finite_exchange,
        })
    }

    fn segment(&self, duration_s: f64) -> Segment {
        Segment {
            duration_s,
            area_start_m2: self.area_m2,
            area_end_m2: self.area_m2,
            back_pressure_pa_abs: self.back_pressure_pa_abs,
        }
    }

    fn series<T: Copy>(
        &self,
        start: Blowdown,
        mut tank: T,
        advance: impl Fn(&mut T, f64) -> std::result::Result<End, BlowdownError>,
    ) -> Result<Series> {
        let flow = start
            .outlet(self.area_m2, self.back_pressure_pa_abs)
            .map_err(invalid)?;
        let mut series = Series::default();
        series.samples.push(Sample {
            time_s: 0.,
            pressure_pa_abs: self.pressure_pa_abs,
            temperature_k: self.temperature_k,
            discharged_mass_kg: 0.,
            mass_flow_kg_s: flow.mass_flow_kg_s,
            wall_heat_j: 0.,
        });
        let mut t = 0.;
        let mut heat = 0.;
        for k in 1..=INTERVALS {
            let next = self.duration_s * (k as f64 / INTERVALS as f64);
            let before = tank;
            let end = advance(&mut tank, next - t).map_err(invalid)?;
            if series.target_s.is_none() && end.state.pressure_pa_abs <= self.target_pa_abs {
                // Refine from the same left state each time. Do not interpolate samples.
                let (mut lo, mut hi) = (0., next - t);
                for _ in 0..52 {
                    let mid = 0.5 * (lo + hi);
                    let mut probe = before;
                    if advance(&mut probe, mid)
                        .map_err(invalid)?
                        .state
                        .pressure_pa_abs
                        > self.target_pa_abs
                    {
                        lo = mid;
                    } else {
                        hi = mid;
                    }
                }
                series.target_s = Some(t + hi);
            }
            series.sonic_end_s = series.sonic_end_s.or(end.sonic.map(|dt| t + dt));
            series.equalization_s = series.equalization_s.or(end.equal.map(|dt| t + dt));
            heat += end.heat;
            if !heat.is_finite() {
                return Err(invalid(BlowdownError::NumericalRange));
            }
            series.samples.push(Sample {
                time_s: next,
                pressure_pa_abs: end.state.pressure_pa_abs,
                temperature_k: end.state.temperature_k,
                discharged_mass_kg: start.state().mass_kg - end.state.mass_kg,
                mass_flow_kg_s: end.flow,
                wall_heat_j: heat,
            });
            t = next;
        }
        Ok(series)
    }
}

struct End {
    state: State,
    flow: f64,
    heat: f64,
    sonic: Option<f64>,
    equal: Option<f64>,
}

#[cfg(test)]
mod tests {
    use super::*;
    fn air() -> Study {
        serde_json::from_str(include_str!(
            "../../../../docs/science/validation/transient/e06/cuve/etude/air.json"
        ))
        .unwrap()
    }

    #[test]
    fn threshold_is_refined_and_not_rounded_to_the_next_sample() {
        let s = air();
        let r = s.compare().unwrap();
        assert!((r.adiabatic.sonic_end_s.unwrap() - 16.91025).abs() < 0.00001);
        let mut longer = s;
        longer.duration_s *= 1.71;
        let l = longer.compare().unwrap();
        for (curve, other) in [(&r.adiabatic, &l.adiabatic), (&r.isothermal, &l.isothermal)] {
            let time = curve.target_s.unwrap();
            assert!((time - other.target_s.unwrap()).abs() < 1e-8);
            assert!(time > curve.sonic_end_s.unwrap());
            assert!(time < curve.equalization_s.unwrap());
            assert_eq!(curve.samples.len(), INTERVALS + 1);
            for w in curve.samples.windows(2) {
                let x = &w[0];
                let y = &w[1];
                assert!(x.time_s < y.time_s && x.pressure_pa_abs >= y.pressure_pa_abs);
                assert!(x.discharged_mass_kg <= y.discharged_mass_kg);
                let mass =
                    y.pressure_pa_abs * s.volume_m3 / (s.gas_constant_j_kg_k * y.temperature_k);
                assert!((mass + y.discharged_mass_kg - r.initial_mass_kg).abs() < 1e-12);
                assert_eq!(y.time_s >= time, y.pressure_pa_abs <= s.target_pa_abs);
            }
            assert_eq!(curve.samples.last().unwrap().mass_flow_kg_s, 0.);
        }
        let last = &r.isothermal.samples[INTERVALS];
        assert!(
            (last.wall_heat_j - s.volume_m3 * (s.pressure_pa_abs - s.back_pressure_pa_abs)).abs()
                < 1e-8
        );
        assert!(r.adiabatic.samples.iter().all(|p| p.wall_heat_j == 0.));
    }

    #[test]
    fn no_crossings_during_a_short_run_and_no_sonic_event_when_initially_subsonic() {
        let mut s = air();
        s.duration_s = 1.;
        let r = s.compare().unwrap();
        for c in [r.adiabatic, r.isothermal] {
            assert!(c.target_s.is_none() && c.sonic_end_s.is_none() && c.equalization_s.is_none());
        }
        s.pressure_pa_abs = 160000.;
        s.duration_s = 45.;
        let r = s.compare().unwrap();
        for c in [r.adiabatic, r.isothermal] {
            assert!(c.sonic_end_s.is_none());
            assert!(c.target_s.unwrap() < c.equalization_s.unwrap());
        }
    }
}
