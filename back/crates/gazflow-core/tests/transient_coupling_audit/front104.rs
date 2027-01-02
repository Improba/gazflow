//! Separate time and mesh refinement. Only whole-pipe pressure, energy
//! and injected mass enter the slow-fill comparison.
use super::*;

fn parcel_energy(s: &TransientState) -> f64 {
    s.quality.as_ref().unwrap().transport.columns()["p"]
        .parcels()
        .map(|p| {
            let x = p.composition.fractions()[Component::Hydrogen as usize];
            p.mass_kg * (CP - R / mass(x)) * p.temperature().unwrap().kelvin()
        })
        .sum()
}

fn run(volumes: bool, cells: usize, steps: u32, x: f64, tin: f64) {
    experiment_on_grid(x, tin, cells, |network, config, initial, reverse| {
        let dt = DT / f64::from(steps);
        let injected = INPUT_KG / f64::from(steps);
        let mut state = initial.clone();
        let p0 = mean_pressure(initial);
        let u0 = parcel_energy(initial);
        let model = stamp(
            true,
            Integrator::ImplicitEuler,
            CompositionCoupling::Predicted,
        );
        let mut stepper = TransientStepper::new(network, config);
        stepper.set_coupling_replay(CouplingReplay::Correct);
        let d0 = stepper.ideal_pressure_defects_pa(initial).unwrap()["p"];
        let mut peak = (0_f64, 0_f64);
        let mut work = 0;
        let mut floor = 0_f64;
        let mut ledger = 0.;
        let mut peak_ledger = 0_f64;
        for i in 1..=steps {
            let solve = if volumes {
                TransientStepper::euler_with_parcel_volumes
            } else {
                TransientStepper::euler
            };
            let tag = if volumes { "FRONT109" } else { "FRONT104" };
            let solved = match solve(&mut stepper, reverse, &state, dt, model.clone()) {
                Ok(s) => s,
                Err(e) => {
                    println!(
                        "{tag} {}",
                        json!({"cells":cells,"steps":steps,"tin":tin,"refusal_step":i,"reason":e.to_string(),"work_before":work,"peak_d":peak.0,"peak_e":peak.1})
                    );
                    return;
                }
            };
            let v = solved.values();
            ledger += check_balance(&state, v, x, tin, injected);
            peak_ledger = peak_ledger.max(ledger.abs());
            work += v.numeric_factorizations;
            let limit = v.inverse_cfl.as_ref().unwrap().seconds;
            assert!(limit > 0. && limit < dt);
            floor = floor.max(limit);
            state = v.state.clone();
            let audit = stepper.ideal_cell_pressure_audit(&state).unwrap();
            let rows = &audit["p"];
            assert_eq!(rows.len(), cells);
            let d = rows.iter().map(|r| r.defect_pa).sum::<f64>() / cells as f64;
            let p = mean_pressure(&state);
            let (pq, _) = pressure_and_covariance(&state);
            assert!((d - (p - pq)).abs() < 1e-5);
            let b = f64::from(i) * injected;
            let e = p - filling_pressure(p0, x, tin, b);
            let du = parcel_energy(&state) - u0 - b * CP * tin;
            assert!((du - ledger - VOLUME * (d - d0)).abs() < VOLUME * 1e-5);
            peak = (peak.0.max(d.abs()), peak.1.max(e.abs()));
            if x == 0. {
                assert!(
                    rows.iter()
                        .all(|r| r.covariance_pa.abs() < 1e-5 && !r.heterogeneous)
                );
            }
            if i == steps {
                let c = rows.iter().map(|r| r.covariance_pa.abs()).sum::<f64>() / cells as f64;
                let local = rows.iter().map(|r| r.defect_pa.abs()).fold(0., f64::max);
                let rest = rows
                    .iter()
                    .map(|r| (r.defect_pa + r.covariance_pa).abs())
                    .fold(0., f64::max);
                let mixed = rows.iter().filter(|r| r.heterogeneous).count();
                let pressures = state.pipes["p"].iter().map(|p| p.pressure_pa_abs);
                let spread = pressures.clone().fold(f64::NEG_INFINITY, f64::max)
                    - pressures.fold(f64::INFINITY, f64::min);
                println!(
                    "{tag} {}",
                    json!({"cells":cells,"steps":steps,"tin":tin,"d":d,"e":e,"peak_d":peak.0,"peak_e":peak.1,"avg_abs_c":c,"max_abs_d":local,"max_rest":rest,"mixed":mixed,"spread":spread,"work":work,"floor":floor,"parcel_energy_j":du,"max_ledger_j":peak_ledger})
                );
            }
        }
    });
}

#[test]
#[ignore = "emit the full front104 campaign with unresolved trajectories"]
fn refine_thermal_front() {
    refine_thermal_front_mode(false);
}

#[test]
#[ignore = "front109 fixed-grid storage comparison"]
fn volume109_refine_thermal_front() {
    refine_thermal_front_mode(true);
}

fn refine_thermal_front_mode(volumes: bool) {
    for (x, tin) in [
        (0., T0),
        (0.1, T0 * mass(0.1) / M0),
        (0.1, 285.),
        (0.1, 315.),
    ] {
        for cells in [1, 4, 8, 16, 32, 64] {
            for steps in [16, 32, 64] {
                run(volumes, cells, steps, x, tin);
            }
        }
    }
}

#[test]
fn cell_audit_detects_local_errors_cancelling_in_a_pipe_mean() {
    experiment_on_grid(0., T0, 4, |network, config, initial, _| {
        let stepper = TransientStepper::new(network, config);
        let before = stepper.ideal_cell_pressure_audit(initial).unwrap();
        let mut profile = initial.clone();
        let points = profile.pipes.get_mut("p").unwrap();
        points[1].pressure_pa_abs += 1200.;
        points[3].pressure_pa_abs -= 1200.;
        let audit = stepper.ideal_cell_pressure_audit(&profile).unwrap();
        for (i, (a, b)) in audit["p"].iter().zip(&before["p"]).enumerate() {
            let change = if i < 2 { 600. } else { -600. };
            assert!((a.defect_pa - b.defect_pa - change).abs() < 1e-5);
        }
        assert!(
            (stepper.ideal_pressure_defects_pa(initial).unwrap()["p"]
                - stepper.ideal_pressure_defects_pa(&profile).unwrap()["p"])
                .abs()
                < 1e-5
        );
        profile.pipe_cell_density_kg_m3.get_mut("p").unwrap()[0][0] *= 2.;
        assert!(stepper.ideal_cell_pressure_audit(&profile).is_err());
    });
}
