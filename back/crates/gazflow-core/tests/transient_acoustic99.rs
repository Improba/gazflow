//! Independent states and travel times fixed in validation/acoustic99.
use gazflow_core::{
    network::Network,
    transient::{BoundaryKnot, BoundarySchedule, Transition, characteristic_network::Grid},
};
use serde::Deserialize;
use serde_json::json;
use std::{collections::BTreeMap, f64::consts::FRAC_PI_4};

const GRID: Grid = Grid {
    rest_pa: 4e6,
    speed_m_s: 400.,
    tick_s: 1. / 32.,
    max_cells: 512,
    max_steps: 256,
};

fn network(pipes: &[(&str, f64, f64)]) -> Network {
    let mut nodes = BTreeMap::new();
    let mut edges = Vec::new();
    for &(id, l, d) in pipes {
        let (a, b) = id.split_at(1);
        for n in [a, b] {
            nodes.insert(n, json!({"id":n,"kind":"interior","elevation_m":0.}));
        }
        edges.push(
            json!({"kind":"pipe","id":format!("edge{}",edges.len()),"from":a,"to":b,
        "length_m":l,"diameter_m":d,"roughness_m":0.}),
        );
    }
    serde_json::from_value(json!({"nodes":nodes.values().collect::<Vec<_>>(),"edges":edges}))
        .unwrap()
}

fn drive(t: f64, pressures: serde_json::Value, transition: Transition) -> BoundaryKnot {
    BoundaryKnot {
        time_s: t,
        transition,
        conditions: serde_json::from_value(json!({"pressure_pa_abs":pressures})).unwrap(),
    }
}

fn close(got: f64, want: f64, tol: f64) {
    assert!(
        (got - want).abs() <= tol,
        "{got:e} != {want:e} within {tol:e}"
    );
}

#[test]
fn unmatched_tee() {
    let pipes = network(&[("sj", 200., 0.6), ("ja", 300., 0.4), ("jb", 400., 0.8)]);
    let p = GRID.rest_pa;
    for jump in [-800., 800.] {
        let knot = |t, h| drive(t, json!({"s":p+h,"a":p,"b":p}), Transition::Hold);
        let plan = BoundarySchedule::new(vec![knot(0., 0.), knot(0.125, jump), knot(1.125, jump)])
            .unwrap();
        let transmitted = 2. * 0.36 / (0.36 + 0.16 + 0.64) * jump;
        let y = FRAC_PI_4 * 0.36 / 400.;
        let mass = p * FRAC_PI_4 * (0.36 * 200. + 0.16 * 300. + 0.64 * 400.) / 400f64.powi(2);
        let mut count = 0;
        GRID.solve(&pipes, &plan, |s| {
            count += 1;
            close(s.balance_error_kg, 0., 1e-7);
            close(
                s.linepack_kg,
                mass + y * jump * (s.time_s - 0.125).max(0.),
                1e-7,
            );
            for k in 0..2 {
                let arrived = |t| s.time_s > t || (s.time_s == t && k == 1);
                let delta = if arrived(0.625) { transmitted } else { 0. };
                let reflected = if arrived(1.125) {
                    transmitted - jump
                } else {
                    0.
                };
                let supply = if arrived(0.125) { jump } else { 0. };
                let inlet = s.point(0, 0).unwrap()[k];
                close(inlet.pressure_pa, p + supply, 1e-6);
                close(inlet.flow_kg_s, y * (supply - 2. * reflected), 1e-9);
                close(s.point(0, 16).unwrap()[k].pressure_pa, p + delta, 1e-6);
                for (i, d) in [(1, 0.4), (2, 0.8)] {
                    let v = s.point(i, 0).unwrap()[k];
                    close(v.pressure_pa, p + delta, 1e-6);
                    close(v.flow_kg_s, FRAC_PI_4 * d * d * delta / 400., 1e-9);
                }
            }
        })
        .unwrap();
        assert_eq!(count, 37);
    }
}

#[test]
fn antisymmetric_pressure_drives_on_a_loop() {
    let net = network(&[
        ("sa", 125., 0.5),
        ("ab", 250., 0.3),
        ("ab", 250., 0.4),
        ("bt", 125., 0.5),
    ]);
    let p = GRID.rest_pa;
    for peak in [-500., 500.] {
        let knot = |t, h| drive(t, json!({"s":p+h,"t":p-h}), Transition::Linear);
        let schedule =
            BoundarySchedule::new(vec![knot(0., 0.), knot(0.25, peak), knot(5., peak)]).unwrap();
        // Sum the delayed copies from the two fixed-pressure ends.
        // Antisymmetry cancels the reflection sign on each transit.
        let launch = |t: f64| -> f64 {
            (0..=4)
                .map(|k| peak * ((t - 1.25 * k as f64) / 0.25).clamp(0., 1.))
                .sum()
        };
        let mut count = 0;
        GRID.solve(&net, &schedule, |s| {
            count += 1;
            close(s.balance_error_kg, 0., 1e-7);
            close(
                s.linepack_kg,
                p * FRAC_PI_4 * 0.25 * 500. / 400f64.powi(2),
                1e-7,
            );
            for (i, d) in [(1, 0.3), (2, 0.4)] {
                for (cell, x) in [(0, 125.), (20, 375.)] {
                    let u = launch(s.time_s - x / 400.);
                    let v = -launch(s.time_s - (500. - x) / 400.);
                    for q in s.point(i, cell).unwrap() {
                        close(q.pressure_pa, p + u + v, 1e-6);
                        close(q.flow_kg_s, FRAC_PI_4 * d * d * (u - v) / 400., 1e-9);
                    }
                }
            }
        })
        .unwrap();
        assert_eq!(count, 161);
    }
}

#[test]
fn no_silent_projection() {
    let pipe = |l| network(&[("st", l, 0.5)]);
    let plan = |t| {
        BoundarySchedule::new(vec![
            drive(0., json!({"s":4e6}), Transition::Hold),
            drive(t, json!({"s":4e6}), Transition::Hold),
        ])
        .unwrap()
    };
    let rejected = |grid: Grid, net: Network, t| {
        assert!(
            grid.solve(&net, &plan(t), |_| panic!("observed invalid input"))
                .is_err()
        )
    };
    rejected(GRID, pipe(126.), 1.);
    rejected(GRID, pipe(125.), 1.001);
    rejected(
        Grid {
            max_cells: 0,
            ..GRID
        },
        pipe(125.),
        1.,
    );
    rejected(
        Grid {
            max_steps: 0,
            ..GRID
        },
        pipe(125.),
        1.,
    );
    let mut hill = pipe(125.);
    hill.nodes[1].elevation_m = 1.;
    rejected(GRID, hill, 1.);
    let mut short = pipe(125.);
    short.elements[0] = gazflow_core::network::Element::ShortPipe {
        link: short.elements[0].link().clone(),
    };
    rejected(GRID, short, 1.);
}

#[derive(Deserialize)]
struct Trial {
    id: String,
    network: Network,
    cuts: Vec<usize>,
    knots: Vec<[f64; 2]>,
}

#[test]
#[ignore = "export to validation/acoustic99/check.py"]
fn emit_known_graphs() {
    for line in include_str!("../../../../docs/science/validation/holdout97/inputs.jsonl").lines() {
        let t: Trial = serde_json::from_str(line).unwrap();
        let plan = BoundarySchedule::new(
            t.knots
                .iter()
                .map(|&[time_s, q]| BoundaryKnot {
                    time_s,
                    transition: Transition::Linear,
                    conditions: serde_json::from_value(json!({
                        "pressure_pa_abs":{"s":3e6},"mass_injection_kg_s":{"t":-q}
                    }))
                    .unwrap(),
                })
                .collect(),
        )
        .unwrap();
        let grid = Grid {
            rest_pa: 3e6,
            ..GRID
        };
        grid.solve(&t.network, &plan, |s| {
            let mut row = BTreeMap::new();
            for (i, edge) in t.network.elements.iter().enumerate() {
                let e = edge.link();
                for (n, j) in [(&e.from, 0), (&e.to, s.cells(i).unwrap())] {
                    let [left, v] = s.point(i, j).unwrap();
                    close(left.pressure_pa, v.pressure_pa, 1e-6);
                    close(left.flow_kg_s, v.flow_kg_s, 1e-9);
                    let key = format!("p.{n}");
                    if let Some(old) = row.insert(key, v.pressure_pa) {
                        close(old, v.pressure_pa, 1e-6);
                    }
                    row.insert(format!("q.{}.{n}", e.id), v.flow_kg_s);
                }
            }
            if t.network.elements.len() == 1 {
                for (j, &cell) in t.cuts.iter().enumerate().skip(1).take(4) {
                    let v = s.point(0, cell).unwrap()[1];
                    row.insert(format!("p.x{j}"), v.pressure_pa);
                    row.insert(format!("q.x{j}"), v.flow_kg_s);
                }
            }
            row.insert("kg".to_owned(), s.linepack_kg);
            println!("\nA99 {}", json!([t.id, s.time_s, row, s.balance_error_kg]));
        })
        .unwrap();
    }
}

#[test]
fn coincident_pressure_drops_are_checked_at_the_crossing() {
    // When the two fronts meet at the midpoint, either outgoing side
    // separately is positive but their sum at the new time is not.
    let pipe = network(&[("st", 25., 0.5)]);
    let knot = |t, p| drive(t, json!({"s":p,"t":p}), Transition::Hold);
    let plan = BoundarySchedule::new(vec![
        knot(0., 4e6),
        knot(GRID.tick_s, 1.5e6),
        knot(2. * GRID.tick_s, 1.5e6),
    ])
    .unwrap();
    let mut valid = 0;
    let err = GRID.solve(&pipe, &plan, |_| valid += 1).unwrap_err();
    assert_eq!(valid, 2);
    assert!(err.contains("wave intersection"), "{err}");
}
