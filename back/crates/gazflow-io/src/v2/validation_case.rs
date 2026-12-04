//! Pont entre le modèle de réseau et `input.network` dans `validation-case/v1`.

use std::collections::BTreeSet;

use gazflow_core::network::{Network, SimulationConditions};
use serde_json::{Map, Value};

use super::ImportError;

const SCHEMA: &str = "validation-case/v1";

/// Lit le réseau d'un cas LV sans modifier les conditions aux limites ou les comparaisons.
pub fn read_network(case: &Value) -> Result<Network, ImportError> {
    let network = decode_network(case)?;
    network.validate()?;
    Ok(network)
}

fn decode_network(case: &Value) -> Result<Network, ImportError> {
    let input = input(case)?;
    let mut neutral = input.get("network").cloned().ok_or_else(|| {
        ImportError::new("validation-case", "input.network", "network is required")
    })?;
    let neutral_object = neutral.as_object_mut().ok_or_else(|| {
        ImportError::new(
            "validation-case",
            "input.network",
            "network must be an object",
        )
    })?;
    let eos = input
        .get("gas")
        .and_then(|gas| gas.get("eos"))
        .and_then(Value::as_str);
    let mut entries = BTreeSet::new();
    if let Some(sources) = neutral_object
        .get_mut("gas_sources")
        .and_then(Value::as_object_mut)
    {
        for (id, value) in sources {
            let gas = value.as_object_mut().ok_or_else(|| {
                ImportError::new(id, "gas_sources", "gas source must be an object")
            })?;
            if let Some(source_eos) = gas.remove("eos")
                && source_eos.as_str() != eos
            {
                return Err(ImportError::new(
                    id,
                    "eos",
                    "source EOS differs from the case model",
                ));
            }
            entries.insert(id.clone());
        }
    }
    if let Some(nodes) = neutral_object
        .get_mut("nodes")
        .and_then(Value::as_array_mut)
    {
        for node in nodes.iter_mut().filter_map(Value::as_object_mut) {
            if !node.contains_key("kind") {
                let kind = if node
                    .get("id")
                    .and_then(Value::as_str)
                    .is_some_and(|id| entries.contains(id))
                {
                    "entry"
                } else {
                    "interior"
                };
                node.insert("kind".into(), kind.into());
            }
        }
    }
    let network: Network = serde_json::from_value(neutral.clone())
        .map_err(|error| ImportError::new("validation-case", "input.network", error.to_string()))?;
    let normalized = serde_json::to_value(&network)
        .map_err(|error| ImportError::new("validation-case", "input.network", error.to_string()))?;
    let mut path = String::from("input.network");
    check_retained(&neutral, &normalized, &mut path)?;
    Ok(network)
}

/// Remplace le réseau d'un cas LV existant, en préservant les conditions et le protocole.
pub fn write_network(case: &mut Value, network: &Network) -> Result<(), ImportError> {
    network.validate()?;
    let input = input(case)?;
    let mut neutral = serde_json::to_value(network)
        .map_err(|error| ImportError::new("validation-case", "input.network", error.to_string()))?;
    if !network.gas_sources.is_empty() {
        let eos = input
            .get("gas")
            .and_then(|gas| gas.get("eos"))
            .and_then(Value::as_str)
            .filter(|value| !value.is_empty())
            .ok_or_else(|| {
                ImportError::new(
                    "validation-case",
                    "input.gas.eos",
                    "declare the case EOS before exporting gas sources",
                )
            })?;
        let sources = neutral
            .get_mut("gas_sources")
            .and_then(Value::as_object_mut)
            .ok_or_else(|| {
                ImportError::new(
                    "validation-case",
                    "gas_sources",
                    "invalid serialized sources",
                )
            })?;
        for gas in sources.values_mut() {
            gas.as_object_mut()
                .ok_or_else(|| {
                    ImportError::new(
                        "validation-case",
                        "gas_sources",
                        "invalid serialized gas source",
                    )
                })?
                .insert("eos".into(), eos.into());
        }
    }
    case.get_mut("input")
        .and_then(Value::as_object_mut)
        .ok_or_else(|| ImportError::new("validation-case", "input", "input must be an object"))?
        .insert("network".into(), neutral);
    Ok(())
}

/// Lit et valide les conditions explicites d'une simulation à partir de son cas LV.
pub fn read_simulation(case: &Value) -> Result<(Network, SimulationConditions), ImportError> {
    let network = decode_network(case)?;
    let boundary = input(case)?
        .get("boundary_conditions")
        .cloned()
        .ok_or_else(|| {
            ImportError::new(
                "validation-case",
                "input.boundary_conditions",
                "boundary conditions are required",
            )
        })?;
    let conditions = serde_json::from_value(boundary).map_err(|error| {
        ImportError::new(
            "validation-case",
            "input.boundary_conditions",
            error.to_string(),
        )
    })?;
    network.validate_simulation(&conditions)?;
    Ok((network, conditions))
}

fn input(case: &Value) -> Result<&Map<String, Value>, ImportError> {
    if case.get("schema").and_then(Value::as_str) != Some(SCHEMA) {
        return Err(ImportError::new(
            "validation-case",
            "schema",
            format!("expected {SCHEMA}"),
        ));
    }
    case.get("input")
        .and_then(Value::as_object)
        .ok_or_else(|| ImportError::new("validation-case", "input", "input must be an object"))
}

fn check_retained(
    original: &Value,
    normalized: &Value,
    path: &mut String,
) -> Result<(), ImportError> {
    match (original, normalized) {
        (Value::Object(source), Value::Object(result)) => {
            for (field, value) in source {
                let before_field = path.len();
                path.push('.');
                path.push_str(field);
                if let Some(output) = result.get(field) {
                    check_retained(value, output, path)?;
                } else if !value.is_null() && !value.as_object().is_some_and(Map::is_empty) {
                    return Err(ImportError::new(
                        "validation-case",
                        path,
                        "unsupported network field",
                    ));
                }
                path.truncate(before_field);
            }
        }
        (Value::Array(source), Value::Array(result)) => {
            for (index, (value, output)) in source.iter().zip(result).enumerate() {
                let before_index = path.len();
                path.push_str(&format!("[{index}]"));
                check_retained(value, output, path)?;
                path.truncate(before_index);
            }
        }
        _ => {}
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn neutral_simulation_checks_pressure_boundaries_across_separate_components() {
        let mut case = json!({
            "schema":SCHEMA, "input":{
                "network":{"nodes":[{"id":"a","kind":"entry","elevation_m":0.0},
                                    {"id":"b","kind":"entry","elevation_m":0.0}],"edges":[]},
                "boundary_conditions":{"pressure_pa_abs":{"a":4e6,"b":5e6}}}
        });
        read_simulation(&case).unwrap();
        assert!(read_network(&case).is_err());
        case["input"]["boundary_conditions"]["pressure_pa_abs"]
            .as_object_mut()
            .unwrap()
            .remove("b");
        assert!(
            read_simulation(&case)
                .unwrap_err()
                .to_string()
                .contains("b.")
        );
    }
}
