//! Combined C02/C03/C04 witness. The independent oracle advects CH4/H2 amounts
//! in its own mass queue using the accepted hydraulic port fluxes as inputs.
use std::{collections::VecDeque, f64::consts::PI};

use gazflow_core::{
    gas::{
        calorific::{CombustionTemperature, MeteringTemperature},
        composition::{Component, Composition},
        eos::{Eos, IdealGas},
    },
    network::{Network, SimulationConditions},
    options::{EosModel, ModelOptions, SolverOptions},
    quality::{
        QualityInput,
        delivery::{DeliveryAuditInput, DeliveryBasis},
        transport::ParcelReduction,
    },
    result::{EosEvaluation, Fingerprint, ModelStamp},
    steady::{self, SteadyConfig},
    thermal::{ThermalInput, multilayer::TimeIntegration},
    transient::{TransientConfig, TransientState, initial_state, step_euler},
    units::{Pressure, Temperature},
};
use serde_json::json;

const M_CH4: f64 = 0.016_042_46;
const M_H2: f64 = 0.002_015_88;
const DT: f64 = 2.0;
const LENGTH: f64 = 100.0;
const DIAMETER: f64 = 0.5;
const WALL_LIMIT_J: f64 = 1e-3;

fn near(actual: f64, expected: f64, tolerance: f64) {
    assert!(
        (actual - expected).abs() <= tolerance,
        "{actual} != {expected} ± {tolerance}"
    );
}

fn recipe(x_h2: f64) -> [f64; 2] {
    let mass = (1.0 - x_h2) * M_CH4 + x_h2 * M_H2;
    [(1.0 - x_h2) / mass, x_h2 / mass]
}

type Parcel = (f64, [f64; 2]);

// A deque at fixed cross-section, with weighted concentrations in mol/kg.
// This oracle has no hydraulic, EOS, solid temperature, or origin tag state.
fn independent_delivery(
    queue: &mut VecDeque<Parcel>,
    ports: [f64; 2],
    inputs_kg_s: [f64; 2],
    b_fraction: f64,
    distal_fraction: f64,
    delivery_kg_s: f64,
) -> [[f64; 2]; 2] {
    let mut time = DT;
    let mut delivered = [[0.0; 2]; 2];
    while time > 1e-12 {
        let left = *queue.front().unwrap();
        let right = *queue.back().unwrap();
        let left_out = (-ports[0]).max(0.0);
        let right_out = ports[1].max(0.0);
        let mut interval = time;
        if left_out > 0.0 {
            interval = interval.min(left.0 / left_out);
        }
        if right_out > 0.0 {
            interval = interval.min(right.0 / right_out);
        }
        let c_a = recipe(0.0);
        let c_b = recipe(b_fraction);
        let m = inputs_kg_s.into_iter().sum::<f64>() + left_out;
        let mix = std::array::from_fn(|i| {
            (inputs_kg_s[0] * c_a[i] + inputs_kg_s[1] * c_b[i] + left_out * left.1[i]) / m
        });
        for (total, concentration) in delivered[0].iter_mut().zip(mix) {
            *total += delivery_kg_s * interval * concentration;
        }
        for (total, concentration) in delivered[1].iter_mut().zip(right.1) {
            *total += right_out * interval * concentration;
        }
        for (rate, front) in [(left_out, true), (right_out, false)] {
            if rate == 0.0 {
                continue;
            }
            let end = if front {
                queue.front_mut().unwrap()
            } else {
                queue.back_mut().unwrap()
            };
            end.0 -= interval * rate;
            if end.0 <= 1e-12 {
                if front {
                    queue.pop_front();
                } else {
                    queue.pop_back();
                }
            }
        }
        if ports[0] > 0.0 {
            queue.push_front((interval * ports[0], mix));
        }
        if ports[1] < 0.0 {
            queue.push_back((-interval * ports[1], recipe(distal_fraction)));
        }
        time -= interval;
    }
    delivered
}

fn network() -> Network {
    serde_json::from_value(json!({
        "nodes":[{"id":"a","kind":"entry","elevation_m":0},
                 {"id":"b","kind":"entry","elevation_m":0},
                 {"id":"mix","kind":"interior","elevation_m":0},
                 {"id":"e","kind":"exit","elevation_m":0},
                 {"id":"d","kind":"exit","elevation_m":0}],
        "edges":[{"id":"s","kind":"compressor_station","from":"a","to":"mix",
            "limits":{"internal_bypass_required":false,"outlet_max_pressure_pa_abs":4.5e6},
            "equipment":{
               "compressors":[{"kind":"piston","id":"piston","drive_id":"motor","speed_bounds_per_s":{"min":0.5,"max":8.0},
                 "operating_volume_m3":0.5,"max_torque_nm":1e7,"max_compression_ratio":2.0,"adiabatic_efficiency":0.8}],
               "drives":[{"kind":"electric_motor","id":"motor","max_power_coefficients":[5000.0,0.0,0.0],
                 "max_power_measurements":[],"energy_consumption_measurements":[]}],
               "configurations":[{"id":"one","stages":[{"number":1,"parallel_units":[{"compressor_id":"piston","nominal_speed_per_s":4.0}]}]}]
            }},
            {"id":"add","kind":"valve","from":"b","to":"mix"},
            {"id":"relief","kind":"valve","from":"mix","to":"e"},
            {"id":"pipe","kind":"pipe","from":"mix","to":"d","length_m":LENGTH,
             "diameter_m":DIAMETER,"roughness_m":0.00005}]
    })).unwrap()
}

fn conditions(reversal: bool) -> SimulationConditions {
    let (b, d, pressure) = if reversal {
        (3.0, 1.0, 4.18e6)
    } else {
        (2.0, -5.0, 4.20e6)
    };
    serde_json::from_value(json!({
        "pressure_pa_abs":{"a":3e6}, "mass_injection_kg_s":{"b":b,"d":d,"e":-22.0},
        "stations":{"s":{"command":"in_service","configuration_id":"one",
            "setpoint":{"quantity":"outlet_pressure_pa_abs","value":pressure},
            "electric_efficiency":{"motor":1.0}}}
    }))
    .unwrap()
}

#[test]
fn compressed_mixing_during_inversion_expansion_and_restart_closes_at_every_step() {
    run_coupled(false, None);
}

#[test]
fn multilayer_compressed_mixing_during_inversion_and_restart_closes_at_every_step() {
    run_coupled(true, None);
}

#[test]
fn subcycled_sdirk2_compression_inversion_and_restart_close_at_every_step() {
    run_coupled(true, Some(TimeIntegration::Sdirk2 { max_step_s: 0.25 }));
}

fn run_coupled(multilayer: bool, time: Option<TimeIntegration>) {
    let network = network();
    let eos = IdealGas::new(2200.0).unwrap();
    let methane = Composition::pure(Component::Methane);
    let mut quality = QualityInput::new(CombustionTemperature::C25, MeteringTemperature::C15);
    quality.injection_composition = [
        ("a".into(), methane),
        ("b".into(), Composition::methane_hydrogen(0.20).unwrap()),
        ("d".into(), Composition::methane_hydrogen(0.50).unwrap()),
    ]
    .into();
    let mut reverse_quality = quality.clone();
    reverse_quality
        .injection_composition
        .insert("b".into(), Composition::methane_hydrogen(0.40).unwrap());
    let mut thermal: ThermalInput = serde_json::from_value(json!({
        "ground_temperature_k":290.0,"injection_temperature_k":{"a":297.0,"b":310.0,"d":300.0},
        "max_iterations":100,"damping":0.8,"temperature_tolerance_k":1e-6,"pressure_tolerance_pa":0.01,
        "dynamic":{"pipes":{"pipe":{"wall_thickness_m":0.012,"wall_conductivity_w_m_k":45.0,
            "wall_volumetric_capacity_j_m3_k":3.6e6,"soil_outer_radius_m":0.9,"soil_conductivity_w_m_k":1.6,
            "soil_volumetric_capacity_j_m3_k":2.1e6,"gas_film_w_m2_k":8.0}}}
    })).unwrap();
    if multilayer {
        use gazflow_core::thermal::multilayer::{Annulus, Input};
        let dynamic = thermal.dynamic.as_mut().unwrap();
        dynamic.multilayer_time = time;
        let original = dynamic.pipes.remove("pipe").unwrap();
        let wall_radius = DIAMETER / 2.0 + original.wall_thickness_m;
        dynamic.multilayer.insert("pipe".into(), Input {
            inner_radius_m: DIAMETER / 2.0,
            gas_film_w_m2_k: original.gas_film_w_m2_k,
            wall: Annulus {
                outer_radius_m: wall_radius,
                conductivity_w_m_k: original.wall_conductivity_w_m_k,
                volumetric_capacity_j_m3_k: original.wall_volumetric_capacity_j_m3_k,
                cells: 2,
            },
            wall_coating_contact_m2_k_w: 0.001,
            coating: Annulus {
                outer_radius_m: wall_radius + 0.004,
                conductivity_w_m_k: 0.4,
                volumetric_capacity_j_m3_k: 1.5e6,
                cells: 2,
            },
            coating_soil_contact_m2_k_w: 0.003,
            soil: Annulus {
                outer_radius_m: original.soil_outer_radius_m,
                conductivity_w_m_k: original.soil_conductivity_w_m_k,
                volumetric_capacity_j_m3_k: original.soil_volumetric_capacity_j_m3_k,
                cells: 16,
            },
        });
    }
    let config = |quality| {
        let mut hydraulic =
            SteadyConfig::new(&eos, &methane, Temperature::from_kelvin(297.0).unwrap());
        hydraulic.quality = Some(quality);
        hydraulic.thermal = Some(&thermal);
        hydraulic.max_cell_length_m = Some(50.0);
        TransientConfig::new(hydraulic)
    };
    let stamp = |c: &SimulationConditions, quality: &QualityInput| {
        ModelStamp::new(
            ModelOptions {
                eos: EosModel::IdealGas,
                quality: true,
                thermal: true,
                ..Default::default()
            },
            SolverOptions::default(),
            Fingerprint::from_bytes(&serde_json::to_vec(&network).unwrap()),
            Fingerprint::from_bytes(&serde_json::to_vec(&(c, &thermal, quality)).unwrap()),
            EosEvaluation::Direct,
        )
        .unwrap()
    };
    let forward = conditions(false);
    let reverse = conditions(true);
    let initial = steady::solve(
        &network,
        &forward,
        &config(&quality).hydraulic,
        None,
        stamp(&forward, &quality),
    )
    .unwrap();
    let mut state = initial_state(&network, &config(&quality), &initial).unwrap();
    let transport = &mut state.quality.as_mut().unwrap().transport;
    let mut oracle: VecDeque<_> = transport.columns()["pipe"]
        .parcels()
        .map(|parcel| {
            (
                parcel.mass_kg,
                recipe(parcel.composition.fraction(Component::Hydrogen)),
            )
        })
        .collect();
    let reduction: ParcelReduction = serde_json::from_value(
        json!({"max_parcels_per_pipe":512,"mole_fraction_bin_width":0.0001}),
    )
    .unwrap();
    transport.enable_parcel_reduction(reduction).unwrap();
    let input: DeliveryAuditInput = serde_json::from_value(json!({"injection_nodes":["a","b","d"],
        "mixing_nodes":{"mix":{"maximum_hydrogen_mole_fraction":0.20}}, "delivery_nodes":{"d":{},"e":{}}
    })).unwrap();
    transport
        .enable_delivery_audit(
            &network,
            input,
            DeliveryBasis::new(CombustionTemperature::C25, MeteringTemperature::C15),
        )
        .unwrap();
    let mut resumed = None::<TransientState>;
    let mut max_mol: f64 = 0.0;
    let mut max_thermal: f64 = 0.0;
    let mut max_parcels = 0;
    let mut pressure_work_at_reversal = 0.0;
    let mut port_after_reversal = 0.0;
    for i in 0..24 {
        let reverse_step = i >= 12;
        let controls = if reverse_step { &reverse } else { &forward };
        let input = if reverse_step {
            &reverse_quality
        } else {
            &quality
        };
        if i == 12 {
            resumed = Some(serde_json::from_slice(&serde_json::to_vec(&state).unwrap()).unwrap());
        }
        let solve = |state| {
            step_euler(
                &network,
                controls,
                &config(input),
                state,
                DT,
                stamp(controls, input),
            )
        };
        let step = solve(&state).unwrap_or_else(|error| panic!("step {i}: {error}"));
        let result = step.values();
        if let Some(checkpoint) = resumed.as_mut() {
            let replay = solve(checkpoint).unwrap();
            assert_eq!(
                serde_json::to_value(result).unwrap(),
                serde_json::to_value(replay.values()).unwrap()
            );
            *checkpoint = replay.values().state.clone();
        }
        let ports = &result.state.pipes["pipe"];
        let q = [
            ports[0].mass_flow_kg_s,
            ports.last().unwrap().mass_flow_kg_s,
        ];
        let station = &result.hydraulics.compressor_stations["s"];
        assert!(station.m_out_kg_s > 0.0 && station.fuel_kg_s == 0.0);
        let expected_pressure = if reverse_step { 4.18e6 } else { 4.20e6 };
        near(result.state.pressure_pa_abs["mix"], expected_pressure, 0.1);
        let external = &result.hydraulics.net_injection_kg_s;
        let expected = independent_delivery(
            &mut oracle,
            q,
            [station.m_out_kg_s, external["b"]],
            if reverse_step { 0.4 } else { 0.2 },
            0.5,
            -external["e"],
        );
        let material = &result.quality.as_ref().unwrap().balance;
        let audit = material.delivery_audit.as_ref().unwrap();
        for (id, moles) in ["e", "d"].into_iter().zip(expected) {
            if let Some(delivered) = audit.deliveries.get(id) {
                let c = delivered.component_moles;
                max_mol = max_mol
                    .max((c[Component::Methane as usize] - moles[0]).abs())
                    .max((c[Component::Hydrogen as usize] - moles[1]).abs());
                near(
                    delivered.gross_energy_j,
                    moles[0] * 890_580.0 + moles[1] * 285_830.0,
                    0.02,
                );
            } else {
                assert_eq!(moles, [0.0; 2]);
            }
        }
        assert!(
            material
                .component_residual_moles()
                .iter()
                .all(|residue| residue.abs() < 1e-7)
        );
        near(audit.gross_energy_balance.residual_j(), 0.0, 0.02);
        assert!(audit.source_mass_balance.max_absolute_residual_kg < 1e-8);
        let thermal = result.thermal.as_ref().unwrap();
        if multilayer {
            let layers = thermal.balance.multilayer.as_ref().unwrap();
            if let Some(TimeIntegration::Sdirk2 { max_step_s }) = time {
                assert!(layers.substeps >= (DT / max_step_s).ceil() as u64);
                assert_eq!(layers.limited_substeps, 0);
            } else {
                assert_eq!(layers.substeps, 0);
            }
            assert_eq!(thermal.multilayer_cells["pipe"].len(), ports.len() - 1);
            assert!(layers.layer_residuals_j().iter().all(|err| err.abs() < WALL_LIMIT_J));
            assert_eq!(thermal.balance.ground_to_gas_j, 0.0);
            assert!(thermal.balance.radial.is_none());
        }
        let old = &state.pipes["pipe"];
        let volume_per_cell = LENGTH * PI * DIAMETER.powi(2) / 4.0 / (ports.len() - 1) as f64;
        let integral_delta = ports
            .windows(2)
            .zip(old.windows(2))
            .map(|(new, old)| {
                volume_per_cell
                    * (new[0].pressure_pa_abs - old[0].pressure_pa_abs + new[1].pressure_pa_abs
                        - old[1].pressure_pa_abs)
                    / 2.0
            })
            .sum::<f64>();
        near(thermal.balance.pressure_work_j, integral_delta, 1e-6);
        let h = |temperature| {
            eos.evaluate(
                Pressure::from_pascals(3e6).unwrap(),
                Temperature::from_kelvin(temperature).unwrap(),
                &methane,
            )
            .unwrap()
            .values
            .enthalpy_j_kg
        };
        let expected_input = DT
            * (external["a"] * h(297.0)
                + external["b"] * h(310.0)
                + external["d"].max(0.0) * h(300.0));
        near(thermal.balance.injected_j, expected_input, 0.01);
        let station_temperature = station.discharge_temperature_k.unwrap();
        let expected_compression_j = DT * station.m_out_kg_s * (h(station_temperature) - h(297.0));
        assert!(expected_compression_j > 0.0);
        near(
            thermal.balance.station_to_gas_j,
            expected_compression_j,
            0.01,
        );
        max_thermal = max_thermal.max(thermal.coupled_internal_energy_residual_j.unwrap().abs());
        if i == 12 {
            pressure_work_at_reversal = integral_delta;
            port_after_reversal = q[0];
        }
        max_parcels = max_parcels.max(
            result.state.quality.as_ref().unwrap().transport.columns()["pipe"]
                .parcels()
                .count(),
        );
        state = result.state.clone();
    }
    assert!(pressure_work_at_reversal < 0.0 && port_after_reversal < 0.0);
    assert!(
        max_mol < 1e-7 && max_thermal < WALL_LIMIT_J,
        "mol {max_mol} thermal {max_thermal}"
    );
    let audit = state
        .quality
        .as_ref()
        .unwrap()
        .transport
        .delivery_audit()
        .unwrap();
    near(audit.duration_s, 48.0, 1e-12);
    eprintln!(
        "coupled 48 s, multilayer={multilayer}, time={time:?}: max delivered constituent error {max_mol:.3e} mol, max combined gas/solids defect {max_thermal:.3e} J, reversal p-work {pressure_work_at_reversal:.2} J, inlet q {port_after_reversal:.3} kg/s, max {max_parcels} parcels"
    );
}
