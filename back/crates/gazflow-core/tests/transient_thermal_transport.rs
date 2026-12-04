use std::{collections::BTreeMap, f64::consts::PI};

use gazflow_core::{
    gas::{
        composition::{Component, Composition},
        eos::{Eos, Gerg2008, IdealGas},
    },
    network::Network,
    quality::{
        batches::{Batch, BatchColumn},
        transport::{
            FuelWithdrawal, PipeThermalCell, PipeThermalForcing, ThermalPhase,
            ThermalTransportBalance, TransportFlows, TransportState,
        },
    },
    units::{Pressure, Temperature},
};
use serde_json::{Value, json};

const CP: f64 = 1750.0;
const R: f64 = 500.0;

fn t(k: f64) -> Temperature {
    Temperature::from_kelvin(k).unwrap()
}

fn p(pa: f64) -> Pressure {
    Pressure::from_pascals(pa).unwrap()
}

fn methane() -> Composition {
    Composition::pure(Component::Methane)
}

fn network(nodes: &[&str], edges: Vec<Value>) -> Network {
    serde_json::from_value(json!({
        "nodes": nodes.iter().map(|&id| json!({"id": id, "kind": "interior", "elevation_m": 0.0})).collect::<Vec<_>>(),
        "edges": edges
    })).unwrap()
}

fn pipe() -> Network {
    network(
        &["a", "b"],
        vec![json!({
            "id": "p", "kind": "pipe", "from": "a", "to": "b",
            "diameter_m": 1.0, "length_m": 1.0, "roughness_m": 0.00015
        })],
    )
}

fn state(eos: &dyn Eos, mass: f64, pressure: Pressure, temp: Temperature) -> TransportState {
    let batch = Batch::thermal(mass, methane(), eos, pressure, temp, 0.0).unwrap();
    TransportState::new_thermal(
        &pipe(),
        [("p".into(), BatchColumn::from_batches([batch]).unwrap())].into(),
        [("a".into(), methane()), ("b".into(), methane())].into(),
        [("a".into(), temp), ("b".into(), temp)].into(),
    )
    .unwrap()
}

fn close(a: f64, b: f64, tolerance: f64) {
    assert!(
        (a - b).abs() <= tolerance * a.abs().max(b.abs()).max(1.0),
        "{a} ≠ {b}"
    );
}

fn ledger(balance: &ThermalTransportBalance, pressure_integral_change: f64) {
    let inventory = balance
        .initial_enthalpy_with_elevation_j
        .abs()
        .max(balance.final_enthalpy_with_elevation_j.abs())
        .max(balance.withdrawn_j.abs());
    assert!(balance.enthalpy_residual_j().abs() < 1e-10 * inventory);
    assert!(
        balance
            .internal_energy_residual_j(pressure_integral_change)
            .abs()
            < 1e-10 * inventory
    );
}

#[test]
fn outlet_enthalpy_follows_analytic_attenuation_after_the_flight_time() {
    let eos = IdealGas::with_specific_gas_constant(CP, R).unwrap();
    let flows = TransportFlows {
        element_ports_kg_s: [("p".into(), [1.0; 2])].into(),
        external_kg_s: [("a".into(), 1.0), ("b".into(), -1.0)].into(),
        ..Default::default()
    };
    let recipes = [("a".into(), methane())].into();
    let pressure = p(3e6);
    let transfer = 0.3 * CP / PI;
    let run = |dt: f64, variable_injection: bool| {
        let mass = 2.0;
        let mut state = state(&eos, mass, pressure, t(280.0));
        let steps = (4.0 / dt) as usize;
        let mut error = 0.0;
        let output = |elapsed: f64| {
            280.0
                + (320.0
                    + if variable_injection {
                        7.0 * elapsed
                    } else {
                        0.0
                    }
                    - 280.0)
                    * (-0.3f64).exp()
        };
        for index in 0..steps {
            let time = index as f64 * dt;
            let source = if variable_injection {
                320.0 + 7.0 * time
            } else {
                320.0
            };
            let thermal = ThermalPhase {
                eos: &eos,
                node_pressure_pa_abs: [("a".into(), pressure), ("b".into(), pressure)].into(),
                injection_temperature_k: [("a".into(), t(source))].into(),
                station_discharge_temperature_k: BTreeMap::new(),
                pipes: [(
                    "p".into(),
                    PipeThermalForcing {
                        length_m: 1.0,
                        diameter_m: 1.0,
                        transfer_w_m2_k: transfer,
                        ground: t(280.0),
                        cells: vec![PipeThermalCell {
                            mass_kg: mass,
                            pressure_pa_abs: pressure,
                            pressure_rate_pa_s: 0.0,
                        }],
                    },
                )]
                .into(),
            };
            let (material, energy) = state
                .advance_thermal(&flows, &recipes, dt, &thermal)
                .unwrap();
            close(material.withdrawn_mass_kg, dt, 1e-12);
            ledger(&energy, 0.0);
            if time >= mass {
                let delivered = energy.withdrawn_j / (CP * dt);
                if variable_injection {
                    error += dt * (delivered - output(time - mass + 0.5 * dt)).abs();
                } else {
                    close(delivered, output(0.0), 1e-6);
                    assert!(energy.ground_to_gas_j < 0.0);
                }
            }
        }
        error
    };
    run(0.25, false);
    let coarse = run(0.25, true);
    let medium = run(0.125, true);
    let fine = run(0.0625, true);
    assert!(
        coarse > 1.8 * medium && medium > 1.8 * fine && fine > 0.0,
        "successive errors should halve: {coarse}, {medium}, {fine}"
    );
}

#[test]
fn material_pressure_work_recovers_the_ideal_adiabatic_temperature_law() {
    // This is a material constitutive path with prescribed p(t) and specific
    // volume RT/p, not a closed rigid hydraulic pipe being compressed.
    let eos = IdealGas::with_specific_gas_constant(CP, R).unwrap();
    let ratio: f64 = 1.5;
    let exact = 300.0 * ratio.powf(R / CP);
    let recipes = BTreeMap::new();
    let flows = TransportFlows {
        element_ports_kg_s: [("p".into(), [0.0; 2])].into(),
        ..Default::default()
    };
    let run = |n: usize| {
        let mass = 2.0;
        let mut state = state(&eos, mass, p(2e6), t(300.0));
        let mut kelvin = 300.0;
        for i in 0..n {
            let before = 2e6 * (1.0 + (ratio - 1.0) * i as f64 / n as f64);
            let after = 2e6 * (1.0 + (ratio - 1.0) * (i + 1) as f64 / n as f64);
            let volume = mass * R * kelvin / before;
            let thermal = ThermalPhase {
                eos: &eos,
                node_pressure_pa_abs: [("a".into(), p(after)), ("b".into(), p(after))].into(),
                injection_temperature_k: BTreeMap::new(),
                station_discharge_temperature_k: BTreeMap::new(),
                pipes: [(
                    "p".into(),
                    PipeThermalForcing {
                        length_m: volume / (0.25 * PI),
                        diameter_m: 1.0,
                        transfer_w_m2_k: 0.0,
                        ground: t(280.0),
                        cells: vec![PipeThermalCell {
                            mass_kg: mass,
                            pressure_pa_abs: p(after),
                            pressure_rate_pa_s: after - before,
                        }],
                    },
                )]
                .into(),
            };
            let (_, energy) = state
                .advance_thermal(&flows, &recipes, 1.0, &thermal)
                .unwrap();
            close(energy.pressure_work_j, volume * (after - before), 1e-12);
            close(energy.ground_to_gas_j, 0.0, 1e-12);
            ledger(&energy, volume * (after - before));
            kelvin = state.columns()["p"]
                .thermal_mean_between(0.0, mass, &eos, p(after), 0.0)
                .unwrap()
                .1
                .kelvin();
        }
        (kelvin - exact).abs()
    };
    let (a, b, c) = (run(8), run(16), run(32));
    assert!(
        a > 1.8 * b && b > 1.8 * c && c < 0.4,
        "adiabatic errors {a}, {b}, {c}"
    );
}

#[test]
fn nodal_enthalpy_and_station_fuel_use_the_actual_local_mixtures() {
    let net = network(
        &["a", "b", "j", "out", "tank", "f"],
        vec![
            json!({"id":"a_j", "kind":"short_pipe", "from":"a", "to":"j"}),
            json!({"id":"b_j", "kind":"short_pipe", "from":"b", "to":"j"}),
            json!({"id":"drive", "kind":"compressor_station", "from":"j", "to":"out", "fuel_gas_node":"f"}),
            json!({"id":"throttle", "kind":"regulator", "from":"out", "to":"tank"}),
        ],
    );
    let mut transport = TransportState::new_thermal(
        &net,
        BTreeMap::new(),
        net.nodes
            .iter()
            .map(|n| (n.id.clone(), methane()))
            .collect(),
        net.nodes.iter().map(|n| (n.id.clone(), t(300.0))).collect(),
    )
    .unwrap();
    let flows = TransportFlows {
        element_ports_kg_s: [
            ("a_j".into(), [1.0; 2]),
            ("b_j".into(), [2.0; 2]),
            ("drive".into(), [3.0; 2]),
            ("throttle".into(), [3.0; 2]),
        ]
        .into(),
        external_kg_s: [
            ("a".into(), 1.0),
            ("b".into(), 2.0),
            ("tank".into(), -3.0),
            ("f".into(), 0.03),
        ]
        .into(),
        fuel_kg_s: [(
            "drive".into(),
            FuelWithdrawal {
                node_id: "f".into(),
                mass_flow_kg_s: 0.03,
            },
        )]
        .into(),
        ..Default::default()
    };
    let hydrogen = Composition::pure(Component::Hydrogen);
    let recipes = [
        ("a".into(), methane()),
        ("b".into(), hydrogen),
        ("f".into(), hydrogen),
    ]
    .into();
    let phase = ThermalPhase {
        eos: &Gerg2008,
        node_pressure_pa_abs: [
            ("a".into(), p(3e6)),
            ("b".into(), p(3e6)),
            ("j".into(), p(3e6)),
            ("out".into(), p(6e6)),
            ("tank".into(), p(4e6)),
            ("f".into(), p(3e6)),
        ]
        .into(),
        injection_temperature_k: [
            ("a".into(), t(305.0)),
            ("b".into(), t(290.0)),
            ("f".into(), t(310.0)),
        ]
        .into(),
        station_discharge_temperature_k: [("drive".into(), t(325.0))].into(),
        pipes: BTreeMap::new(),
    };
    let (_, energy) = transport
        .advance_thermal(&flows, &recipes, 1.0, &phase)
        .unwrap();
    let h = |mix: Composition, pa, k| {
        Gerg2008
            .evaluate(p(pa), t(k), &mix)
            .unwrap()
            .values
            .enthalpy_j_kg
    };
    let mixed = transport.nodes()["j"];
    let ts = transport.node_temperatures().unwrap();
    let h_join = h(mixed, 3e6, ts["j"].kelvin());
    let h_drive = h(mixed, 6e6, 325.0);
    close(
        h_join,
        (h(methane(), 3e6, 305.0) + 2.0 * h(hydrogen, 3e6, 290.0)) / 3.0,
        1e-10,
    );
    close(ts["out"].kelvin(), 325.0, 1e-10);
    close(h(mixed, 4e6, ts["tank"].kelvin()), h_drive, 1e-10);
    close(energy.fuel_j, 0.03 * h(hydrogen, 3e6, 310.0), 1e-10);
    close(energy.station_to_gas_j, 3.0 * (h_drive - h_join), 1e-10);
    ledger(&energy, 0.0);
}

#[test]
fn pressure_work_is_applied_by_cell_and_thermal_checkpoints_are_atomic() {
    let eos = IdealGas::with_specific_gas_constant(CP, R).unwrap();
    let pressure = p(3e6);
    let mixture = methane();
    let columns = [(
        "p".into(),
        BatchColumn::from_batches([
            Batch::thermal(1.0, mixture, &eos, pressure, t(300.0), 0.0).unwrap(),
            Batch::thermal(2.0, mixture, &eos, pressure, t(300.0), 0.0).unwrap(),
        ])
        .unwrap(),
    )]
    .into();
    let mut transport = TransportState::new_thermal(
        &pipe(),
        columns,
        [("a".into(), mixture), ("b".into(), mixture)].into(),
        [("a".into(), t(300.0)), ("b".into(), t(300.0))].into(),
    )
    .unwrap();
    let flows = TransportFlows {
        element_ports_kg_s: [("p".into(), [0.0; 2])].into(),
        ..Default::default()
    };
    let mut phase = ThermalPhase {
        eos: &eos,
        node_pressure_pa_abs: [("a".into(), pressure), ("b".into(), pressure)].into(),
        injection_temperature_k: BTreeMap::new(),
        station_discharge_temperature_k: BTreeMap::new(),
        pipes: [(
            "p".into(),
            PipeThermalForcing {
                length_m: 1.0,
                diameter_m: 1.0,
                transfer_w_m2_k: 0.0,
                ground: t(280.0),
                cells: vec![
                    PipeThermalCell {
                        mass_kg: 1.0,
                        pressure_pa_abs: p(3_020_000.0),
                        pressure_rate_pa_s: 20_000.0,
                    },
                    PipeThermalCell {
                        mass_kg: 2.0,
                        pressure_pa_abs: p(2_980_000.0),
                        pressure_rate_pa_s: -20_000.0,
                    },
                ],
            },
        )]
        .into(),
    };
    let (_, energy) = transport
        .advance_thermal(&flows, &BTreeMap::new(), 1.0, &phase)
        .unwrap();
    let work_per_cell = (PI / 8.0) * 20_000.0;
    let temperatures: Vec<_> = transport.columns()["p"]
        .parcels()
        .map(|batch| batch.temperature().unwrap().kelvin())
        .collect();
    close(temperatures[0], 300.0 + work_per_cell / CP, 1e-12);
    close(temperatures[1], 300.0 - work_per_cell / (2.0 * CP), 1e-12);
    close(energy.pressure_work_j, 0.0, 1e-10);
    ledger(&energy, 0.0);

    let checkpoint = serde_json::to_value(&transport).unwrap();
    let mut restart: TransportState = serde_json::from_value(checkpoint.clone()).unwrap();
    restart.validate(&pipe()).unwrap();
    assert!(restart.advance(&flows, &BTreeMap::new(), 1.0).is_err());
    phase.pipes.get_mut("p").unwrap().cells[0].mass_kg = 0.0;
    assert!(
        restart
            .advance_thermal(&flows, &BTreeMap::new(), 1.0, &phase)
            .is_err()
    );
    assert_eq!(serde_json::to_value(restart).unwrap(), checkpoint);
}
