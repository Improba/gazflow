//! Analytical benchmark for instantaneous full-bore opening of an isolated tube.
//! Ideal nitrogen, no friction or heat transfer. Stops at the first return to a lip.
use crate::{Result, StudyError};
use serde::{Deserialize, Serialize};
use std::f64::consts::PI;

const R: f64 = 8.314_462_618_153_24 / 0.028_013_4;
const LIP_SOUND_RATIO: f64 = 5. / 6.;
const RETURN: f64 = 216. / 125.;
const INTERVALS: usize = 120;

/// SI inputs. Positions increase from the left closed end.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Study {
    pub length_m: f64,
    pub opening_m: f64,
    pub diameter_m: f64,
    pub pressure_pa_abs: f64,
    pub temperature_k: f64,
    pub back_pressure_pa_abs: f64,
    pub sensors_m: Vec<f64>,
}

/// Common time window for the two independent half-tubes.
#[derive(Debug, Serialize)]
pub struct Report {
    pub method: String,
    pub sound_speed_m_s: f64,
    pub horizon_s: f64,
    pub lip_pressure_pa_abs: f64,
    pub mass_flow_per_lip_kg_s: f64,
    pub initial_mass_kg: f64,
    pub sensors: Vec<Sensor>,
    pub samples: Vec<Sample>,
}

/// Geometric arrival of the direct and reflected fronts, even outside the window.
#[derive(Debug, Serialize)]
pub struct Sensor {
    pub position_m: f64,
    pub arrival_s: f64,
    pub reflection_s: f64,
}

/// Total discharge from both lips and absolute pressures in input order.
#[derive(Debug, Serialize)]
pub struct Sample {
    pub time_s: f64,
    pub discharged_mass_kg: f64,
    pub pressures_pa_abs: Vec<f64>,
}

fn positive(field: &str, value: f64) -> Result<f64> {
    if value > 0. && value.is_normal() {
        Ok(value)
    } else {
        Err(StudyError::input(
            field,
            "Valeur ou échelle de calcul non positive ou non représentable. Vérifier les unités.",
        ))
    }
}

impl Study {
    fn side_length(&self, position: f64) -> f64 {
        if position < self.opening_m {
            self.opening_m
        } else {
            self.length_m - self.opening_m
        }
    }

    fn sensor(&self, position_m: f64, sound: f64) -> Result<Sensor> {
        let travel = positive("sensors_m", self.side_length(position_m) / sound)?;
        let arrival_s = positive("sensors_m", (position_m - self.opening_m).abs() / sound)?;
        let x = positive("sensors_m", arrival_s / travel)?;
        let reflection_s = positive("sensors_m", travel * reflection_time(x))?;
        Ok(Sensor {
            position_m,
            arrival_s,
            reflection_s,
        })
    }

    fn pressure(&self, sensor: &Sensor, time_s: f64, sound: f64) -> f64 {
        if time_s <= sensor.arrival_s {
            return self.pressure_pa_abs;
        }
        let c = if time_s <= sensor.reflection_s {
            (5. + sensor.arrival_s / time_s) / 6.
        } else {
            let travel = self.side_length(sensor.position_m) / sound;
            reflected_sound(sensor.arrival_s / travel, time_s / travel)
        };
        self.pressure_pa_abs * c.powi(7)
    }

    /// Evaluate 121 equally spaced instants, including both ends of the window.
    pub fn solve(&self) -> Result<Report> {
        positive("length_m", self.length_m)?;
        positive("diameter_m", self.diameter_m)?;
        positive("pressure_pa_abs", self.pressure_pa_abs)?;
        positive("temperature_k", self.temperature_k)?;
        positive("back_pressure_pa_abs", self.back_pressure_pa_abs)?;
        if !(self.opening_m > 0. && self.opening_m < self.length_m) {
            return Err(StudyError::input(
                "opening_m",
                "Placer l’ouverture strictement entre les deux fonds.",
            ));
        }
        if !(1..=8).contains(&self.sensors_m.len()) {
            return Err(StudyError::input("sensors_m", "Choisir de 1 à 8 capteurs."));
        }
        for (i, &position) in self.sensors_m.iter().enumerate() {
            if !(0.0..=self.length_m).contains(&position)
                || position == self.opening_m
                || self.sensors_m[..i].contains(&position)
            {
                return Err(StudyError::input(
                    "sensors_m",
                    "Positions distinctes dans le tube, fonds inclus et ouverture exclue.",
                ));
            }
        }

        let lip_pressure_pa_abs = positive(
            "pressure_pa_abs",
            self.pressure_pa_abs * LIP_SOUND_RATIO.powi(7),
        )?;
        if self.back_pressure_pa_abs >= lip_pressure_pa_abs {
            return Err(StudyError::input(
                "back_pressure_pa_abs",
                "Contre-pression requise strictement inférieure à la pression sonique p₀ (5/6)⁷.",
            ));
        }

        let rt = positive("temperature_k", R * self.temperature_k)?;
        let sound_speed_m_s = positive("temperature_k", (1.4 * rt).sqrt())?;
        let rho = positive("pressure_pa_abs", self.pressure_pa_abs / rt)?;
        let area = positive("diameter_m", PI * (self.diameter_m / 2.).powi(2))?;
        let linear_mass = positive("diameter_m", rho * area)?;
        let initial_mass_kg = positive("length_m", linear_mass * self.length_m)?;
        let mass_flow_per_lip_kg_s = positive(
            "diameter_m",
            linear_mass * LIP_SOUND_RATIO.powi(6) * sound_speed_m_s,
        )?;
        let shortest = self.opening_m.min(self.length_m - self.opening_m);
        let horizon_s = positive("opening_m", RETURN * (shortest / sound_speed_m_s))?;
        let step = positive("opening_m", horizon_s / INTERVALS as f64)?;
        positive("opening_m", mass_flow_per_lip_kg_s * step)?;
        positive("length_m", mass_flow_per_lip_kg_s * horizon_s * 2.)?;

        let sensors = self
            .sensors_m
            .iter()
            .map(|&position| self.sensor(position, sound_speed_m_s))
            .collect::<Result<Vec<_>>>()?;
        let samples = (0..=INTERVALS)
            .map(|i| {
                let time_s = horizon_s * (i as f64 / INTERVALS as f64);
                Sample {
                    time_s,
                    discharged_mass_kg: mass_flow_per_lip_kg_s * time_s * 2.,
                    pressures_pa_abs: sensors
                        .iter()
                        .map(|sensor| self.pressure(sensor, time_s, sound_speed_m_s))
                        .collect(),
                }
            })
            .collect();
        Ok(Report {
            method: "isolated_tube_first_return/v1".to_owned(),
            sound_speed_m_s,
            horizon_s,
            lip_pressure_pa_abs,
            mass_flow_per_lip_kg_s,
            initial_mass_kg,
            sensors,
            samples,
        })
    }
}

// X is measured from the lip in units of the distance to the closed end.
// The reflected front follows X = y²(6 - 5y), y = T^(1/3), T = t a₀ / distance.
fn reflection_time(x: f64) -> f64 {
    let (mut lo, mut hi) = (1.0_f64, 1.2);
    for _ in 0..52 {
        let y = (lo + hi) / 2.;
        if y * y * (6. - 5. * y) > x {
            lo = y;
        } else {
            hi = y;
        }
    }
    ((lo + hi) / 2.).powi(3)
}

// Invert the hodograph at fixed T using the sound ratio alone. See tube49/README.md.
// On the physical branch X increases with c. Beyond the wall d² becomes negative,
// so the same comparison also brackets the root at X = 1 without a square root.
fn reflected_sound(x: f64, t: f64) -> f64 {
    let (mut lo, mut hi) = (1. / t.cbrt(), 1.);
    for _ in 0..52 {
        let c = (lo + hi) / 2.;
        let u = t * c.powi(3);
        let z = (u - 1.) / (3. + (3. + 6. * u).sqrt());
        let d2 = (1. - c).powi(2) - 4. * c * z;
        let k = 5. * t - (1. + c + 2. * z) / c.powi(2);
        if d2 * k.powi(2) > (1. - x).powi(2) {
            lo = c;
        } else {
            hi = c;
        }
    }
    (lo + hi) / 2.
}

#[cfg(test)]
mod tests {
    use super::*;

    fn nitrogen() -> Study {
        serde_json::from_str(include_str!(
            "../../../../docs/science/validation/transient/e06/tube49/azote.json"
        ))
        .unwrap()
    }

    fn close(actual: f64, expected: f64) {
        assert!(
            (actual - expected).abs() <= 2e-13 * expected.abs(),
            "{actual} != {expected}"
        );
    }

    #[test]
    fn nitrogen_reference_from_two_invariant_hodograph() {
        let study = nitrogen();
        let report = study.solve().unwrap();
        close(report.sound_speed_m_s, 343.0097635069584);
        close(report.lip_pressure_pa_abs, 1431688.8503086423);
        close(report.mass_flow_per_lip_kg_s, 9.167726530173331);
        close(report.initial_mass_kg, 9.840879136646608);
        close(report.horizon_s, 0.3105978993447478);
        close(report.sensors[1].arrival_s, 0.08987207735669786);
        close(report.sensors[1].reflection_s, 0.25274895977070533);
        close(report.sensors[2].reflection_s, 0.2827702841673064);
        assert_eq!(report.samples.len(), 121);
        let first = &report.samples[0];
        assert_eq!(first.time_s, 0.);
        assert_eq!(first.discharged_mass_kg, 0.);
        assert_eq!(first.pressures_pa_abs, vec![study.pressure_pa_abs; 4]);
        let middle = &report.samples[60];
        close(middle.pressures_pa_abs[1], 3081709.3976593874);
        close(middle.pressures_pa_abs[2], 2122637.4171619006);
        let last = &report.samples[120];
        assert_eq!(last.time_s, report.horizon_s);
        close(last.discharged_mass_kg, 5.6949532040779);
        close(last.pressures_pa_abs[0], 1579119.593380463);
        close(last.pressures_pa_abs[1], 1541802.3946829883);
        close(last.pressures_pa_abs[2], 1495587.8484454385);
        for (i, sample) in report.samples.iter().enumerate() {
            close(sample.time_s, i as f64 * report.horizon_s / 120.);
            assert_eq!(sample.pressures_pa_abs[0], sample.pressures_pa_abs[3]);
        }
    }

    #[test]
    fn exact_reflected_states_and_front_matching() {
        // Rational (X,T) from the primitive I(r,s) in rupture40/methode.md,
        // respectively (r,s) = (1/10,1/20), (1/8,1/32), (1/16,1/16).
        close(
            reflected_sound(1004274. / 1419857., 2394080. / 1419857.),
            17. / 20.,
        );
        close(
            reflected_sound(704486. / 1594323., 8184832. / 4782969.),
            27. / 32.,
        );
        close(reflected_sound(1., 25763. / 16807.), 7. / 8.);
        for x in [0., 0.01, 0.5, 0.99999, 1.] {
            let t = reflection_time(x);
            close(reflected_sound(x, t), (5. + x / t) / 6.);
        }
        close(reflection_time(0.), RETURN);
        close(reflection_time(1.), 1.);
    }

    #[test]
    fn off_center_opening_limits_both_sides_and_preserves_input_order() {
        let mut study = nitrogen();
        study.length_m = 100.;
        study.opening_m = 20.;
        study.sensors_m = vec![100., 10., 0., 30.];
        let report = study.solve().unwrap();
        close(report.horizon_s, 1.728 * 20. / report.sound_speed_m_s);
        let far = &report.sensors[0];
        assert!(far.arrival_s > report.horizon_s);
        assert_eq!(far.arrival_s, far.reflection_s);
        assert!(report.sensors[1].reflection_s < report.horizon_s);
        assert!(report.sensors[3].reflection_s > report.horizon_s);
        assert_eq!(report.sensors[1].arrival_s, report.sensors[3].arrival_s);
        for sample in &report.samples {
            let p = &sample.pressures_pa_abs;
            assert_eq!(p[0], study.pressure_pa_abs);
            if sample.time_s <= report.sensors[1].reflection_s {
                assert_eq!(p[1], p[3]);
            } else {
                assert!(p[1] < p[3]);
            }
        }
        study.opening_m = 80.;
        study.sensors_m = vec![0., 90., 100., 70.];
        let mirror = study.solve().unwrap();
        for (a, b) in report.samples.iter().zip(mirror.samples) {
            assert_eq!(a.pressures_pa_abs, b.pressures_pa_abs);
            assert_eq!(a.discharged_mass_kg, b.discharged_mass_kg);
        }
    }

    // Integrate density recovered from the pressure profile. Split Simpson panels
    // at the front to avoid integrating through a slope discontinuity.
    fn remaining(study: &Study, report: &Report, time_s: f64, end: f64) -> f64 {
        let length = (end - study.opening_m).abs();
        let sound = report.sound_speed_m_s;
        let t = time_s * sound / length;
        let front = if t <= 1. {
            t
        } else {
            (6. * t.cbrt().powi(2) - 5. * t).clamp(0., 1.)
        };
        let density = |x: f64| {
            let position = study.opening_m + (end - study.opening_m) * x;
            let p = if position == study.opening_m {
                report.lip_pressure_pa_abs
            } else {
                let sensor = study.sensor(position, sound).unwrap();
                study.pressure(&sensor, time_s, sound)
            };
            let rho0 = study.pressure_pa_abs / (R * study.temperature_k);
            rho0 * (p / study.pressure_pa_abs).powf(5. / 7.)
        };
        let mut integral = 0.;
        for (a, b) in [(0., front), (front, 1.)] {
            let h = (b - a) / 128.;
            for i in 0..128 {
                let x = a + i as f64 * h;
                integral += h * (density(x) + 4. * density(x + h / 2.) + density(x + h)) / 6.;
            }
        }
        length * PI * study.diameter_m.powi(2) / 4. * integral
    }

    #[test]
    fn integrated_inventory_balances_each_lip_before_and_after_reflection() {
        for opening_m in [61.654, 32., 75.] {
            let study = Study {
                opening_m,
                ..nitrogen()
            };
            let report = study.solve().unwrap();
            for index in [1, 50, 69, 70, 95, 120] {
                let sample = &report.samples[index];
                for end in [0., study.length_m] {
                    let initial = report.initial_mass_kg * (end - opening_m).abs() / study.length_m;
                    let stock = remaining(&study, &report, sample.time_s, end);
                    let residual = stock + sample.discharged_mass_kg / 2. - initial;
                    assert!(residual.abs() < 1e-10 * initial, "{residual} kg");
                }
            }
        }
    }

    #[test]
    fn rejects_invalid_geometry_sensors_unchoked_lips_and_unrepresentable_scales() {
        let study = nitrogen();
        let lip = study.solve().unwrap().lip_pressure_pa_abs;
        for back_pressure_pa_abs in [0., f64::NAN, lip, lip + 1.] {
            assert!(
                Study {
                    back_pressure_pa_abs,
                    ..study.clone()
                }
                .solve()
                .is_err()
            );
        }
        for opening_m in [-1., 0., study.length_m, f64::INFINITY] {
            assert!(
                Study {
                    opening_m,
                    ..study.clone()
                }
                .solve()
                .is_err()
            );
        }
        for sensors_m in [
            vec![],
            vec![1., 1.],
            vec![-1.],
            vec![study.opening_m],
            vec![study.length_m + 1.],
            vec![f64::NAN],
            (0..9).map(f64::from).collect(),
        ] {
            assert!(
                Study {
                    sensors_m,
                    ..study.clone()
                }
                .solve()
                .is_err()
            );
        }
        for diameter_m in [0., -1., f64::MAX, 1e-200] {
            assert!(
                Study {
                    diameter_m,
                    ..study.clone()
                }
                .solve()
                .is_err()
            );
        }
        for temperature_k in [0., -1., f64::MAX] {
            assert!(
                Study {
                    temperature_k,
                    ..study.clone()
                }
                .solve()
                .is_err()
            );
        }
        let mut json: serde_json::Value = serde_json::from_str(include_str!(
            "../../../../docs/science/validation/transient/e06/tube49/azote.json"
        ))
        .unwrap();
        json["gamma"] = 1.4.into();
        assert!(serde_json::from_value::<Study>(json).is_err());
    }
}
