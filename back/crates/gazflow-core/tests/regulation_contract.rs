use gazflow_core::network::{Network, SimulationConditions};
use serde_json::{Value, json};

fn two_nodes(edge: Value) -> Network {
    serde_json::from_value(json!({
        "nodes": [{"id":"u","kind":"entry","elevation_m":0},
                  {"id":"d","kind":"exit","elevation_m":0}],
        "edges":[edge]
    }))
    .unwrap()
}

#[test]
fn operating_command_roundtrips_with_its_physical_units() {
    let source = json!({"pressure_pa_abs":{"u":7000000.0},"mass_injection_kg_s":{"d":-5.0},
        "regulation":{"r":{"command":"in_service","pressure_setpoint_pa_abs":2000000.0,
                            "droop_pa_per_kg_s":500.0}}});
    let conditions: SimulationConditions = serde_json::from_value(source.clone()).unwrap();
    let effective = serde_json::to_value(&conditions).unwrap();
    assert_eq!(effective["regulation"], source["regulation"]);
}

#[test]
fn incompatible_command_names_the_equipment() {
    let network = two_nodes(json!({"id":"r","kind":"regulator","from":"u","to":"d"}));
    let conditions = serde_json::from_value(json!({
        "pressure_pa_abs":{"u":7000000.0},"regulation":{"r":{"command":"effective_cv","cv":20.0}}
    }))
    .unwrap();
    let error = network.validate_simulation(&conditions).unwrap_err();
    assert_eq!(error.object, "r");
}

#[test]
fn native_cv_installation_roundtrips() {
    let sizing = json!({"diameter_mm":100.0,
        "forward":{"x_t":0.5,"x_tp":0.4,"piping_factor":0.8}});
    let network = two_nodes(
        json!({"id":"v","kind":"cv_valve","from":"u","to":"d","cv":100.0,
        "sizing":sizing}),
    );
    let restored = serde_json::to_value(&network).unwrap();
    assert_eq!(restored["edges"][0]["sizing"], sizing);
}
