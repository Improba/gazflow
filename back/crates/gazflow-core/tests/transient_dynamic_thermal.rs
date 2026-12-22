//! Independent thermal circuit and coupled, restartable hydraulic transport.
use std::{collections::BTreeMap, f64::consts::PI};

use gazflow_core::{
    gas::{
        calorific::{CombustionTemperature, MeteringTemperature},
        composition::{Component, Composition},
        eos::IdealGas,
    },
    network::{Network, SimulationConditions},
    options::{EosModel, Integrator, ModelOptions, SolverOptions, StepControl},
    quality::{
        QualityInput,
        batches::{Batch, BatchColumn},
        transport::{
            PipeThermalCell, PipeThermalForcing, ThermalPhase, TransportFlows, TransportState,
        },
    },
    result::{EosEvaluation, Fingerprint, ModelStamp},
    steady::{self, SteadyConfig},
    thermal::{
        ThermalInput,
        radial::{DynamicThermalInput, RadialTemperature},
    },
    transient::{
        BoundaryKnot, BoundarySchedule, InjectionTemperatureKnot, TransientConfig, TransientState,
        Transition, initial_state, simulate, step_euler,
    },
    units::{Pressure, Temperature},
};
use serde_json::json;

const CP: f64 = 2200.0;
const P: f64 = 3e6;

fn t(value: f64) -> Temperature {
    Temperature::from_kelvin(value).unwrap()
}
fn p(value: f64) -> Pressure {
    Pressure::from_pascals(value).unwrap()
}

fn network(length_m: f64) -> Network {
    serde_json::from_value(json!({
        "nodes":[{"id":"a","kind":"entry","elevation_m":0},
                 {"id":"b","kind":"exit","elevation_m":0}],
        "edges":[{"kind":"pipe","id":"p","from":"a","to":"b","length_m":length_m,
                  "diameter_m":0.6,"roughness_m":0.00005}]
    }))
    .unwrap()
}

fn input() -> DynamicThermalInput {
    serde_json::from_value(json!({"pipes":{"p":{
        "wall_thickness_m":0.012, "wall_conductivity_w_m_k":45.0,
        "wall_volumetric_capacity_j_m3_k":3.6e6, "soil_outer_radius_m":0.9,
        "soil_conductivity_w_m_k":1.6, "soil_volumetric_capacity_j_m3_k":2.1e6,
        "gas_film_w_m2_k":8.0, "initial_wall_temperature_k":300.0,
        "initial_soil_temperature_k":295.0
    }},"conditioners":{"a":{"target_temperature_k":310.0,"max_heating_w":2000.0,"max_cooling_w":2000.0}}})).unwrap()
}

fn transport(eos: &IdealGas, mixture: Composition) -> TransportState {
    let mut state = TransportState::new_thermal(
        &network(1.0),
        [(
            "p".into(),
            BatchColumn::from_batches([
                Batch::thermal(1.0, mixture, eos, p(P), t(310.0), 0.0).unwrap()
            ])
            .unwrap(),
        )]
        .into(),
        [("a".into(), mixture), ("b".into(), mixture)].into(),
        [("a".into(), t(310.0)), ("b".into(), t(310.0))].into(),
    )
    .unwrap();
    state
        .initialize_radial(
            &input(),
            [(
                "p".into(),
                vec![RadialTemperature {
                    wall_k: t(300.0),
                    soil_k: t(295.0),
                }],
            )]
            .into(),
        )
        .unwrap();
    state
}

// Independent fixed-step RK4 for public inputs of the three-capacity circuit.
struct ReferenceCircuit {
    capacity: [f64; 3],
    conductance: [f64; 3],
}

impl ReferenceCircuit {
    fn new(gas_capacity: f64, length: f64) -> Self {
        let ri: f64 = 0.300;
        let ro: f64 = 0.312;
        let far: f64 = 0.900;
        let rw = (ri * ro).sqrt();
        let rs = (ro * far).sqrt();
        Self {
            capacity: [
                gas_capacity,
                length * 3.6e6 * PI * (ro * ro - ri * ri),
                length * 2.1e6 * PI * (far * far - ro * ro),
            ],
            conductance: [
                length * 2.0 * PI / (1.0 / (8.0 * ri) + (rw / ri).ln() / 45.0),
                length * 2.0 * PI / ((ro / rw).ln() / 45.0 + (rs / ro).ln() / 1.6),
                length * 2.0 * PI * 1.6 / (far / rs).ln(),
            ],
        }
    }

    fn advance(&self, state: &mut [f64; 3], ambient: f64, duration: f64) {
        let rates = |[gas, wall, soil]: [f64; 3]| {
            let gw = self.conductance[0] * (gas - wall);
            let ws = self.conductance[1] * (wall - soil);
            let sf = self.conductance[2] * (soil - ambient);
            let [cg, cw, cs] = self.capacity;
            [-gw / cg, (gw - ws) / cw, (ws - sf) / cs]
        };
        let count = (duration / 2.0).ceil() as usize;
        let h = duration / count as f64;
        for _ in 0..count {
            let a = rates(*state);
            let b = rates(std::array::from_fn(|i| state[i] + h * a[i] / 2.0));
            let c = rates(std::array::from_fn(|i| state[i] + h * b[i] / 2.0));
            let d = rates(std::array::from_fn(|i| state[i] + h * c[i]));
            for i in 0..3 {
                state[i] += h * (a[i] + 2.0 * b[i] + 2.0 * c[i] + d[i]) / 6.0;
            }
        }
    }
}

#[test]
fn a_three_day_cycle_converges_to_independent_thermal_circuit() {
    let eos = IdealGas::new(CP).unwrap();
    let mixture = Composition::pure(Component::Methane);
    let settings = input();
    let flows = TransportFlows {
        element_ports_kg_s: [("p".into(), [0.0; 2])].into(),
        ..Default::default()
    };
    let reference = ReferenceCircuit::new(CP, 1.0);
    let simulate = |dt: f64| {
        let mut state = transport(&eos, mixture);
        let mut expected = [310.0, 300.0, 295.0];
        let mut reference_peak_error: f64 = 0.0;
        let mut restart_checked = false;
        let n = (259_200.0 / dt) as usize;
        for index in 0..n {
            let hour = index as f64 * dt / 3600.0 % 24.0;
            let ambient = if hour < 12.0 { 286.0 } else { 300.0 };
            let phase = ThermalPhase {
                eos: &eos,
                node_pressure_pa_abs: [("a".into(), p(P)), ("b".into(), p(P))].into(),
                injection_temperature_k: BTreeMap::new(),
                station_discharge_temperature_k: BTreeMap::new(),
                pipes: [(
                    "p".into(),
                    PipeThermalForcing {
                        length_m: 1.0,
                        diameter_m: 0.6,
                        transfer_w_m2_k: 0.0,
                        ground: t(ambient),
                        cells: vec![PipeThermalCell {
                            mass_kg: 1.0,
                            pressure_pa_abs: p(P),
                            pressure_rate_pa_s: 0.0,
                        }],
                    },
                )]
                .into(),
                merge_temperature_tolerance_k: 0.0,
            };
            let (_, energy) = state
                .advance_thermal_dynamic(&flows, &BTreeMap::new(), dt, &phase, &settings)
                .unwrap();
            assert!(energy.enthalpy_residual_j().abs() < 1e-6);
            assert!(energy.radial.as_ref().unwrap().residual_j().abs() < 1e-5);
            reference.advance(&mut expected, ambient, dt);
            let radial = &state.radial_cells()["p"][0];
            let gas = state.columns()["p"]
                .parcels()
                .next()
                .unwrap()
                .temperature()
                .unwrap();
            for (observed, reference) in [gas, radial.wall_k, radial.soil_k]
                .into_iter()
                .zip(expected)
            {
                reference_peak_error =
                    reference_peak_error.max((observed.kelvin() - reference).abs());
            }
            if index == n / 2 {
                let checkpoint = serde_json::to_string(&state).unwrap();
                let mut resumed: TransportState = serde_json::from_str(&checkpoint).unwrap();
                let mut continuous = state.clone();
                for version in [&mut resumed, &mut continuous] {
                    version
                        .advance_thermal_dynamic(&flows, &BTreeMap::new(), dt, &phase, &settings)
                        .unwrap();
                }
                assert_eq!(
                    serde_json::to_value(resumed).unwrap(),
                    serde_json::to_value(continuous).unwrap()
                );
                restart_checked = true;
            }
        }
        assert!(restart_checked);
        reference_peak_error
    };
    let coarse = simulate(600.0);
    let fine = simulate(150.0);
    eprintln!("3 days, peak thermal error: dt=600 s {coarse:.6} K, dt=150 s {fine:.6} K");
    assert!(
        fine < coarse * 0.45 && fine < 0.15,
        "coarse={coarse} K fine={fine} K"
    );
}

#[test]
fn radial_history_is_required_and_restart_preserves_inversion_and_pressure_work() {
    let network = network(100.0);
    let eos = IdealGas::with_specific_gas_constant(CP, 500.0).unwrap();
    let mixture = Composition::pure(Component::Methane);
    let mut config = TransientConfig::new(SteadyConfig::new(&eos, &mixture, t(310.0)));
    let conditions: SimulationConditions = serde_json::from_value(json!({
        "pressure_pa_abs":{"a":P},"mass_injection_kg_s":{"b":-0.1}
    }))
    .unwrap();
    let mut quality = QualityInput::new(CombustionTemperature::C25, MeteringTemperature::C15);
    quality.injection_composition.insert("a".into(), mixture);
    let hydrogen = Composition::pure(Component::Hydrogen);
    quality.injection_composition.insert("b".into(), hydrogen);
    let stamp = |c: &SimulationConditions, thermal| {
        ModelStamp::new(
            ModelOptions {
                eos: EosModel::IdealGas,
                thermal,
                quality: thermal,
                ..Default::default()
            },
            SolverOptions::default(),
            Fingerprint::from_bytes(&serde_json::to_vec(&network).unwrap()),
            Fingerprint::from_bytes(&serde_json::to_vec(c).unwrap()),
            EosEvaluation::Direct,
        )
        .unwrap()
    };
    let base = steady::solve(
        &network,
        &conditions,
        &config.hydraulic,
        None,
        stamp(&conditions, false),
    )
    .unwrap();
    let heat: ThermalInput = serde_json::from_value(json!({
        "ground_temperature_k":290.0,"injection_temperature_k":{"a":280.0,"b":310.0},
        "dynamic":input(), "max_iterations":80,"damping":0.8,
        "temperature_tolerance_k":1e-8,"pressure_tolerance_pa":1e-4
    }))
    .unwrap();
    config.hydraulic.thermal = Some(&heat);
    config.hydraulic.quality = Some(&quality);
    let initial = initial_state(&network, &config, &base).unwrap();
    let forward = step_euler(
        &network,
        &conditions,
        &config,
        &initial,
        2.0,
        stamp(&conditions, true),
    )
    .unwrap();
    let energy = &forward.values().thermal.as_ref().unwrap().balance;
    assert!((energy.conditioner_to_gas_j - 4000.0).abs() < 1e-8);
    let reverse: SimulationConditions = serde_json::from_value(json!({
        "pressure_pa_abs":{"a":P - 4000.0},"mass_injection_kg_s":{"b":0.1}
    }))
    .unwrap();
    let saved = serde_json::to_value(&forward.values().state).unwrap();
    let replay: TransientState = serde_json::from_value(saved.clone()).unwrap();
    let reversed = |state| {
        step_euler(
            &network,
            &reverse,
            &config,
            state,
            10.0,
            stamp(&reverse, true),
        )
    };
    let direct = reversed(&forward.values().state).unwrap();
    let resumed = reversed(&replay).unwrap();
    assert_eq!(
        serde_json::to_value(direct.values()).unwrap(),
        serde_json::to_value(resumed.values()).unwrap()
    );
    let result = direct.values();
    assert!(result.state.pipes["p"].last().unwrap().mass_flow_kg_s < 0.0);
    let thermal = result.thermal.as_ref().unwrap();
    assert!(thermal.balance.pressure_work_j < 0.0);
    assert!(thermal.balance.radial.as_ref().unwrap().residual_j().abs() < 1e-4);
    let quality = result.quality.as_ref().unwrap();
    let component_error = quality
        .balance
        .component_residual_moles()
        .into_iter()
        .map(f64::abs)
        .fold(0.0, f64::max);
    assert!(quality.balance.mass_residual_kg().abs() < 1e-8 && component_error < 1e-6);
    let endpoint = result.state.quality.as_ref().unwrap().transport.columns()["p"]
        .parcels()
        .last()
        .unwrap();
    assert_eq!(endpoint.composition, hydrogen);
    eprintln!(
        "inversion with H2: component residual {component_error:.3e} mol, pressure work {:.3} J",
        thermal.balance.pressure_work_j
    );
    let mut missing = saved;
    missing["quality"]["transport"]
        .as_object_mut()
        .unwrap()
        .remove("radial_cells");
    let old: TransientState = serde_json::from_value(missing).unwrap();
    assert!(reversed(&old).unwrap_err().to_string().contains("radial"));
    // Isolate stage accounting from the strongly lagged startup above. The
    // conditioning changes sign at constant delivered temperature and flow.
    let mut thermostat_heat = heat.clone();
    thermostat_heat.ground_temperature_k = Some(t(310.0));
    thermostat_heat
        .injection_temperature_k
        .insert("a".into(), t(309.99));
    let radial = thermostat_heat
        .dynamic
        .as_mut()
        .unwrap()
        .pipes
        .get_mut("p")
        .unwrap();
    radial.initial_wall_temperature_k = Some(t(310.0));
    radial.initial_soil_temperature_k = Some(t(310.0));
    config.hydraulic.thermal = Some(&thermostat_heat);
    let thermostat_initial = initial_state(&network, &config, &base).unwrap();
    let schedule = BoundarySchedule::new(vec![BoundaryKnot {
        time_s: 0.0,
        transition: Transition::Hold,
        conditions: conditions.clone(),
    }])
    .unwrap()
    .with_injection_temperature(vec![InjectionTemperatureKnot {
        time_s: 20.0,
        injection_temperature_k: [("a".into(), t(310.01))].into(),
    }])
    .unwrap();
    let thermal_stamp = stamp(&conditions, true);
    let model = ModelStamp::new(
        *thermal_stamp.model_options(),
        SolverOptions {
            integrator: Integrator::TrBdf2,
            step_control: StepControl {
                max_seconds: 2.0,
                adaptive: true,
                ..Default::default()
            },
            ..Default::default()
        },
        Fingerprint::from_bytes(&serde_json::to_vec(&network).unwrap()),
        Fingerprint::from_bytes(&serde_json::to_vec(&schedule).unwrap()),
        EosEvaluation::Direct,
    )
    .unwrap();
    let series = simulate(
        &network,
        &schedule,
        &config,
        &thermostat_initial,
        40.0,
        model,
    )
    .unwrap();
    let mut prior = 0.0;
    let mut wall_final = None;
    let mut adaptive = false;
    for sample in series.samples {
        let thermal = sample.values.thermal.as_ref().unwrap();
        let ledger = &thermal.balance;
        let radial = ledger.radial.as_ref().unwrap();
        if let Some(wall) = wall_final {
            assert_eq!(radial.initial_wall_j, wall);
        }
        wall_final = Some(radial.final_wall_j);
        assert_eq!(thermal.radial_temperature_k.len(), 1);
        let sign = if prior < 20.0 { 1.0 } else { -1.0 };
        assert!(sign * ledger.conditioner_to_gas_j > 0.0);
        adaptive |= sample.normalized_error.is_some();
        prior = sample.time_s;
    }
    assert!(adaptive && prior == 40.0);

    let mut changed_heat = heat.clone();
    changed_heat
        .dynamic
        .as_mut()
        .unwrap()
        .pipes
        .get_mut("p")
        .unwrap()
        .soil_outer_radius_m = 1.0;
    config.hydraulic.thermal = Some(&changed_heat);
    let error = step_euler(
        &network,
        &reverse,
        &config,
        &replay,
        10.0,
        stamp(&reverse, true),
    )
    .unwrap_err();
    assert!(error.to_string().contains("radial"));
}

#[test]
fn sealed_pipe_hydraulic_pressure_and_enthalpy_converge_to_cv_reference() {
    let network = network(100.0);
    let gas_constant = 500.0;
    let eos = IdealGas::with_specific_gas_constant(CP, gas_constant).unwrap();
    let mixture = Composition::pure(Component::Methane);
    let mut config = TransientConfig::new(SteadyConfig::new(&eos, &mixture, t(310.0)));
    let initial_conditions: SimulationConditions =
        serde_json::from_value(json!({"pressure_pa_abs":{"a":P}})).unwrap();
    let sealed = SimulationConditions::default();
    let stamp = |thermal| {
        ModelStamp::new(
            ModelOptions {
                eos: EosModel::IdealGas,
                thermal,
                ..Default::default()
            },
            SolverOptions::default(),
            Fingerprint::from_bytes(&serde_json::to_vec(&network).unwrap()),
            Fingerprint::from_bytes(
                &serde_json::to_vec(if thermal {
                    &sealed
                } else {
                    &initial_conditions
                })
                .unwrap(),
            ),
            EosEvaluation::Direct,
        )
        .unwrap()
    };
    let base = steady::solve(
        &network,
        &initial_conditions,
        &config.hydraulic,
        None,
        stamp(false),
    )
    .unwrap();
    let heat: ThermalInput = serde_json::from_value(json!({
        "ground_temperature_k":286.0,"dynamic":input(), "max_iterations":80,"damping":0.8,
        "temperature_tolerance_k":1e-8,"pressure_tolerance_pa":1e-4
    }))
    .unwrap();
    config.hydraulic.thermal = Some(&heat);
    let initial = initial_state(&network, &config, &base).unwrap();
    let initial_mass = P / (gas_constant * 310.0) * (PI * 0.6_f64.powi(2) / 4.0) * 100.0;
    let reference = ReferenceCircuit::new(initial_mass * (CP - gas_constant), 100.0);
    let run = |dt| {
        let mut state = initial.clone();
        let mut temps = [310.0, 300.0, 295.0];
        let n = (86400.0 / dt) as usize;
        let mut maxima = [0.0_f64; 3];
        for _ in 0..n {
            let step = step_euler(&network, &sealed, &config, &state, dt, stamp(true)).unwrap();
            let result = step.values();
            reference.advance(&mut temps, 286.0, dt);
            let thermal = result.thermal.as_ref().unwrap();
            let gas_error = (thermal.cell_temperature_k["p"][0].kelvin() - temps[0]).abs();
            let pressure_error = (result.state.pressure_pa_abs["a"] - P * temps[0] / 310.0).abs();
            let energy_defect = thermal.coupled_internal_energy_residual_j.unwrap().abs();
            maxima[0] = maxima[0].max(pressure_error);
            maxima[1] = maxima[1].max(CP * gas_error);
            maxima[2] = maxima[2].max(energy_defect);
            assert!((result.linepack_kg - initial_mass).abs() < 1e-7);
            state = result.state.clone();
        }
        maxima
    };
    let coarse = run(240.0);
    let medium = run(60.0);
    let fine = run(12.0);
    eprintln!("sealed pipe [Pa,J/kg,J] dt=240 s {coarse:?}, dt=60 s {medium:?}, dt=12 s {fine:?}");
    assert!(
        medium[0] < coarse[0] * 0.5 && fine[0] < medium[0] * 0.5 && fine[0] < 3e3,
        "{coarse:?} {medium:?} {fine:?}"
    );
    assert!(
        medium[1] < coarse[1] * 0.5 && fine[1] < medium[1] * 0.5 && fine[1] < 400.0,
        "{coarse:?} {medium:?} {fine:?}"
    );
    assert!(fine[2] < 1e-4, "{fine:?}");
}

// One metre per cell. Prescribed pressure isolates transport from hydraulic lag.
fn stationary_contacts(
    parcels: &[(f64, f64)],
    walls: &[f64],
    duration_s: f64,
) -> (Vec<f64>, Vec<f64>, f64) {
    let eos = IdealGas::new(CP).unwrap();
    let mix = Composition::pure(Component::Methane);
    let settings = input();
    let length = walls.len() as f64;
    let column = BatchColumn::from_batches(
        parcels
            .iter()
            .map(|&(mass, gas)| Batch::thermal(mass, mix, &eos, p(P), t(gas), 0.0).unwrap()),
    )
    .unwrap();
    let cell_mass = column.mass_kg() / length;
    let mut state = TransportState::new_thermal(
        &network(length),
        [("p".into(), column)].into(),
        [("a".into(), mix), ("b".into(), mix)].into(),
        [("a".into(), t(300.0)), ("b".into(), t(300.0))].into(),
    )
    .unwrap();
    let radial = walls
        .iter()
        .map(|&wall| RadialTemperature {
            wall_k: t(wall),
            soil_k: t(300.0),
        })
        .collect();
    state
        .initialize_radial(&settings, [("p".into(), radial)].into())
        .unwrap();
    let flows = TransportFlows {
        element_ports_kg_s: [("p".into(), [0.0; 2])].into(),
        ..Default::default()
    };
    let pipe = PipeThermalForcing {
        length_m: length,
        diameter_m: 0.6,
        transfer_w_m2_k: 0.0,
        ground: t(300.0),
        cells: walls
            .iter()
            .map(|_| PipeThermalCell {
                mass_kg: cell_mass,
                pressure_pa_abs: p(P),
                pressure_rate_pa_s: 0.0,
            })
            .collect(),
    };
    let phase = ThermalPhase {
        eos: &eos,
        node_pressure_pa_abs: [("a".into(), p(P)), ("b".into(), p(P))].into(),
        injection_temperature_k: BTreeMap::new(),
        station_discharge_temperature_k: BTreeMap::new(),
        pipes: [("p".into(), pipe)].into(),
        merge_temperature_tolerance_k: 0.0,
    };
    let (_, energy) = state
        .advance_thermal_dynamic(&flows, &BTreeMap::new(), duration_s, &phase, &settings)
        .unwrap();
    assert!(energy.enthalpy_residual_j().abs() < 1e-6);
    let ledger = energy.radial.unwrap();
    assert!(ledger.wall_residual_j().abs() < 1e-6);
    assert!(ledger.soil_residual_j().abs() < 1e-5);
    let gas = state.columns()["p"]
        .parcels()
        .map(|batch| batch.temperature().unwrap().kelvin())
        .collect();
    let wall = state.radial_cells()["p"]
        .iter()
        .map(|cell| cell.wall_k.kelvin())
        .collect();
    (gas, wall, ledger.wall_to_gas_j)
}

#[test]
fn shared_wall_preserves_the_antisymmetric_gas_mode() {
    let conductance = ReferenceCircuit::new(5.0 * CP, 1.0).conductance[0];
    for dt in [150.0, 600.0, 30_000.0] {
        let amplitude = 10.0 * (-conductance * dt / (5.0 * CP)).exp();
        for sign in [1.0, -1.0] {
            let parcels = [(2.5, 300.0 + sign * 10.0), (2.5, 300.0 - sign * 10.0)];
            let (gas, wall, heat) = stationary_contacts(&parcels, &[300.0], dt);
            eprintln!("shared wall dt={dt} s gas={gas:?} K wall={wall:?} K Q={heat} J");
            assert!((gas[0] - (300.0 + sign * amplitude)).abs() < 1e-10);
            assert!((gas[1] - (300.0 - sign * amplitude)).abs() < 1e-10);
            assert!((wall[0] - 300.0).abs() < 1e-10);
            assert!(heat.abs() < 1e-7);
        }
    }
}

#[test]
fn shared_parcel_has_zero_net_heat_between_opposing_walls() {
    for walls in [[310.0, 290.0], [290.0, 310.0]] {
        let (gas, wall, heat) = stationary_contacts(&[(10.0, 300.0)], &walls, 600.0);
        eprintln!("shared parcel gas={gas:?} K wall={wall:?} K Q={heat} J");
        assert!((gas[0] - 300.0).abs() < 1e-10);
        assert!((wall[0] + wall[1] - 600.0).abs() < 1e-10);
        assert!((wall[0] - 300.0).abs() < 10.0);
        assert!(heat.abs() < 1e-7);
    }
}

#[test]
fn shared_contacts_preserve_uniform_parcel_subdivision_and_mirror_symmetry() {
    let (single, wall, heat) = stationary_contacts(&[(5.0, 312.0)], &[295.0], 600.0);
    let (split, split_wall, split_heat) =
        stationary_contacts(&[(1.0, 312.0), (4.0, 312.0)], &[295.0], 600.0);
    assert!(heat < 0.0 && (split_heat - heat).abs() < 1e-7);
    assert!((wall[0] - split_wall[0]).abs() < 1e-10);
    assert!(split.iter().all(|gas| (gas - single[0]).abs() < 1e-10));

    let parcels = [(1.0, 285.0), (7.0, 316.0), (2.0, 299.0)];
    let (gas, wall, heat) = stationary_contacts(&parcels, &[310.0, 293.0], 600.0);
    let reverse = [parcels[2], parcels[1], parcels[0]];
    let (mirrored, walls, q) = stationary_contacts(&reverse, &[293.0, 310.0], 600.0);
    assert!((q - heat).abs() < 1e-7);
    for (a, b) in gas
        .iter()
        .rev()
        .zip(mirrored)
        .chain(wall.iter().rev().zip(walls))
    {
        assert!((a - b).abs() < 1e-10);
    }
}
