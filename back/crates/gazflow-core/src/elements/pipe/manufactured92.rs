//! V3 local truncation checks. See docs/science/validation/manufactured92/protocol.md.
use super::{IsothermalGas, PipeCell, PipeFriction};
use crate::{
    gas::{
        composition::{Component, Composition},
        eos::IdealGas,
    },
    transient::{
        integrator::{IMPLICIT_WEIGHT, INITIAL_BDF_WEIGHT, TR_BDF2_GAMMA},
        pipe::{
            MomentumModel, PipeForcing, PipeHistory, PipePorts, box_with_forcing,
            inverse_cfl_bound_seconds, previous_momentum_rate,
        },
    },
    units::Temperature,
};
use std::f64::consts::{FRAC_PI_4, TAU};

const D: f64 = 0.8;
const A: f64 = FRAC_PI_4 * D * D;
const CHI: f64 = 150_000.;
const G: f64 = 9.80665;
const ETA: f64 = 0.94;
const LAMBDA: f64 = 0.016;
const K: f64 = TAU / 4000.;
const OMEGA: f64 = TAU / 32.;

#[derive(Debug, Copy, Clone)]
enum Sweep {
    Space { convective: bool },
    Time,
}

#[derive(Debug, Copy, Clone)]
struct Case {
    sweep: Sweep,
    sign: f64,
}

struct Sample {
    ports: PipePorts<f64>,
    history: PipeHistory,
    source: [f64; 2],
}

impl Case {
    fn slope(self) -> f64 {
        match self.sweep {
            Sweep::Space { .. } => 0.03,
            Sweep::Time => 0.,
        }
    }

    fn convection(self) -> bool {
        !matches!(self.sweep, Sweep::Space { convective: false })
    }

    // Fields and continuous sources. No calls to the EOS, pipe law or time integrator.
    fn exact(self, x: f64, t: f64) -> (f64, f64, [f64; 2]) {
        let (p, q, pt, qt, px, qx) = match self.sweep {
            Sweep::Space { .. } => {
                let (s, c) = (K * x).sin_cos();
                let (s2, c2) = (2. * K * x).sin_cos();
                (
                    4e6 + 40000. * s + 5000. * t * c,
                    self.sign * (110. + 24. * c2 + 3. * t * s),
                    5000. * c,
                    self.sign * 3. * s,
                    K * (40000. * c - 5000. * t * s),
                    self.sign * K * (-48. * s2 + 3. * t * c),
                )
            }
            Sweep::Time => {
                let (s, c) = (OMEGA * t).sin_cos();
                (
                    4e6 + 20000. * s,
                    self.sign * (110. + 30. * c),
                    20000. * OMEGA * c,
                    -self.sign * 30. * OMEGA * s,
                    0.,
                    0.,
                )
            }
        };
        let convection = if self.convection() {
            CHI / A * (2. * q * qx / p - (q / p).powi(2) * px)
        } else {
            0.
        };
        let friction = LAMBDA * CHI * q * q.abs() / (2. * D * A * ETA * ETA * p);
        let gravity = A * G * self.slope() * p / CHI;
        (
            p,
            q,
            [
                A * pt / CHI + qx,
                qt + A * px + convection + friction + gravity,
            ],
        )
    }

    fn sample(self, x: f64, length: f64, t: f64) -> Sample {
        let ends = [x, x + length].map(|x| self.exact(x, t));
        let ports = PipePorts {
            pressure_pa_abs: ends.map(|state| state.0),
            mass_flow_kg_s: ends.map(|state| state.1),
        };
        Sample {
            ports,
            history: PipeHistory {
                density_kg_m3: ports.pressure_pa_abs.map(|p| p / CHI),
                mass_flow_kg_s: ports.mass_flow_kg_s,
            },
            source: self.exact(x + length / 2., t).2,
        }
    }

    // One level. Rows are Euler, trapezoid and BDF. Columns are continuity and momentum.
    fn errors(self, gas: &IsothermalGas<IdealGas>, level: i32) -> [[f64; 2]; 3] {
        let (count, length, starts, h) = match self.sweep {
            Sweep::Space { .. } => (16 << level, 250. / 2_f64.powi(level), 2, 2.),
            Sweep::Time => (1, 25., 16, 2. / 2_f64.powi(level)),
        };
        let cell = PipeCell {
            length_m: length,
            diameter_m: D,
            roughness_m: 0.,
            elevation_change_m: length * self.slope(),
            efficiency: ETA,
            friction: PipeFriction::Constant(LAMBDA),
        };
        let model = MomentumModel::Inertial {
            convective: self.convection(),
        };
        let s = 2. * G * cell.elevation_change_m / CHI;
        let effective = if s == 0. {
            length
        } else {
            length * s.exp_m1() / s
        };
        let dh = IMPLICIT_WEIGHT * h;
        let mut floor = 0_f64;
        let mut maxima = [[0_f64; 2]; 3];

        for i in 0..count {
            for j in 0..starts {
                let [old, mid, end] = [0., TR_BDF2_GAMMA, 1.].map(|fraction| {
                    let state = self.sample(
                        f64::from(i) * length,
                        length,
                        2. * f64::from(j) + fraction * h,
                    );
                    let bound = inverse_cfl_bound_seconds(&cell, state.ports, gas, model).unwrap();
                    assert!(dh > bound && h > bound);
                    floor = floor.max(bound);
                    state
                });
                let rate = previous_momentum_rate(&cell, old.ports, old.history, gas, model, None)
                    .unwrap();
                let from = |state: &Sample, seconds| {
                    PipeForcing::euler(state.history, Some(state.ports.pressure_pa_abs), seconds)
                };
                let stages = [
                    (&end, from(&old, h)),
                    (&mid, from(&old, dh).trapezoid(rate)),
                    (
                        &end,
                        from(&mid, dh).with_earlier(
                            old.history,
                            old.ports.pressure_pa_abs,
                            INITIAL_BDF_WEIGHT,
                        ),
                    ),
                ];
                for (stage, (now, history)) in stages.into_iter().enumerate() {
                    let (r, _) =
                        box_with_forcing(&cell, now.ports, &history, gas, model, None).unwrap();
                    let [left, right] = now.ports.pressure_pa_abs;
                    let rates = [
                        r.continuity_kg_s / length,
                        -A * r.momentum_pa_squared / ((left + right) * effective),
                    ];
                    for (eq, value) in rates.into_iter().enumerate() {
                        let mut defect = value - now.source[eq];
                        if stage == 1 {
                            defect = (defect - old.source[eq]) / 2.;
                        }
                        assert!(defect.is_finite());
                        maxima[stage][eq] = maxima[stage][eq].max(defect.abs());
                    }
                }
            }
        }
        println!("{self:?} dx={length} h={h} floor={floor} errors={maxima:?}");
        if matches!(self.sweep, Sweep::Time) && level == 4 {
            // Next dyadic steps below the stage floors: TR-BDF2 at h/2, Euler at h/4.
            assert!(dh / 2. <= floor && h / 2. > floor && h / 4. <= floor);
            check_leading_terms(h, maxima);
        }
        maxima
    }

    fn check(self, gas: &IsothermalGas<IdealGas>) {
        let levels = match self.sweep {
            Sweep::Space { .. } => 4,
            Sweep::Time => 5,
        };
        let mut coarse = self.errors(gas, 0);
        for level in 1..levels {
            let fine = self.errors(gas, level);
            for stage in 0..3 {
                let minimum = if stage == 0 && matches!(self.sweep, Sweep::Time) {
                    0.9
                } else {
                    1.8
                };
                for eq in 0..2 {
                    let order = (coarse[stage][eq] / fine[stage][eq]).log2();
                    assert!(
                        order.is_finite() && order >= minimum,
                        "{self:?} level={level} stage={stage} eq={eq} order={order}"
                    );
                }
            }
            coarse = fine;
        }
    }
}

fn check_leading_terms(h: f64, errors: [[f64; 2]; 3]) {
    let gamma = 2. - 2_f64.sqrt();
    let coefficients = [
        h * OMEGA.powi(2) / 2.,
        (gamma * h).powi(2) * OMEGA.powi(3) / 12.,
        (1. - gamma) * h * h * OMEGA.powi(3) / 6.,
    ];
    for (row, factor) in errors.into_iter().zip(coefficients) {
        for (error, amplitude) in row.into_iter().zip([A * 20000. / CHI, 30.]) {
            let ratio = error / (amplitude * factor);
            assert!((ratio - 1.).abs() <= 0.01, "leading term ratio={ratio}");
        }
    }
}

#[test]
fn manufactured_cell_residuals_have_independent_space_and_time_orders() {
    let eos = IdealGas::with_specific_gas_constant(1750., 500.).unwrap();
    let mix = Composition::pure(Component::Methane);
    let gas = IsothermalGas::new(&eos, &mix, Temperature::from_kelvin(300.).unwrap())
        .with_constant_viscosity(1e-5)
        .unwrap();
    for sign in [1., -1.] {
        for sweep in [
            Sweep::Space { convective: false },
            Sweep::Space { convective: true },
            Sweep::Time,
        ] {
            Case { sweep, sign }.check(&gas);
        }
    }
}
