//! Experimental closure is explicit, persistent and restricted to its model.
use super::*;

#[test]
fn parcel_volume_restart_and_scope() {
    experiment_on_grid(0.1, 285., 4, |net, cfg, initial, reverse| {
        let model = stamp(
            true,
            Integrator::ImplicitEuler,
            CompositionCoupling::Predicted,
        );
        let mut solver = TransientStepper::new(net, cfg);
        let dt = DT / 16.;
        assert!(
            solver
                .euler_with_parcel_volumes(reverse, initial, dt, model.clone())
                .is_err()
        );
        solver.set_coupling_replay(CouplingReplay::Correct);
        let first = solver
            .euler_with_parcel_volumes(reverse, initial, dt, model.clone())
            .unwrap();
        let original = &first.values().state;
        let saved = serde_json::to_vec(original).unwrap();
        let resumed: TransientState = serde_json::from_slice(&saved).unwrap();
        assert_eq!(serde_json::to_vec(&resumed).unwrap(), saved);
        let stamped: ModelStamp =
            serde_json::from_slice(&serde_json::to_vec(first.stamp()).unwrap()).unwrap();
        assert!(stamped.uses_parcel_volumes());
        assert!(!model.uses_parcel_volumes());
        let next = solver
            .euler_with_parcel_volumes(reverse, original, dt, model.clone())
            .unwrap();
        let mut fresh = TransientStepper::new(net, cfg);
        fresh.set_coupling_replay(CouplingReplay::Correct);
        assert!(fresh.euler(reverse, &resumed, dt, model.clone()).is_err());
        let tr = stamp(true, Integrator::TrBdf2, CompositionCoupling::Predicted);
        assert!(fresh.tr_bdf2(reverse, reverse, &resumed, dt, tr).is_err());
        let replay = fresh.euler(reverse, &resumed, dt, stamped).unwrap();
        // The serialized state is exact. A cold LU can change Newton roundoff.
        check_balance(original, next.values(), 0.1, 285., 4. * dt);
        check_balance(&resumed, replay.values(), 0.1, 285., 4. * dt);
        let a = &next.values().state.pipes["p"];
        let b = &replay.values().state.pipes["p"];
        assert_eq!(a.len(), b.len());
        let pressure_tol = cfg.hydraulic.thermal.unwrap().pressure_tolerance_pa;
        let flow_tol = model.solver_options().step_control.absolute_flow_kg_s;
        for (x, y) in a.iter().zip(b) {
            assert!((x.pressure_pa_abs - y.pressure_pa_abs).abs() <= pressure_tol);
            assert!((x.mass_flow_kg_s - y.mass_flow_kg_s).abs() <= flow_tol);
        }

        let regular = fresh.euler(reverse, initial, dt, model.clone()).unwrap();
        let defect = |s: &TransientState| (mean_pressure(s) - pressure_and_covariance(s).0).abs();
        assert!(defect(original) < defect(&regular.values().state));
        assert!(
            fresh
                .euler_with_parcel_volumes(reverse, &regular.values().state, dt, model.clone())
                .is_err()
        );
        let mut wall = cfg.hydraulic.thermal.unwrap().clone();
        wall.default_heat_transfer_w_m2_k = Some(2.);
        let mut warm = cfg.clone();
        warm.hydraulic.thermal = Some(&wall);
        let mut solver = TransientStepper::new(net, &warm);
        solver.set_coupling_replay(CouplingReplay::Correct);
        assert!(
            solver
                .euler_with_parcel_volumes(reverse, initial, dt, model)
                .is_err()
        );
    });
}

#[test]
fn homogeneous_volume_limit_matches_ordinary_hydraulics() {
    experiment_on_grid(0., T0, 4, |net, cfg, initial, reverse| {
        let model = stamp(
            true,
            Integrator::ImplicitEuler,
            CompositionCoupling::Predicted,
        );
        let mut solver = TransientStepper::new(net, cfg);
        solver.set_coupling_replay(CouplingReplay::Correct);
        let a = solver
            .euler(reverse, initial, DT / 16., model.clone())
            .unwrap();
        let b = solver
            .euler_with_parcel_volumes(reverse, initial, DT / 16., model)
            .unwrap();
        let mut state = serde_json::to_value(&b.values().state).unwrap();
        assert_eq!(
            state["quality"]["transport"]
                .as_object_mut()
                .unwrap()
                .remove("parcel_volume_storage"),
            Some(json!(true))
        );
        assert_eq!(serde_json::to_value(&a.values().state).unwrap(), state);
    });
}
