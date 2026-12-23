//! Strict cartographic import. Units and defaults are part of the serialized mapping.
use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use gazflow_core::network::{Network, SimulationConditions};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::v2::ImportError;

const MISSING_READER: &str = "l’import cartographique demande Python et pyproj, \
    installer le paquet python3-pyproj";

type Result<T> = std::result::Result<T, ImportError>;

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Mapping {
    pub format: Format,
    pub atmosphere_pa_abs: Option<f64>,
    pub nodes: Layer,
    pub edges: Layer,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Format {
    Csv,
    Geojson,
    Shapefile,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Layer {
    pub crs: Option<String>,
    pub x: Option<String>,
    pub y: Option<String>,
    pub wkt: Option<String>,
    pub fields: BTreeMap<String, Field>,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Field {
    pub field: Option<String>,
    pub unit: Option<String>,
    #[serde(default)]
    pub optional: bool,
    pub default: Option<Value>,
    #[serde(default)]
    pub values: BTreeMap<String, String>,
}

#[derive(Debug, Deserialize)]
struct Record {
    properties: Value,
    position: Option<[f64; 2]>,
    geodesic_m: Option<f64>,
}

#[derive(Debug, Deserialize)]
struct Layers {
    nodes: Vec<Record>,
    edges: Vec<Record>,
    nodes_crs: Option<String>,
    edges_crs: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct AppliedValue {
    pub object: String,
    pub field: String,
    pub source: &'static str,
    pub value: Value,
}

#[derive(Debug, Serialize)]
pub struct CartographicImport {
    pub network: Network,
    pub conditions: SimulationConditions,
    pub applied: Vec<AppliedValue>,
    pub nodes_crs: Option<String>,
    pub edges_crs: Option<String>,
}

impl CartographicImport {
    fn record(&mut self, object: &str, field: &str, source: &'static str, value: &Value) {
        self.applied.push(AppliedValue {
            object: object.into(),
            field: field.into(),
            source,
            value: value.clone(),
        });
    }
}

fn err(object: &str, field: &str, message: impl Into<String>) -> ImportError {
    ImportError::new(object, field, message)
}

/// Interpreter shipped next to the engine by the Windows installer, else the system one.
fn python() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|engine| Some(engine.parent()?.join("python").join("python.exe")))
        .filter(|path| path.is_file())
        .unwrap_or_else(|| "/usr/bin/python3".into())
}

fn read_layers(nodes: &Path, edges: &Path, mapping: &Mapping) -> Result<Layers> {
    let mut child = Command::new(python())
        .args(["-I", "-X", "utf8", "-c", include_str!("layers.py")])
        .arg(nodes)
        .arg(edges)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| err("cartography", "reader", format!("{MISSING_READER} ({e})")))?;
    let request = serde_json::to_vec(mapping).map_err(|e| err("mapping", "json", e.to_string()))?;
    let write = child.stdin.take().expect("piped stdin").write_all(&request);
    let response = child
        .wait_with_output()
        .map_err(|e| err("cartography", "reader", e.to_string()))?;
    if !response.status.success() {
        let reason = String::from_utf8_lossy(&response.stderr);
        if reason.contains("ModuleNotFoundError") {
            return Err(err("cartography", "reader", MISSING_READER));
        }
        return Err(err("cartography", "reader", reason.trim()));
    }
    write.map_err(|e| err("mapping", "reader", e.to_string()))?;
    serde_json::from_slice(&response.stdout)
        .map_err(|e| err("cartography", "reader", e.to_string()))
}

/// Resolves a dotted path (`a.b`, `a[1].b`) inside a JSON properties object.
fn resolve_field<'a>(props: &'a Value, path: &str) -> Option<&'a Value> {
    let mut current = props;
    for segment in path.split('.') {
        if let Some(bracket) = segment.find('[') {
            let key = &segment[..bracket];
            let idx: usize = segment[bracket + 1..].trim_end_matches(']').parse().ok()?;
            if !key.is_empty() {
                current = current.get(key)?;
            }
            current = current.get(idx)?;
        } else {
            current = current.get(segment)?;
        }
    }
    Some(current)
}

fn identifier(value: &Value) -> Option<String> {
    match value {
        Value::String(s) if !s.trim().is_empty() => Some(s.clone()),
        Value::Number(n) if n.is_i64() || n.is_u64() => Some(n.to_string()),
        Value::Number(n) => {
            let v = n.as_f64()?;
            (v.fract() == 0.0 && v.abs() < (1u64 << 53) as f64).then(|| format!("{v:.0}"))
        }
        _ => None,
    }
}

struct Row<'a> {
    id: String,
    props: &'a Value,
    layout: &'a Layer,
    atmosphere: Option<f64>,
    report: &'a mut CartographicImport,
}

impl<'a> Row<'a> {
    fn new(
        index: usize,
        props: &'a Value,
        layout: &'a Layer,
        atmosphere: Option<f64>,
        report: &'a mut CartographicImport,
    ) -> Result<Self> {
        let field = layout
            .fields
            .get("id")
            .and_then(|f| f.field.as_deref())
            .ok_or_else(|| err("mapping", "id", "explicit column required"))?;
        let id = resolve_field(props, field)
            .and_then(identifier)
            .ok_or_else(|| {
                err(
                    &format!("row {}", index + 1),
                    "id",
                    "expected text or an exact integer",
                )
            })?;
        Ok(Self {
            id,
            props,
            layout,
            atmosphere,
            report,
        })
    }
    fn uses(&self, key: &str) -> bool {
        self.layout.fields.get(key).is_some_and(|spec| {
            !spec.optional
                || spec.default.is_some()
                || spec
                    .field
                    .as_deref()
                    .and_then(|f| resolve_field(self.props, f))
                    .is_some_and(|v| {
                        !v.is_null() && !v.as_str().is_some_and(|s| s.trim().is_empty())
                    })
        })
    }
    fn value(&mut self, key: &str) -> Result<Value> {
        let spec = self
            .layout
            .fields
            .get(key)
            .ok_or_else(|| err(&self.id, key, "missing mapping"))?;
        if let Some(v) = spec
            .field
            .as_deref()
            .and_then(|f| resolve_field(self.props, f))
            .filter(|v| !v.is_null() && !v.as_str().is_some_and(|s| s.trim().is_empty()))
        {
            return Ok(v.clone());
        }
        let v = spec
            .default
            .as_ref()
            .ok_or_else(|| err(&self.id, key, "missing value and no declared default"))?;
        self.report.record(&self.id, key, "mapping_default", v);
        Ok(v.clone())
    }
    fn label(&mut self, key: &str) -> Result<String> {
        let v = self.value(key)?;
        let text = identifier(&v)
            .ok_or_else(|| err(&self.id, key, "expected text or an exact integer"))?;
        let aliases = &self.layout.fields[key].values;
        if aliases.is_empty() {
            return Ok(text);
        }
        aliases
            .get(&text)
            .cloned()
            .ok_or_else(|| err(&self.id, key, format!("unmapped value {text}")))
    }
    fn number(&mut self, key: &str, dim: &str) -> Result<f64> {
        let v = self.value(key)?;
        let value = v
            .as_f64()
            .or_else(|| v.as_str()?.parse().ok())
            .filter(|v| v.is_finite())
            .ok_or_else(|| err(&self.id, key, "expected a finite number"))?;
        let (scale, offset) = scale_offset(
            dim,
            self.layout.fields[key].unit.as_deref(),
            self.atmosphere,
        )
        .map_err(|why| err(&self.id, key, why))?;
        let si = value * scale + offset;
        if !si.is_finite() {
            return Err(err(&self.id, key, "conversion overflow"));
        }
        Ok(si)
    }
    fn optional(&mut self, out: &mut Value, target: &str, key: &str, dim: &str) -> Result<()> {
        if self.uses(key) {
            out[target] = json!(self.number(key, dim)?);
        }
        Ok(())
    }
    fn bounds(
        &mut self,
        target: &mut Value,
        out: &str,
        min: &str,
        max: &str,
        dim: &str,
    ) -> Result<()> {
        let mut b = json!({});
        self.optional(&mut b, "min", min, dim)?;
        self.optional(&mut b, "max", max, dim)?;
        if b.as_object().is_some_and(|o| !o.is_empty()) {
            target[out] = b;
        }
        Ok(())
    }
}

fn scale_offset(
    dim: &str,
    unit: Option<&str>,
    atm: Option<f64>,
) -> std::result::Result<(f64, f64), String> {
    let unit = unit.ok_or("unit required")?;
    let scale = match (dim, unit) {
        ("length", "m")
        | ("pressure", "Pa_abs")
        | ("delta", "Pa")
        | ("mass", "kg/s")
        | ("scalar", "1")
        | ("cv", "US_gpm/sqrt_psi")
        | ("heat", "W/(m2.K)") => 1.0,
        ("length", "km") | ("pressure", "kPa_abs") | ("delta", "kPa") => 1000.0,
        ("length", "mm") => 0.001,
        ("pressure", "bar_abs") | ("delta", "bar") => 100_000.0,
        ("mass", "kg/h") => 1.0 / 3600.0,
        ("pressure", "bar_g" | "Pa_g") => {
            let atmosphere = atm
                .filter(|v| v.is_finite() && *v > 0.0)
                .ok_or("gauge pressure requires atmosphere_pa_abs")?;
            return Ok((if unit == "bar_g" { 100_000.0 } else { 1.0 }, atmosphere));
        }
        _ => return Err(format!("unsupported {dim} unit {unit:?}")),
    };
    Ok((scale, 0.0))
}

fn dimensional_field(key: &str) -> Option<&'static str> {
    Some(match key {
        "length" | "elevation" | "roughness" | "diameter" => "length",
        "min_pressure" | "max_pressure" | "pressure" => "pressure",
        "pressure_loss" | "max_differential" => "delta",
        "min_flow" | "max_flow" | "injection" => "mass",
        "heat_transfer" => "heat",
        "zeta" => "scalar",
        "cv" => "cv",
        _ => return None,
    })
}

fn check_layout(layout: &Layer, keys: &[&str], atm: Option<f64>) -> Result<()> {
    for (key, spec) in &layout.fields {
        if !keys.contains(&key.as_str()) {
            return Err(err("mapping", key, "unknown field"));
        }
        if let Some(dim) = dimensional_field(key) {
            scale_offset(dim, spec.unit.as_deref(), atm).map_err(|why| err("mapping", key, why))?;
        } else if spec.unit.is_some() {
            return Err(err(
                "mapping",
                key,
                "identifier or label cannot have a physical unit",
            ));
        }
        if spec.field.is_none() && spec.default.is_none() {
            return Err(err("mapping", key, "field or default required"));
        }
    }
    if layout.x.is_some() != layout.y.is_some() || (layout.wkt.is_some() && layout.x.is_some()) {
        return Err(err(
            "mapping",
            "geometry",
            "choose a WKT field or both x and y fields",
        ));
    }
    Ok(())
}

pub fn import(nodes: &Path, edges: &Path, mapping: &Mapping) -> Result<CartographicImport> {
    check_layout(
        &mapping.nodes,
        &[
            "id",
            "kind",
            "elevation",
            "min_pressure",
            "max_pressure",
            "min_flow",
            "max_flow",
            "pressure",
            "injection",
        ],
        mapping.atmosphere_pa_abs,
    )?;
    check_layout(
        &mapping.edges,
        &[
            "id",
            "kind",
            "from",
            "to",
            "length",
            "diameter",
            "roughness",
            "max_pressure",
            "min_flow",
            "max_flow",
            "heat_transfer",
            "max_differential",
            "zeta",
            "pressure_loss",
            "cv",
        ],
        mapping.atmosphere_pa_abs,
    )?;
    let layers = read_layers(nodes, edges, mapping)?;
    let mut result = CartographicImport {
        network: Network {
            nodes: Vec::new(),
            elements: Vec::new(),
            gas_sources: BTreeMap::new(),
        },
        conditions: SimulationConditions::default(),
        applied: Vec::new(),
        nodes_crs: layers.nodes_crs,
        edges_crs: layers.edges_crs,
    };
    for (i, rec) in layers.nodes.iter().enumerate() {
        let mut row = Row::new(
            i,
            &rec.properties,
            &mapping.nodes,
            mapping.atmosphere_pa_abs,
            &mut result,
        )?;
        let mut node = json!({"id": row.id,"kind":row.label("kind")?,"elevation_m":row.number("elevation","length")?});
        if let Some([lon, lat]) = rec.position {
            node["coordinates"] = json!({"longitude_deg":lon,"latitude_deg":lat});
        }
        row.bounds(
            &mut node,
            "pressure_bounds_pa_abs",
            "min_pressure",
            "max_pressure",
            "pressure",
        )?;
        row.bounds(
            &mut node,
            "mass_flow_bounds_kg_s",
            "min_flow",
            "max_flow",
            "mass",
        )?;
        if row.uses("pressure") {
            let p =
                gazflow_core::units::Pressure::from_pascals(row.number("pressure", "pressure")?)
                    .map_err(|e| err(&row.id, "pressure", e.to_string()))?;
            row.report
                .conditions
                .pressure_pa_abs
                .insert(row.id.clone(), p);
        }
        if row.uses("injection") {
            let q =
                gazflow_core::units::MassFlow::from_kg_per_second(row.number("injection", "mass")?)
                    .map_err(|e| err(&row.id, "injection", e.to_string()))?;
            row.report
                .conditions
                .mass_injection_kg_s
                .insert(row.id.clone(), q);
        }
        let node = serde_json::from_value(node).map_err(|e| err(&row.id, "node", e.to_string()))?;
        row.report.network.nodes.push(node);
    }
    for (i, rec) in layers.edges.iter().enumerate() {
        let mut row = Row::new(
            i,
            &rec.properties,
            &mapping.edges,
            mapping.atmosphere_pa_abs,
            &mut result,
        )?;
        let kind = row.label("kind")?;
        let mut edge =
            json!({"id":row.id,"from":row.label("from")?,"to":row.label("to")?,"kind":kind});
        row.bounds(
            &mut edge,
            "mass_flow_bounds_kg_s",
            "min_flow",
            "max_flow",
            "mass",
        )?;
        match kind.as_str() {
            "pipe" => {
                let spec = row.layout.fields.get("length");
                let field_value = spec
                    .and_then(|s| s.field.as_deref())
                    .and_then(|f| resolve_field(row.props, f));
                let absent = field_value.is_none_or(|v| v.is_null() || v.as_str() == Some(""));
                let length = if absent && let Some(m) = rec.geodesic_m {
                    row.report
                        .record(&row.id, "length", "geodesic_wgs84", &json!(m));
                    m
                } else {
                    row.number("length", "length")?
                };
                edge["length_m"] = json!(length);
                edge["diameter_m"] = json!(row.number("diameter", "length")?);
                edge["roughness_m"] = json!(row.number("roughness", "length")?);
                row.optional(&mut edge, "pressure_max_pa_abs", "max_pressure", "pressure")?;
                row.optional(&mut edge, "heat_transfer_w_m2_k", "heat_transfer", "heat")?;
            }
            "valve" => row.optional(
                &mut edge,
                "max_differential_pa",
                "max_differential",
                "delta",
            )?,
            "cv_valve" => edge["cv"] = json!(row.number("cv", "cv")?),
            "resistor" => {
                edge["resistance"] = match (row.uses("zeta"), row.uses("pressure_loss")) {
                    (true, false) => {
                        json!({"model":"drag","zeta":row.number("zeta","scalar")?,"diameter_m":row.number("diameter","length")?})
                    }
                    (false, true) => {
                        json!({"model":"fixed_loss","pressure_loss_pa":row.number("pressure_loss","delta")?})
                    }
                    _ => {
                        return Err(err(
                            &row.id,
                            "resistance",
                            "declare exactly one of zeta and pressure_loss",
                        ));
                    }
                };
            }
            "short_pipe" | "check_valve" | "regulator" | "compressor_station" => {}
            _ => return Err(err(&row.id, "kind", format!("unsupported element {kind}"))),
        }
        let edge =
            serde_json::from_value(edge).map_err(|e| err(&row.id, "element", e.to_string()))?;
        row.report.network.elements.push(edge);
    }
    result.network.validate()?;
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolve_field_follows_keys_and_indices() {
        let props = json!({"a": {"b": [10, {"c": "x"}]}, "flat": 1, "list": [[1, 2]]});
        assert_eq!(resolve_field(&props, "flat"), Some(&json!(1)));
        assert_eq!(resolve_field(&props, "a.b[0]"), Some(&json!(10)));
        assert_eq!(resolve_field(&props, "a.b[1].c"), Some(&json!("x")));
        assert_eq!(resolve_field(&props, "list[0]"), Some(&json!([1, 2])));
    }

    #[test]
    fn resolve_field_returns_none_for_missing_or_malformed_paths() {
        let props = json!({"a": {"b": [10]}});
        assert_eq!(resolve_field(&props, "z"), None);
        assert_eq!(resolve_field(&props, "a.z"), None);
        assert_eq!(resolve_field(&props, "a.b[3]"), None);
        assert_eq!(resolve_field(&props, "a.b[x]"), None);
    }

    #[test]
    fn identifier_keeps_text_and_normalizes_integral_numbers() {
        assert_eq!(identifier(&json!("0012")).as_deref(), Some("0012"));
        assert_eq!(identifier(&json!(12.0)).as_deref(), Some("12"));
        assert_eq!(identifier(&json!(12)).as_deref(), Some("12"));
        assert_eq!(identifier(&json!(12.5)), None);
        assert_eq!(identifier(&json!(" ")), None);
    }
}
