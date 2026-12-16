use gazflow_core::{
    elements::pipe::PipeFriction,
    gas::{
        calorific::{CombustionTemperature, MeteringTemperature},
        composition::{Component, Composition},
        eos::{Eos, Gerg2008, IdealGas},
        table::{GasTable, GasTableCache},
    },
    network::{Network, SimulationConditions},
    options::{EosModel, ModelOptions, SolverOptions},
    quality::QualityInput,
    result::{EosEvaluation, Fingerprint, ModelStamp, Solution, SolveError},
    steady::{self, SteadyConfig, SteadyResult},
    thermal::ThermalInput,
    units::{Pressure, ReferenceConditions, Temperature},
};
use serde_json::{Value, json};

const M_METHANE: f64 = 0.016_042_46;
const M_HYDROGEN: f64 = 0.002_015_88;
const H_METHANE: f64 = 890_580.0;
const H_HYDROGEN: f64 = 285_830.0;

fn t(k: f64) -> Temperature {
    Temperature::from_kelvin(k).unwrap()
}

fn pipe(id: &str, from: &str, to: &str) -> Value {
    json!({"id":id,"kind":"pipe","from":from,"to":to,"length_m":20000.0,
        "diameter_m":0.5,"roughness_m":0.00015,"heat_transfer_w_m2_k":0.0})
}

fn setup(mesh: bool) -> (Value, Value) {
    let mut nodes = vec![
        json!({"id":"methane","kind":"entry","elevation_m":0.0}),
        json!({"id":"hydrogen","kind":"entry","elevation_m":0.0}),
        json!({"id":"join","kind":"interior","elevation_m":0.0}),
        json!({"id":"exit","kind":"exit","elevation_m":0.0}),
    ];
    let mut edges = vec![
        pipe("left", "methane", "join"),
        pipe("right", "join", "hydrogen"),
        pipe("stem", "join", "exit"),
    ];
    if mesh {
        nodes.push(json!({"id":"aux","kind":"interior","elevation_m":0.0}));
        edges.push(pipe("arc_up", "join", "aux"));
        edges.push(pipe("arc_down", "aux", "exit"));
    }
    (
        json!({"nodes":nodes,"edges":edges}),
        json!({"pressure_pa_abs":{"exit":3e6},
               "mass_injection_kg_s":{"methane":500.0*M_METHANE,"hydrogen":500.0*M_HYDROGEN}}),
    )
}

fn quality() -> QualityInput {
    let mut input = QualityInput::new(CombustionTemperature::C25, MeteringTemperature::C0);
    input
        .injection_composition
        .insert("methane".into(), Composition::pure(Component::Methane));
    input
        .injection_composition
        .insert("hydrogen".into(), Composition::pure(Component::Hydrogen));
    input
}

fn run(
    net: Value,
    conditions: Value,
    quality: Option<&QualityInput>,
    thermal: Option<&ThermalInput>,
) -> Result<Solution<SteadyResult>, SolveError> {
    run_with_base(net, conditions, quality, thermal, Component::Methane, 1e-12)
}

fn run_with_base(
    net: Value,
    conditions: Value,
    quality: Option<&QualityInput>,
    thermal: Option<&ThermalInput>,
    baseline: Component,
    continuity_tolerance: f64,
) -> Result<Solution<SteadyResult>, SolveError> {
    let network: Network = serde_json::from_value(net.clone()).unwrap();
    let boundary: SimulationConditions = serde_json::from_value(conditions.clone()).unwrap();
    let eos = IdealGas::new(6000.0).unwrap();
    let composition = Composition::pure(baseline);
    let mut gas = SteadyConfig::new(&eos, &composition, t(295.0));
    gas.friction = Some(PipeFriction::Constant(0.012));
    gas.thermal = thermal;
    gas.quality = quality;
    let stamp = ModelStamp::new(
        ModelOptions {
            quality: quality.is_some(),
            thermal: thermal.is_some(),
            eos: EosModel::IdealGas,
            ..Default::default()
        },
        SolverOptions {
            relative_tolerance: 1e-11,
            continuity_tolerance,
            ..Default::default()
        },
        Fingerprint::from_bytes(&serde_json::to_vec(&net).unwrap()),
        Fingerprint::from_bytes(&serde_json::to_vec(&(conditions, quality, thermal)).unwrap()),
        EosEvaluation::Direct,
    )
    .unwrap();
    steady::solve(&network, &boundary, &gas, None, stamp)
}

#[test]
fn normal_volume_nomination_converges_with_the_local_mixture_and_mass_balance() {
    let (network, _) = setup(false);
    let normal = ReferenceConditions::default();
    let mixture = Composition::from_components([
        (Component::Methane, 0.5),
        (Component::Hydrogen, 0.5),
    ])
    .unwrap();
    let rho = IdealGas::new(6000.0)
        .unwrap()
        .evaluate(normal.pressure_pa, normal.temperature_k, &mixture)
        .unwrap()
        .values
        .density_kg_m3;
    let expected_mass = 500.0 * (M_METHANE + M_HYDROGEN);
    let volume = expected_mass / rho;
    let boundary = json!({
        "pressure_pa_abs": {"methane": 3e6},
        "mass_injection_kg_s": {"hydrogen": 500.0 * M_HYDROGEN},
        "normal_volume_flow": {"exit": {"value": -volume, "reference": normal}}
    });
    let input = quality();
    let result =
        run_with_base(network, boundary, Some(&input), None, Component::Methane, 1e-14).unwrap();
    let state = result.values();
    let exit = &state.quality.as_ref().unwrap().node_properties["exit"];
    assert!((exit.composition.fraction(Component::Hydrogen) - 0.5).abs() < 1e-10);
    assert!((state.normal_density_kg_m3["exit"] - rho).abs() < 1e-10);
    assert!((state.net_injection_kg_s["exit"] + expected_mass).abs() < 1e-10);
    assert!((state.net_injection_kg_s["exit"] + volume * state.normal_density_kg_m3["exit"]).abs() < 1e-12);
    let mass_balance = state.net_injection_kg_s.values().sum::<f64>();
    assert!(mass_balance.abs() < 1e-12, "{mass_balance} kg/s");
    assert!(result.report().relative_mass_imbalance <= 1e-14);
}

/// The mass update of the volume/mass fixed point is judged relative to the flow itself or to
/// the largest injection of the study, never to a fixed 1 kg/s: a study carrying 10⁻⁴ kg/s must
/// close the loop to the same relative tolerance as one carrying 10 kg/s.
#[test]
fn small_flow_normal_volume_fixed_point_is_relative() {
    let (network, _) = setup(false);
    let normal = ReferenceConditions::default();
    let mixture = Composition::from_components([
        (Component::Methane, 0.5),
        (Component::Hydrogen, 0.5),
    ])
    .unwrap();
    let rho = IdealGas::new(6000.0)
        .unwrap()
        .evaluate(normal.pressure_pa, normal.temperature_k, &mixture)
        .unwrap()
        .values
        .density_kg_m3;
    let moles = 5e-3;
    let expected_mass = moles * (M_METHANE + M_HYDROGEN);
    let volume = expected_mass / rho;
    let boundary = json!({
        "pressure_pa_abs": {"methane": 3e6},
        "mass_injection_kg_s": {"hydrogen": moles * M_HYDROGEN},
        "normal_volume_flow": {"exit": {"value": -volume, "reference": normal}}
    });
    let input = quality();
    let result =
        run_with_base(network, boundary, Some(&input), None, Component::Methane, 1e-12).unwrap();
    let state = result.values();
    assert!(expected_mass < 1e-3);
    let converted = volume * state.normal_density_kg_m3["exit"];
    let relative = (state.net_injection_kg_s["exit"] + converted).abs() / converted;
    assert!(relative <= 1e-12, "relative gap {relative:e}");
    // Bounded by the hydraulic tolerance, not by the fixed-point criterion tested above.
    let gap = (state.net_injection_kg_s["exit"] + expected_mass).abs() / expected_mass;
    assert!(gap <= 1e-10, "gap to the expected mass {gap:e}");
}

#[test]
fn single_source_normal_volume_matches_the_same_mass_boundary_at_its_reference() {
    let network = json!({
        "nodes": [
            {"id":"methane","kind":"entry","elevation_m":0.0},
            {"id":"exit","kind":"exit","elevation_m":0.0}
        ],
        "edges":[pipe("line","methane","exit")]
    });
    let reference = ReferenceConditions {
        pressure_pa: Pressure::from_pascals(103_000.0).unwrap(),
        temperature_k: t(288.15),
    };
    let mut input = quality();
    input.injection_composition.remove("hydrogen");
    let rho = IdealGas::new(6000.0)
        .unwrap()
        .evaluate(
            reference.pressure_pa,
            reference.temperature_k,
            &input.injection_composition["methane"],
        )
        .unwrap()
        .values
        .density_kg_m3;
    let boundary = json!({
        "pressure_pa_abs": {"methane": 3e6},
        "normal_volume_flow": {"exit": {"value": -3.0, "reference": reference}}
    });
    let volume = run(network.clone(), boundary, Some(&input), None).unwrap();
    let mass = run(
        network,
        json!({"pressure_pa_abs":{"methane":3e6},"mass_injection_kg_s":{"exit": -3.0*rho}}),
        Some(&input),
        None,
    )
    .unwrap();
    assert_eq!(volume.values().normal_density_kg_m3["exit"], rho);
    assert_eq!(volume.values().pressure_pa_abs, mass.values().pressure_pa_abs);
    assert_eq!(volume.values().mass_flow_kg_s, mass.values().mass_flow_kg_s);
}

#[test]
fn reverse_normal_volume_at_an_exit_uses_the_injected_recipe() {
    let network = json!({
        "nodes": [
            {"id":"methane","kind":"entry","elevation_m":0.0},
            {"id":"hydrogen","kind":"exit","elevation_m":0.0},
            {"id":"exit","kind":"exit","elevation_m":0.0}
        ],
        "edges":[pipe("left","methane","hydrogen"), pipe("stem","hydrogen","exit")]
    });
    let reference = ReferenceConditions::default();
    let hydrogen = Composition::pure(Component::Hydrogen);
    let rho = IdealGas::new(6000.0)
        .unwrap()
        .evaluate(reference.pressure_pa, reference.temperature_k, &hydrogen)
        .unwrap()
        .values
        .density_kg_m3;
    let input = quality();
    let injection = 500.0 * M_HYDROGEN;
    let conditions = json!({
        "pressure_pa_abs": {"methane": 3e6},
        "mass_injection_kg_s": {"exit": -500.0 * (M_METHANE + M_HYDROGEN)},
        "normal_volume_flow": {"hydrogen": {"value": injection / rho, "reference": reference}}
    });
    let result = run(network, conditions, Some(&input), None).unwrap();
    let state = result.values();
    assert_eq!(state.normal_density_kg_m3["hydrogen"], rho);
    assert!((state.net_injection_kg_s["hydrogen"] - injection).abs() < 1e-12);
    let mixed = &state.quality.as_ref().unwrap().node_properties["hydrogen"];
    assert!((mixed.composition.fraction(Component::Hydrogen) - 0.5).abs() < 1e-10);
}

#[test]
fn y_and_mesh_match_the_molar_energy_balance_and_use_local_density() {
    let input = quality();
    for mesh in [false, true] {
        let (network, boundary) = setup(mesh);
        let simulation = run(network, boundary, Some(&input), None).unwrap();
        let state = simulation.values();
        let field = state.quality.as_ref().unwrap();
        let exit = &field.node_properties["exit"];
        assert!((exit.composition.fraction(Component::Hydrogen) - 0.5).abs() < 1e-10);
        assert!((exit.pcs_j_mol - 0.5 * (H_METHANE + H_HYDROGEN)).abs() < 1e-5);
        assert!(exit.gross_wobbe_j_m3.unwrap() > 0.0);
        assert!(field.max_relative_component_imbalance <= 1e-10);
        assert!(state.mass_flow_kg_s["right"] < 0.0);
        assert_eq!(
            field.element_composition["right"],
            Composition::pure(Component::Hydrogen)
        );
        if mesh {
            assert!(state.mass_flow_kg_s["arc_up"] > 0.0);
            assert!(
                (field.node_properties["aux"]
                    .composition
                    .fraction(Component::Hydrogen)
                    - 0.5)
                    .abs()
                    < 1e-10
            );
        }
        let cell = state.pipe_cells["stem"][0];
        let reference = IdealGas::new(6000.0)
            .unwrap()
            .evaluate(
                Pressure::from_pascals(cell.mean_pressure_pa).unwrap(),
                t(295.0),
                &exit.composition,
            )
            .unwrap()
            .values
            .density_kg_m3;
        assert!((cell.density_kg_m3 / reference - 1.0).abs() < 1e-10);
    }
}

#[test]
fn energy_nomination_changes_mass_and_metered_volume_for_a_different_source() {
    let network = json!({
        "nodes":[{"id":"s","kind":"entry","elevation_m":0.0},{"id":"out","kind":"exit","elevation_m":0.0}],
        "edges":[pipe("line","s","out")]
    });
    let boundary = json!({"pressure_pa_abs":{"s":5e6}});
    let mut input = QualityInput::new(CombustionTemperature::C25, MeteringTemperature::C0);
    let power = 2500.0 * 1000.0; // 2500 kWh/h
    input.energy_withdrawal_w.insert("out".into(), power);
    let mut volume = Vec::new();
    for (component, molar_mass, pcs) in [
        (Component::Methane, M_METHANE, H_METHANE),
        (Component::Hydrogen, M_HYDROGEN, H_HYDROGEN),
    ] {
        input
            .injection_composition
            .insert("s".into(), Composition::pure(component));
        let answer = run(network.clone(), boundary.clone(), Some(&input), None).unwrap();
        let state = answer.values();
        let field = state.quality.as_ref().unwrap();
        assert!((state.mass_flow_kg_s["line"] / (power * molar_mass / pcs) - 1.0).abs() < 1e-10);
        assert!((field.delivered_energy_w["out"] / power - 1.0).abs() < 1e-10);
        volume.push(field.delivery_volume_m3_s["out"].unwrap());
    }
    assert!(volume[1] > 3.0 * volume[0]);
}

#[test]
fn uniform_quality_preserves_original_isothermal_hydraulics_bit_for_bit() {
    let (network, boundary) = setup(true);
    for component in [Component::Methane, Component::Hydrogen] {
        let mut uniform = quality();
        for composition in uniform.injection_composition.values_mut() {
            *composition = Composition::pure(component);
        }
        let comparison =
            run_with_base(network.clone(), boundary.clone(), None, None, component, 1e-12)
                .unwrap();
        let candidate = run(network.clone(), boundary.clone(), Some(&uniform), None).unwrap();
        for (old, new) in [
            (
                &comparison.values().pressure_pa_abs,
                &candidate.values().pressure_pa_abs,
            ),
            (
                &comparison.values().mass_flow_kg_s,
                &candidate.values().mass_flow_kg_s,
            ),
            (
                &comparison.values().normal_flow_m3_s,
                &candidate.values().normal_flow_m3_s,
            ),
        ] {
            for (id, value) in old {
                assert_eq!(new[id].to_bits(), value.to_bits(), "{id}");
            }
        }
        let quality = candidate.values().quality.as_ref().unwrap();
        assert_eq!(quality.iterations, 1);
    }
}

#[test]
fn thermal_and_molar_mixing_keep_the_actual_temperatures_and_compositions() {
    let (network, boundary) = setup(false);
    let quality = quality();
    let thermal = ThermalInput {
        dynamic: None,
        ground_temperature_k: Some(t(280.0)),
        pipe_ground_temperature_k: Default::default(),
        default_heat_transfer_w_m2_k: Some(0.0),
        pipe_heat_transfer_w_m2_k: Default::default(),
        injection_temperature_k: [("methane".into(), t(310.0)), ("hydrogen".into(), t(265.0))]
            .into(),
        max_iterations: 60,
        damping: 0.85,
        temperature_tolerance_k: 1e-8,
        pressure_tolerance_pa: 1e-4,
    };
    let run = run(network, boundary, Some(&quality), Some(&thermal)).unwrap();
    let state = run.values();
    let field = state.quality.as_ref().unwrap();
    let expected = (M_METHANE * 310.0 + M_HYDROGEN * 265.0) / (M_METHANE + M_HYDROGEN);
    let exit = &field.node_properties["exit"];
    let actual = state.thermal.as_ref().unwrap().node_temperature_k["exit"];
    assert!((actual.kelvin() - expected).abs() < 1e-7);
    assert_eq!(exit.temperature_k, actual);
    assert!((exit.composition.fraction(Component::Hydrogen) - 0.5).abs() < 1e-10);
}

#[test]
fn source_table_reproduces_the_direct_mixed_eos_and_rejects_an_outside_recipe() {
    let methane = Composition::pure(Component::Methane);
    let hydrogen = Composition::pure(Component::Hydrogen);
    let mixture = Composition::methane_hydrogen(0.5).unwrap();
    let temperature = t(295.0);
    // Source coordinates are intentionally ordered H2, CH4 rather than CH4, H2.
    let mut cache = GasTableCache::new(Gerg2008);
    let table = cache
        .get_or_build_local_isothermal(temperature, &[hydrogen, methane])
        .unwrap();
    let (net, boundary) = setup(true);
    let network: Network = serde_json::from_value(net.clone()).unwrap();
    let conditions: SimulationConditions = serde_json::from_value(boundary.clone()).unwrap();
    let solve_with = |input: &QualityInput, table: Option<&GasTable>| {
        let mut config = SteadyConfig::new(&Gerg2008, &methane, temperature);
        config.friction = Some(PipeFriction::Constant(0.012));
        config.quality = Some(input);
        config.table = table.map(|table| (table, &[0.0, 1.0][..]));
        let stamp = ModelStamp::new(
            ModelOptions {
                eos: EosModel::Gerg2008,
                quality: true,
                ..Default::default()
            },
            SolverOptions {
                relative_tolerance: 1e-11,
                continuity_tolerance: 1e-12,
                ..Default::default()
            },
            Fingerprint::from_bytes(&serde_json::to_vec(&net).unwrap()),
            Fingerprint::from_bytes(&serde_json::to_vec(&(&boundary, input)).unwrap()),
            table.map_or(EosEvaluation::Direct, GasTable::evaluation),
        )
        .unwrap();
        steady::solve(&network, &conditions, &config, None, stamp)
    };
    let input = quality();
    let tabulated = solve_with(&input, Some(&table)).unwrap();
    let direct = solve_with(&input, None).unwrap();
    let result = tabulated.values();
    let field = result.quality.as_ref().unwrap();
    assert!((field.node_properties["exit"].hydrogen_mole_fraction - 0.5).abs() < 1e-10);
    for id in ["join", "aux", "exit"] {
        assert!(
            (result.pressure_pa_abs[id] / direct.values().pressure_pa_abs[id] - 1.0).abs() < 1e-6
        );
    }
    let outlet = result.pipe_cells["stem"][0];
    let direct_at_cell = Gerg2008
        .evaluate(
            Pressure::from_pascals(outlet.mean_pressure_pa).unwrap(),
            temperature,
            &mixture,
        )
        .unwrap()
        .values;
    assert!((outlet.density_kg_m3 / direct_at_cell.density_kg_m3 - 1.0).abs() < 1e-6);

    let mut outside = input;
    outside
        .injection_composition
        .insert("hydrogen".into(), Composition::pure(Component::Nitrogen));
    let err = solve_with(&outside, Some(&table)).unwrap_err();
    assert!(matches!(err, SolveError::IllPosed { .. }), "{err}");
    assert!(
        err.to_string()
            .contains("outside the declared EOS source simplex"),
        "{err}"
    );
}
