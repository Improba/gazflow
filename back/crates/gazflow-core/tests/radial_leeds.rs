//! Open water experiment at Leeds. Follow radial57/protocole-leeds.md before running.
//! Data by Meibodi and Rees (University of Leeds, 2023), doi:10.5518/1439, CC BY 4.0.
use std::f64::consts::PI;

use gazflow_core::{
    result::Fingerprint,
    thermal::multilayer::{Annulus, Gas, Input},
    units::Temperature,
};

type Observation = (u32, f64, f64); // seconds, inlet and measured outlet in °C

#[derive(Clone, Copy)]
struct Trial {
    axial: usize,
    sand: usize,
    substeps: u32,
    initial_c: f64,
    radius_m: f64,
    hold: bool,
}

impl Trial {
    fn predict(self, inlet_c: &[f64]) -> Vec<f64> {
        let copper = Annulus {
            outer_radius_m: 0.0075,
            volumetric_capacity_j_m3_k: 8960.0 * 385.0,
            conductivity_w_m_k: 401.0,
            cells: 1,
        };
        let ri = 0.0068;
        // The bare tube is split into two identical copper materials.
        let model = Input {
            inner_radius_m: ri,
            gas_film_w_m2_k: 1551.0,
            wall: Annulus {
                outer_radius_m: (ri * copper.outer_radius_m).sqrt(),
                ..copper
            },
            wall_coating_contact_m2_k_w: 0.0,
            coating: copper,
            coating_soil_contact_m2_k_w: 0.0,
            soil: Annulus {
                outer_radius_m: self.radius_m,
                volumetric_capacity_j_m3_k: 1442.0 * 667.0,
                conductivity_w_m_k: 0.173,
                cells: self.sand,
            },
        }
        .build()
        .unwrap();
        let initial = Temperature::from_celsius(self.initial_c).unwrap();
        let far = Temperature::from_celsius(16.2).unwrap();
        let mut line = vec![(initial, model.steady(initial, initial).unwrap()); self.axial];
        let mut outlet = vec![self.initial_c];
        let n = self.substeps;
        let dt = 200.0 / f64::from(n);
        let dx = 15.5 / self.axial as f64;
        let capacity = 998.0 * 4181.0 * PI * ri * ri;
        let courant = 0.246 * dt / dx;
        for pair in inlet_c.windows(2) {
            for j in 1..=n {
                let fraction = if self.hold {
                    0.0
                } else {
                    f64::from(j) / f64::from(n)
                };
                let inlet = pair[0] + fraction * (pair[1] - pair[0]);
                let mut upstream = Temperature::from_celsius(inlet).unwrap();
                for (water, solid) in &mut line {
                    // Upwind backward Euler. Move the advective outflow to the
                    // diagonal and combine the old water and new upstream states.
                    let effective =
                        (water.kelvin() + courant * upstream.kelvin()) / (1.0 + courant);
                    let step = model
                        .step(
                            solid,
                            Gas::Finite {
                                initial_k: Temperature::from_kelvin(effective).unwrap(),
                                capacity_j_m_k: capacity * (1.0 + courant),
                            },
                            far,
                            dt,
                        )
                        .unwrap();
                    let stored = capacity * (step.gas_k.kelvin() - water.kelvin());
                    let advected = capacity * courant * (upstream.kelvin() - step.gas_k.kelvin());
                    let total = stored + step.storage_change_j_m.iter().sum::<f64>();
                    assert!((stored - advected + step.gas_to_wall_j_m).abs() < 1e-6);
                    assert!((total - advected + step.soil_to_far_j_m).abs() < 1e-6);
                    upstream = step.gas_k;
                    *water = step.gas_k;
                    *solid = step.state;
                }
            }
            outlet.push(line.last().unwrap().0.celsius());
        }
        outlet
    }
}

#[test]
#[ignore = "requires measured series prepared with radial57/leeds.py"]
fn leeds_water() {
    let source = std::fs::read("../../../docs/temp/leeds57.json").unwrap();
    assert_eq!(
        Fingerprint::from_bytes(&source).as_str(),
        "0e00e3348afc472bb425f95efd4497d94a644dddacde08bf3a79bfb5cf8997f8"
    );
    let measurements: Vec<Observation> = serde_json::from_slice(&source).unwrap();
    assert_eq!(measurements.len(), 757);
    let inlet: Vec<_> = measurements.iter().map(|x| x.1).collect();
    let main = Trial {
        axial: 16,
        sand: 32,
        substeps: 8,
        initial_c: 16.0,
        radius_m: 0.20 / PI.sqrt(),
        hold: false,
    };
    let mut baseline = Vec::new();
    for (name, variant) in [
        ("base", main),
        ("axial", Trial { axial: 32, ..main }),
        (
            "time",
            Trial {
                substeps: 16,
                ..main
            },
        ),
        ("sand", Trial { sand: 64, ..main }),
        (
            "radius",
            Trial {
                radius_m: 0.045,
                ..main
            },
        ),
        (
            "warm",
            Trial {
                initial_c: 21.8,
                ..main
            },
        ),
        ("hold", Trial { hold: true, ..main }),
    ] {
        let predicted = variant.predict(&inlet);
        assert_eq!(predicted.len(), measurements.len());
        if baseline.is_empty() {
            baseline.clone_from(&predicted);
        }
        let mut peak = (0.0, 0);
        let (mut bias, mut mae, mut change) = (0.0, 0.0, 0.0_f64);
        for (i, &(time, _, observed)) in measurements.iter().enumerate().skip(1) {
            assert_eq!(time as usize, 200 * i);
            let d = predicted[i] - observed;
            assert!(d.is_finite());
            bias += d;
            mae += d.abs();
            if d.abs() > peak.0 {
                peak = (d.abs(), time);
            }
            change = change.max((predicted[i] - baseline[i]).abs());
        }
        eprintln!(
            "{name} 0/1/24/42 h = {:.6?}, bias={:.6}, MAE={:.6}, max={:.6} at {} s, max vs base={change:.6}",
            [predicted[0], predicted[18], predicted[432], predicted[756]],
            bias / 756.0,
            mae / 756.0,
            peak.0,
            peak.1,
        );
    }
}
