//! Dispersion diagnostics and registered fixed-step validation trajectories.
#[path = "support/acoustics.rs"]
mod acoustics;
use acoustics::{Case, Loads, Pipes};
use gazflow_core::transient::{
    Transition,
    dispersion::{Grid, Refusal, Screen},
    integrator::TR_BDF2_GAMMA,
};
use serde::Deserialize;
use serde_json::json;
use std::collections::BTreeMap;

fn screen() -> Screen<'static> {
    Screen {
        speed_m_s: 400.,
        lengths_m: &[625.],
        dates_s: &[0., 0.5, 1.],
        frequencies_hz: &[1.],
        min_step_s: 0.001,
        max_steps: 1280,
        max_cells: 1024,
    }
}

fn grid(step_s: f64, max_cell_length_m: f64) -> Grid {
    Grid {
        step_s,
        max_cell_length_m,
    }
}

#[test]
fn amplification_matches_two_implicit_stages() {
    // Advance a unit complex mode through TR and BDF separately.
    let dt = 0.125;
    let dx = 625. / 22.;
    let gamma = TR_BDF2_GAMMA;
    let u = gamma * dt * 400. / dx * (std::f64::consts::PI * dx / 400.).tan();
    let implicit = |re: f64, im: f64| ((re + u * im) / (1. + u * u), (im - u * re) / (1. + u * u));
    let (a, b) = implicit(1., -u);
    let initial = -(1. - gamma).powi(2) / (gamma * (2. - gamma));
    let (re, im) = implicit(initial + (1. - initial) * a, (1. - initial) * b);
    let result = screen().assess(grid(dt, 29.)).unwrap();
    assert_eq!((result.steps, result.cells), (8, 22));
    let mode = result.worst;
    assert!((mode.lag_rad_s - (std::f64::consts::TAU + im.atan2(re) / dt)).abs() < 1e-14);
    assert!((mode.attenuation_per_s + re.hypot(im).ln() / dt).abs() < 1e-14);

    // Low-frequency phase error is quadratic, attenuation cubic at fixed CFL.
    let long = Screen {
        frequencies_hz: &[1e-5],
        ..screen()
    };
    let a = long.assess(grid(dt, 25.)).unwrap().worst;
    let b = long.assess(grid(dt / 2., 12.5)).unwrap().worst;
    assert!((a.lag_rad_s / b.lag_rad_s - 4.).abs() < 1e-8);
    assert!((a.attenuation_per_s / b.attenuation_per_s - 8.).abs() < 1e-8);
}

#[test]
fn screens_realized_cells_and_refuses_unsafe_plans() {
    let mut study = screen();
    let g = grid(0.125, 25.);
    let invalid = grid(0.0625, 25.);
    let coarse = grid(0.125, 29.);
    assert!(matches!(
        study.assess(invalid),
        Err(Refusal::InverseCourant { .. })
    ));
    assert_eq!(study.choose(&[invalid]), None);
    assert_eq!(study.choose(&[g, invalid, coarse]).unwrap().grid, coarse);
    assert_eq!(study.choose(&[g, grid(0.125, 25.1)]).unwrap().grid, g);
    assert_eq!(
        study.assess(grid(0.3, 25.)),
        Err(Refusal::OffGrid { time_s: 0.5 })
    );
    assert_eq!(study.assess(grid(f64::NAN, 25.)), Err(Refusal::Invalid));
    assert_eq!(study.assess(grid(0.0001, 25.)), Err(Refusal::MinimumStep));
    study.max_steps = 7;
    assert_eq!(study.assess(g), Err(Refusal::Steps));
    study.max_steps = 8;
    study.lengths_m = &[625., 12.];
    study.max_cells = 25;
    assert_eq!(study.assess(g), Err(Refusal::Cells));
    study.max_cells = 26;
    let a = study.assess(g).unwrap();
    assert_eq!(a.cells, 26);
    assert_eq!(a.worst.pipe, 1);
    study.frequencies_hz = &[4.];
    assert!(matches!(study.assess(g), Err(Refusal::Aliasing { .. })));
    study.frequencies_hz = &[f64::NAN];
    assert_eq!(study.assess(g), Err(Refusal::Invalid));
    let equality = Screen {
        speed_m_s: 1.,
        lengths_m: &[TR_BDF2_GAMMA],
        dates_s: &[0., 1.],
        frequencies_hz: &[0.25],
        ..screen()
    };
    assert!(matches!(
        equality.assess(grid(1., 1.)),
        Err(Refusal::InverseCourant { .. })
    ));
}

fn candidates() -> Vec<Grid> {
    [0.125, 0.0625, 0.03125, 0.015625]
        .into_iter()
        .flat_map(|dt| {
            [0.99 * TR_BDF2_GAMMA, 1. / 1.75, 0.5, 0.25].map(|factor| grid(dt, 400. * dt * factor))
        })
        .collect()
}

fn run(name: &str, case: &Case) {
    let lengths: Vec<_> = case.pipes.values().map(|p| p.0).collect();
    let dates: Vec<_> = case.loads.iter().map(|row| row[0]).collect();
    let study = Screen {
        lengths_m: &lengths,
        dates_s: &dates,
        frequencies_hz: &[0.25, 0.5, 1., 2.],
        ..screen()
    };
    let trials = candidates();
    let ranking: Vec<_> = trials.iter().map(|&g| study.assess(g)).collect();
    let choice = study.choose(&trials).unwrap();
    let control = grid(choice.grid.step_s, 200. * choice.grid.step_s);
    let schedule = case.schedule(Transition::Linear);
    let network = case.network();
    let duration = *dates.last().unwrap();
    println!(
        "D82 {}",
        json!({"case":name,"grid":"plan","trials":trials,"ranking":ranking})
    );
    for (key, g) in [
        ("E", grid(0.0625, 100. / 7.)),
        ("selected", choice.grid),
        ("control", control),
    ] {
        let expected = study.assess(g).unwrap();
        let r = acoustics::replay(
            &network,
            &schedule,
            duration,
            g.max_cell_length_m,
            g.step_s,
            study.max_steps,
        )
        .unwrap();
        assert_eq!(expected.steps, r.series.accepted_steps);
        assert_eq!(expected.cells, r.cells.values().sum::<usize>());
        assert!(r.peak_floor_s < g.step_s);
        assert!((expected.floor_s - r.peak_floor_s).abs() < 1e-12);
        let rows = acoustics::checked_rows(case, &network, &r, g.max_cell_length_m, g.step_s);
        println!(
            "D82 {}",
            json!({"case":name,"grid":key,"assessment":expected,"cells":r.cells,"rows":rows})
        );
    }
}

#[test]
#[ignore = "18 trajectories, use the validation profile"]
fn registered_grids() {
    #[derive(Deserialize)]
    struct Trees {
        trees: BTreeMap<String, Pipes>,
        nominations: BTreeMap<String, Loads>,
    }
    let old: Trees = serde_json::from_str(include_str!(
        "../../../../docs/science/validation/holdout69/cases.json"
    ))
    .unwrap();
    for (tree, pipes) in old.trees {
        for (profile, loads) in &old.nominations {
            run(
                &format!("{tree}/{profile}"),
                &Case {
                    pipes: pipes.clone(),
                    loads: loads.clone(),
                },
            );
        }
    }
    run("loop", &acoustics::loop_case());
    let new: Case = serde_json::from_str(include_str!(
        "../../../../docs/science/validation/dispersion82/reserved.json"
    ))
    .unwrap();
    run("reserved", &new);
}
