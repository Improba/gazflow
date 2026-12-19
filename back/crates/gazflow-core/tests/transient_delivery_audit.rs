//! Independent two-source material, origin and gross-energy balance at a delivery.
use std::collections::BTreeMap;

use gazflow_core::{
    gas::{
        calorific::{CombustionTemperature, MeteringTemperature},
        composition::{Component, Composition},
    },
    network::Network,
    quality::{
        batches::BatchColumn,
        delivery::{DeliveryAuditInput, DeliveryBasis},
        transport::{TransportFlows, TransportState},
    },
};
use serde_json::json;

const M_CH4: f64 = 0.016_042_46;
const M_H2: f64 = 0.002_015_88;
const PCS_CH4: f64 = 890_580.0;
const PCS_H2: f64 = 285_830.0;

fn near(actual: f64, expected: f64, absolute: f64) {
    assert!(
        (actual - expected).abs() <= absolute,
        "{actual} != {expected} ± {absolute}"
    );
}

fn network() -> Network {
    serde_json::from_value(json!({
        "nodes":[{"id":"a","kind":"entry","elevation_m":0},
                 {"id":"b","kind":"entry","elevation_m":0},
                 {"id":"mix","kind":"interior","elevation_m":0},
                 {"id":"out","kind":"exit","elevation_m":0}],
        "edges":[{"id":"left","kind":"valve","from":"a","to":"mix"},
                 {"id":"right","kind":"valve","from":"b","to":"mix"},
                 {"id":"pipe","kind":"pipe","from":"mix","to":"out","length_m":10.0,
                  "diameter_m":0.6,"roughness_m":0.00005}]
    }))
    .unwrap()
}

fn state() -> TransportState {
    let methane = Composition::pure(Component::Methane);
    let net = network();
    let mut state = TransportState::new(
        &net,
        [("pipe".into(), BatchColumn::uniform(0.5, methane).unwrap())].into(),
        net.nodes.iter().map(|n| (n.id.clone(), methane)).collect(),
    )
    .unwrap();
    let input: DeliveryAuditInput = serde_json::from_value(json!({
        "injection_nodes":["a","b"],
        "mixing_nodes":{"mix":{"maximum_hydrogen_mole_fraction":0.2}},
        "delivery_nodes":{"out":{"maximum_hydrogen_mole_fraction":0.2}},
    }))
    .unwrap();
    state
        .enable_delivery_audit(
            &net,
            input,
            DeliveryBasis::new(CombustionTemperature::C25, MeteringTemperature::C15),
        )
        .unwrap();
    state
}

fn flows(a: f64, b: f64) -> TransportFlows {
    let total = a + b;
    TransportFlows {
        element_ports_kg_s: [
            ("left".into(), [a; 2]),
            ("right".into(), [b; 2]),
            ("pipe".into(), [total; 2]),
        ]
        .into(),
        external_kg_s: [("a".into(), a), ("b".into(), b), ("out".into(), -total)].into(),
        relative_mass_balance_tolerance: 1e-12,
        ..Default::default()
    }
}

fn recipes(b: Composition) -> BTreeMap<String, Composition> {
    [
        ("a".into(), Composition::pure(Component::Methane)),
        ("b".into(), b),
    ]
    .into()
}

// Closed-form ISO 6976 C25/C15 for this binary fixture. All values use SI.
fn independent_wobbe(hydrogen: f64) -> f64 {
    let methane = 1.0 - hydrogen;
    let z = 1.0 - (methane * 0.04452 - hydrogen * 0.01).powi(2);
    let density = (methane * M_CH4 + hydrogen * M_H2) / 0.028_965_46 * 0.999_595 / z;
    let gross = methane * PCS_CH4 + hydrogen * PCS_H2;
    gross * 101_325.0 / (z * 8.314_462_1 * 288.15 * density.sqrt())
}

#[test]
fn two_variable_injections_close_and_measure_the_actual_front_at_delivery() {
    let mut tracked = state();
    let recipes = recipes(Composition::pure(Component::Hydrogen));
    let q1 = 8.0 * M_CH4 + 2.0 * M_H2;
    let q2 = 6.0 * M_CH4 + 4.0 * M_H2;
    let first = tracked
        .advance(&flows(8.0 * M_CH4, 2.0 * M_H2), &recipes, 10.0)
        .unwrap();
    let first = first.delivery_audit.unwrap();
    assert_eq!(first.mixing["mix"].hydrogen_above_maximum_s, 0.0);
    near(
        first.mixing["mix"].maximum_hydrogen_mole_fraction,
        0.2,
        1e-14,
    );
    let checkpoint = serde_json::to_string(&tracked).unwrap();
    let mut resumed: TransportState = serde_json::from_str(&checkpoint).unwrap();
    for transport in [&mut tracked, &mut resumed] {
        let balance = transport
            .advance(&flows(6.0 * M_CH4, 4.0 * M_H2), &recipes, 10.0)
            .unwrap();
        near(balance.mass_residual_kg(), 0.0, 1e-12);
        assert!(
            balance
                .component_residual_moles()
                .iter()
                .all(|n| n.abs() < 1e-10)
        );
    }
    let total = tracked.delivery_audit().unwrap();
    assert_eq!(
        serde_json::to_value(total).unwrap(),
        serde_json::to_value(resumed.delivery_audit()).unwrap()
    );
    let delivery = &total.deliveries["out"];
    // The entire first mixture has passed by the end of the second interval.
    let first_mixture_seconds = 10.0;
    let second_mixture_seconds = 10.0 - 0.5 / q2;
    near(delivery.mass_kg, 10.0 * (q1 + q2), 1e-10);
    near(
        delivery.hydrogen.hydrogen_above_maximum_s,
        second_mixture_seconds,
        1e-10,
    );
    near(total.mixing["mix"].hydrogen_above_maximum_s, 10.0, 1e-10);
    near(delivery.origin_mass_kg.initial_stock_kg, 0.5, 1e-12);
    near(
        delivery.origin_mass_kg.source_kg["a"],
        M_CH4 * (8.0 * first_mixture_seconds + 6.0 * second_mixture_seconds),
        1e-10,
    );
    near(
        delivery.origin_mass_kg.source_kg["b"],
        M_H2 * (2.0 * first_mixture_seconds + 4.0 * second_mixture_seconds),
        1e-10,
    );
    let reference_pcs = PCS_CH4
        * (0.5 / M_CH4 + 8.0 * first_mixture_seconds + 6.0 * second_mixture_seconds)
        + PCS_H2 * (2.0 * first_mixture_seconds + 4.0 * second_mixture_seconds);
    near(delivery.gross_energy_j, reference_pcs, 1e-5);
    let wobbe = delivery.gross_wobbe_j_m3.as_ref().unwrap();
    near(wobbe.minimum, independent_wobbe(0.4), 1e-5);
    near(wobbe.maximum, independent_wobbe(0.0), 1e-5);
    near(total.gross_energy_balance.residual_j(), 0.0, 1e-5);
}

#[test]
fn equal_recipes_still_have_distinct_origins_and_a_missing_recipe_cannot_be_inferred() {
    let mut tracked = state();
    let recipe = recipes(Composition::pure(Component::Methane));
    let flow = flows(0.10, 0.15);
    assert!(
        tracked
            .advance(&flow, &BTreeMap::new(), 4.0)
            .unwrap_err()
            .contains("recipe")
    );
    assert!(tracked.delivery_audit().is_none());
    tracked.advance(&flow, &recipe, 4.0).unwrap();
    let delivery = &tracked.delivery_audit().unwrap().deliveries["out"];
    near(delivery.origin_mass_kg.initial_stock_kg, 0.5, 1e-12);
    near(delivery.origin_mass_kg.source_kg["a"], 0.2, 1e-12);
    near(delivery.origin_mass_kg.source_kg["b"], 0.3, 1e-12);
}

#[test]
fn a_capacity_limit_cannot_merge_away_an_inclusive_hydrogen_crossing() {
    use gazflow_core::quality::transport::ParcelReduction;
    let mut tracked = state();
    let reduction: ParcelReduction = serde_json::from_value(json!({
        "max_parcels_per_pipe":2, "mole_fraction_bin_width":1.0,
    }))
    .unwrap();
    tracked.enable_parcel_reduction(reduction).unwrap();
    let flow = flows(8.0 * M_CH4, 2.0 * M_H2);
    let known = recipes(Composition::pure(Component::Hydrogen));
    let exact = tracked
        .advance(&flow, &known, 1.0)
        .unwrap()
        .delivery_audit
        .unwrap();
    assert_eq!(exact.mixing["mix"].hydrogen_above_maximum_s, 0.0);
    let before = serde_json::to_value(&tracked).unwrap();
    let mut changed = known;
    changed.insert("a".into(), Composition::methane_hydrogen(0.1).unwrap());
    let error = tracked.advance(&flow, &changed, 1.0).unwrap_err();
    assert!(error.contains("limit of 2 parcels"), "{error}");
    assert_eq!(serde_json::to_value(tracked).unwrap(), before);
}

#[test]
fn radial_heat_and_two_injection_temperatures_do_not_change_gross_chemical_energy() {
    use gazflow_core::{
        gas::eos::IdealGas,
        quality::transport::{PipeThermalCell, PipeThermalForcing, ThermalPhase},
        thermal::radial::{DynamicThermalInput, RadialTemperature},
        units::{Pressure, Temperature},
    };
    let net = network();
    let methane = Composition::pure(Component::Methane);
    let hyd = Composition::pure(Component::Hydrogen);
    let eos = IdealGas::new(14_500.0).unwrap();
    let p = Pressure::from_pascals(3e6).unwrap();
    let t = |kelvin| Temperature::from_kelvin(kelvin).unwrap();
    let column = BatchColumn::from_batches([gazflow_core::quality::batches::Batch::thermal(
        0.5,
        methane,
        &eos,
        p,
        t(300.0),
        0.0,
    )
    .unwrap()])
    .unwrap();
    let mut transport = TransportState::new_thermal(
        &net,
        [("pipe".into(), column)].into(),
        net.nodes.iter().map(|n| (n.id.clone(), methane)).collect(),
        net.nodes.iter().map(|n| (n.id.clone(), t(300.0))).collect(),
    )
    .unwrap();
    let model: DynamicThermalInput = serde_json::from_value(json!({"pipes":{"pipe":{
        "wall_thickness_m":0.012, "wall_conductivity_w_m_k":45.0,
        "wall_volumetric_capacity_j_m3_k":3.6e6, "soil_outer_radius_m":0.9,
        "soil_conductivity_w_m_k":1.6, "soil_volumetric_capacity_j_m3_k":2.1e6,
        "gas_film_w_m2_k":8.0,
    }}}))
    .unwrap();
    transport
        .initialize_radial(
            &model,
            [(
                "pipe".into(),
                vec![RadialTemperature {
                    wall_k: t(300.0),
                    soil_k: t(295.0),
                }],
            )]
            .into(),
        )
        .unwrap();
    let input: DeliveryAuditInput =
        serde_json::from_value(json!({"injection_nodes":["a","b"], "delivery_nodes":{"out":{"maximum_hydrogen_mole_fraction":0.20}}}))
            .unwrap();
    transport
        .enable_delivery_audit(
            &net,
            input,
            DeliveryBasis::new(CombustionTemperature::C25, MeteringTemperature::C15),
        )
        .unwrap();
    let phase = ThermalPhase {
        eos: &eos,
        node_pressure_pa_abs: net.nodes.iter().map(|n| (n.id.clone(), p)).collect(),
        injection_temperature_k: [("a".into(), t(290.0)), ("b".into(), t(330.0))].into(),
        station_discharge_temperature_k: BTreeMap::new(),
        pipes: [(
            "pipe".into(),
            PipeThermalForcing {
                length_m: 10.0,
                diameter_m: 0.6,
                transfer_w_m2_k: 0.0,
                ground: t(285.0),
                cells: vec![PipeThermalCell {
                    mass_kg: 0.5,
                    pressure_pa_abs: p,
                    pressure_rate_pa_s: 0.0,
                }],
            },
        )]
        .into(),
        merge_temperature_tolerance_k: 1e-8,
    };
    let recipes = recipes(hyd);
    let mut isothermal = state();
    for (a, b) in [(8.0, 2.0), (6.0, 4.0)] {
        let rates = flows(a * M_CH4, b * M_H2);
        let (warm, energy) = transport
            .advance_thermal_dynamic(&rates, &recipes, 10.0, &phase, &model)
            .unwrap();
        let cold = isothermal.advance(&rates, &recipes, 10.0).unwrap();
        let warm = warm.delivery_audit.unwrap();
        let cold = cold.delivery_audit.unwrap();
        let a = &warm.deliveries["out"];
        let b = &cold.deliveries["out"];
        near(a.mass_kg, b.mass_kg, 1e-12);
        near(a.gross_energy_j, b.gross_energy_j, 1e-5);
        near(
            a.hydrogen.hydrogen_above_maximum_s,
            b.hydrogen.hydrogen_above_maximum_s,
            1e-12,
        );
        near(
            a.origin_mass_kg.initial_stock_kg,
            b.origin_mass_kg.initial_stock_kg,
            1e-12,
        );
        for (source, mass) in &a.origin_mass_kg.source_kg {
            near(*mass, b.origin_mass_kg.source_kg[source], 1e-12);
        }
        for (a, b) in a.component_moles.iter().zip(b.component_moles.iter()) {
            near(*a, *b, 1e-10);
        }
        near(energy.enthalpy_residual_j(), 0.0, 1e-6);
        near(energy.radial.as_ref().unwrap().residual_j(), 0.0, 1e-5);
        near(warm.gross_energy_balance.residual_j(), 0.0, 1e-5);
    }
}

#[test]
fn r07_each_delivery_matches_the_displaced_masses_across_a_restart() {
    // Translation in mass coordinates gives a reference even at a partially crossed front.
    let recipes = recipes(Composition::pure(Component::Hydrogen));
    let first = 8.0 * M_CH4 + 2.0 * M_H2;
    let second = 6.0 * M_CH4 + 4.0 * M_H2;
    for count in [1, 7, 40] {
        let mut transport = state();
        let dt = 10.0 / f64::from(count);
        for i in 1..=2 * count {
            let time = f64::from(i) * dt;
            let source = if i <= count {
                flows(8.0 * M_CH4, 2.0 * M_H2)
            } else {
                flows(6.0 * M_CH4, 4.0 * M_H2)
            };
            let balance = transport.advance(&source, &recipes, dt).unwrap();
            near(balance.mass_residual_kg(), 0.0, 1e-12);
            for residual in balance.component_residual_moles() {
                near(residual, 0.0, 1e-10);
            }
            let audit = transport.delivery_audit().unwrap();
            let delivered = &audit.deliveries["out"];
            let total = first * time.min(10.0) + second * (time - 10.0).max(0.0);
            let stock = total.min(0.5);
            let mix1 = ((total - stock) / first).min(10.0);
            let mix2 = (time - 10.0 - 0.5 / second).max(0.0);
            let ch4 = 8.0 * mix1 + 6.0 * mix2;
            let h2 = 2.0 * mix1 + 4.0 * mix2;
            near(delivered.mass_kg, total, 1e-10);
            near(delivered.origin_mass_kg.initial_stock_kg, stock, 1e-12);
            for (id, mass) in [("a", ch4 * M_CH4), ("b", h2 * M_H2)] {
                near(
                    delivered
                        .origin_mass_kg
                        .source_kg
                        .get(id)
                        .copied()
                        .unwrap_or(0.0),
                    mass,
                    1e-10,
                );
            }
            near(delivered.hydrogen.hydrogen_above_maximum_s, mix2, 1e-10);
            near(
                delivered.gross_energy_j,
                PCS_CH4 * (stock / M_CH4 + ch4) + PCS_H2 * h2,
                1e-5,
            );
            near(audit.gross_energy_balance.residual_j(), 0.0, 1e-5);
            if i == count {
                transport =
                    serde_json::from_slice(&serde_json::to_vec(&transport).unwrap()).unwrap();
            }
        }
    }
}
