use super::*;

fn campaign() -> Campaign {
    Campaign {
        initial_delta_pa: -1000.0,
        min_delta_pa: -1000.0,
        max_delta_pa: 0.0,
        frozen_until_s: 82800.0,
        horizon_s: 86400.0,
        max_step_s: 75.0,
        fine_step_s: 37.5,
        target_stock_kg: None,
        stock_tolerance_kg: 0.05,
        fine_tolerance_kg: 1.0,
        balance_tolerance_kg: 1e-7,
        max_iterations: 4,
        history: Vec::new(),
    }
}

// Independently prescribed response with a zero at -923.75 Pa and a
// 0.25 kg offset on the fine grid. No hydraulic solver in this witness.
fn linear(command: Command) -> Observation {
    let Command {
        stage,
        delta_pa,
        max_step_s,
    } = command;
    let offset = if stage == Stage::Fine { 0.25 } else { 0.0 };
    Observation {
        stage,
        delta_pa,
        max_step_s,
        opening_stock_kg: 30000.0,
        stock_change_kg: 2.5 * (delta_pa + 923.75) + offset,
        max_balance_error_kg: 1e-7,
        limits_ok: true,
        last_time_s: 86400.0,
        max_step_after_freeze_s: max_step_s,
        origin_sha256: Fingerprint::from_bytes(b"origin"),
        frozen_prefix_sha256: Fingerprint::from_bytes(&max_step_s.to_le_bytes()),
        trajectory_sha256: Fingerprint::from_bytes(&delta_pa.to_le_bytes()),
    }
}

#[test]
fn one_sided_probe_and_frozen_command_survive_json_restart() {
    let mut study = campaign();
    let result = study.run(|command| Ok(linear(command))).unwrap();
    assert!(result.verified);
    assert_eq!(result.iterations[0].sensitivity_kg_per_si, [Some(2.5)]);
    assert_eq!(result.candidate, Some(2));
    assert_eq!(study.history[1].delta_pa, -999.0);
    assert_eq!(study.history[2].delta_pa, -923.75);
    let stages = [
        Stage::Baseline,
        Stage::Probe,
        Stage::Proposal,
        Stage::Confirmation,
        Stage::Fine,
    ];
    assert_eq!(study.history.len(), stages.len());
    for (i, stage) in stages.into_iter().enumerate() {
        let mut copy: Campaign =
            serde_json::from_slice(&serde_json::to_vec(&study).unwrap()).unwrap();
        copy.history.truncate(i);
        let pending = copy.advance().unwrap();
        assert!(!pending.verified);
        let next = pending.next.unwrap();
        assert_eq!(next.stage, stage);
        assert_eq!(next.delta_pa, study.history[i].delta_pa);
        assert_eq!(next.max_step_s, study.history[i].max_step_s);
        let mut count = 0;
        assert!(
            copy.run(|command| {
                count += 1;
                Ok(linear(command))
            })
            .unwrap()
            .verified
        );
        assert_eq!(count, stages.len() - i);
    }
}

#[test]
fn refused_proposal_is_halved_and_sensitivity_remeasured_for_absolute_target() {
    let mut study = campaign();
    study.target_stock_kg = Some(30010.);
    let mut first = true;
    let result = study
        .run(|command| {
            let mut row = linear(command);
            if first && command.stage == Stage::Proposal {
                row.limits_ok = false;
                first = false;
            }
            Ok(row)
        })
        .unwrap();
    assert!(result.verified);
    assert_eq!(result.iterations[0].proposals, [2, 3]);
    assert_eq!(result.iterations[0].accepted, Some(3));
    assert_eq!(result.iterations[1].probes, [4, 5]);
    assert_eq!(study.history[6].delta_pa, -919.75);
}

#[test]
fn invalid_histories_cannot_select_their_own_trials_or_grids() {
    let mut study = campaign();
    study.run(|command| Ok(linear(command))).unwrap();
    let original = study.history.clone();
    let changes: [fn(&mut Vec<Observation>); 11] = [
        |rows| rows[1].stage = Stage::Proposal,
        |rows| rows[1].delta_pa += 1.0,
        |rows| rows[1].last_time_s -= 1.0,
        |rows| rows[1].max_balance_error_kg = -1.0,
        |rows| rows[2].frozen_prefix_sha256 = Fingerprint::from_bytes(b"other"),
        |rows| rows[3].opening_stock_kg += 1.0,
        |rows| rows[4].origin_sha256 = Fingerprint::from_bytes(b"other"),
        |rows| rows[4].delta_pa += 1e-8,
        |rows| rows[4].max_step_s = 75.0,
        |rows| rows[4].max_step_after_freeze_s = 75.0,
        |rows| rows.push(rows[4].clone()),
    ];
    for change in changes {
        study.history.clone_from(&original);
        change(&mut study.history);
        assert!(study.advance().is_err());
    }
}

#[test]
fn confirmation_and_fine_grid_retain_their_veto() {
    let changes: [fn(&mut Observation); 6] = [
        |row| {
            if row.stage == Stage::Confirmation {
                row.trajectory_sha256 = Fingerprint::from_bytes(b"drift");
            }
        },
        |row| {
            if row.stage == Stage::Confirmation {
                row.stock_change_kg += 1e-10;
            }
        },
        |row| {
            if row.stage == Stage::Fine {
                row.stock_change_kg = -1.0;
            }
        },
        |row| {
            if row.stage == Stage::Fine {
                row.max_balance_error_kg = 1.001e-7;
            }
        },
        |row| {
            if row.stage == Stage::Fine {
                row.limits_ok = false;
            }
        },
        |row| row.max_step_after_freeze_s = 37.5,
    ];
    for change in changes {
        let mut study = campaign();
        let decision = study
            .run(|command| {
                let mut row = linear(command);
                change(&mut row);
                Ok(row)
            })
            .unwrap();
        assert!(!decision.verified && decision.reason.is_some() && decision.next.is_none());
        assert_eq!(decision.candidate, Some(2));
    }
}

#[test]
fn flat_or_inadmissible_probe_cannot_create_a_slope() {
    for inadmissible in [false, true] {
        let mut study = campaign();
        let result = study
            .run(|command| {
                let mut row = linear(command);
                if inadmissible && command.stage == Stage::Probe {
                    row.max_balance_error_kg = 2e-7;
                } else if !inadmissible {
                    row.stock_change_kg = 0.05;
                }
                Ok(row)
            })
            .unwrap();
        assert_eq!(result.iterations[0].sensitivity_kg_per_si, [None]);
        assert_eq!(study.history.len(), 2);
        assert!(result.reason.is_some());
    }
}

#[test]
fn invalid_budget_or_grids_fail_before_simulation() {
    let changes: [fn(&mut Campaign); 7] = [
        |c| c.fine_step_s = c.max_step_s,
        |c| c.frozen_until_s = c.horizon_s,
        |c| c.min_delta_pa = c.initial_delta_pa + 1.0,
        |c| c.balance_tolerance_kg = 1.1e-7,
        |c| c.fine_tolerance_kg = 1.1,
        |c| c.stock_tolerance_kg = f64::NAN,
        |c| c.max_iterations = 0,
    ];
    for change in changes {
        let mut study = campaign();
        change(&mut study);
        assert!(study.run(|_| panic!("unexpected simulation")).is_err());
    }
}
