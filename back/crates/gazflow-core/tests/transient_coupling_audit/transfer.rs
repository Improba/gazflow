//! Independent multi-pipe geometries for the thermal-front study.
use super::*;
use std::collections::BTreeMap;

fn circuit(use_moment: bool, diamond: bool, cap: Option<f64>) {
    let (links, loads) = if diamond {
        (
            vec![
                ("a", "u", 40., 0.5),
                ("u", "b", 60., 0.5),
                ("a", "v", 80., 0.4),
                ("v", "b", 40., 0.4),
            ],
            vec![("b", 4.)],
        )
    } else {
        (
            vec![
                ("a", "u", 60., 0.6),
                ("u", "b", 80., 0.5),
                ("u", "c", 40., 0.4),
            ],
            vec![("b", 3.), ("c", 1.)],
        )
    };
    let mut nodes = BTreeMap::new();
    let mut volumes = BTreeMap::new();
    let mut edges = Vec::new();
    for (from, to, l, d) in links {
        for id in [from, to] {
            let kind = match id {
                "a" => "entry",
                "b" | "c" => "exit",
                _ => "interior",
            };
            nodes.insert(id, json!({"id":id,"kind":kind,"elevation_m":0.0}));
        }
        let name = format!("{from}{to}");
        volumes.insert(name.clone(), PI * d * d * l / 4.);
        edges.push(json!({"kind":"pipe","id":name,"from":from,"to":to,"length_m":l,"diameter_m":d,"roughness_m":0.0}));
    }
    let network: Network = serde_json::from_value(
        json!({"nodes":nodes.into_values().collect::<Vec<_>>(),"edges":edges}),
    )
    .unwrap();
    let rates = |sign: f64| {
        loads
            .iter()
            .map(|(id, q)| (*id, sign * q))
            .collect::<BTreeMap<_, _>>()
    };
    let forward = serde_json::from_value(
        json!({"pressure_pa_abs":{"a":3e6},"mass_injection_kg_s":rates(-1.)}),
    )
    .unwrap();
    let mut reverse = rates(1.);
    reverse.insert("a", 0.);
    let reverse = serde_json::from_value(json!({"mass_injection_kg_s":reverse})).unwrap();
    let volume = volumes.values().sum::<f64>();
    let pressure = |state: &TransientState| {
        volumes
            .iter()
            .map(|(id, v)| {
                let points = &state.pipes[id];
                v * points
                    .windows(2)
                    .map(|p| 0.5 * (p[0].pressure_pa_abs + p[1].pressure_pa_abs))
                    .sum::<f64>()
                    / (points.len() - 1) as f64
            })
            .sum::<f64>()
            / volume
    };
    let (x, tin) = (0.1, 285.);
    with_study(&network, &forward, x, tin, cap, |net, cfg, initial| {
        let p0 = pressure(initial);
        let mut state = initial.clone();
        let mut stepper = TransientStepper::new(net, cfg);
        stepper.set_coupling_replay(CouplingReplay::Correct);
        let model = stamp(
            true,
            Integrator::ImplicitEuler,
            CompositionCoupling::Predicted,
        );
        let mut peak = (0_f64, 0_f64);
        let cells: usize = state.pipes.values().map(|p| p.len() - 1).sum();
        assert_eq!(
            cells,
            match (diamond, cap.is_some()) {
                (true, true) => 88,
                (false, true) => 72,
                (_, false) => edges.len(),
            }
        );
        let name = if diamond { "diamond" } else { "fork" };
        for step in 1..=64 {
            let solve = if use_moment {
                TransientStepper::euler_with_parcel_volumes
            } else {
                TransientStepper::euler
            };
            let tag = if use_moment {
                "TRANSFER109"
            } else {
                "TRANSFER104"
            };
            let solved = match solve(&mut stepper, &reverse, &state, DT / 64., model.clone()) {
                Ok(s) => s,
                Err(err) => {
                    println!(
                        "{tag} {}",
                        json!({"name":name,"cells":cells,"refusal_step":step,"reason":err.to_string()})
                    );
                    return;
                }
            };
            let v = solved.values();
            check_volume_balance(&state, v, x, tin, INPUT_KG / 64., &|s| {
                inventory_in(s, volume * pressure(s))
            });
            state = v.state.clone();
            let local = stepper.ideal_cell_pressure_audit(&state).unwrap();
            let means = stepper.ideal_pressure_defects_pa(&state).unwrap();
            let mut max_local = 0_f64;
            let mut d = 0.;
            for (id, volume_i) in &volumes {
                let rows = &local[id];
                let mean = rows.iter().map(|r| r.defect_pa).sum::<f64>() / rows.len() as f64;
                assert!((mean - means[id]).abs() < 1e-5);
                d += mean * volume_i / volume;
                for r in rows {
                    max_local = max_local.max(r.defect_pa.abs());
                }
            }
            let e = pressure(&state)
                - segregated_pressure(p0, x, tin, f64::from(step) * INPUT_KG / 64., volume);
            peak = (peak.0.max(d.abs()), peak.1.max(e.abs()));
            if step == 64 {
                println!(
                    "{tag} {}",
                    json!({"name":name,"cells":cells,"d":d,"e":e,"peak_d":peak.0,"peak_e":peak.1,"max_abs_d":max_local})
                );
            }
        }
    });
}

#[test]
#[ignore = "additional spatial transfer studies for front104"]
fn thermal_front_on_two_circuits() {
    thermal_front_on_two_circuits_mode(false);
}

#[test]
#[ignore = "front109 fixed-grid storage comparison"]
fn volume109_thermal_front_on_two_circuits() {
    thermal_front_on_two_circuits_mode(true);
}

fn thermal_front_on_two_circuits_mode(use_moment: bool) {
    for diamond in [false, true] {
        for cap in [None, Some(2.5)] {
            circuit(use_moment, diamond, cap);
        }
    }
}
