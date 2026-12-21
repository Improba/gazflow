//! Optional Tables sidecar for a GasLib pressure review. Checksums bind the
//! declaration to its CSV files. They cannot authenticate the external issuer.

use super::{AppliedValue, Fingerprint, Network, Parts, Pressure, Problem, Result, fingerprint};
use gazflow_core::network::Element;
use gazflow_io::v2::gaslib::{InletPressureInterpretation, InletPressureReview};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;

pub(super) const FILE: &str = "inlet_pressure_review.json";
const FIELD: &str = "inlet_pressure_review";
const EXTERNAL: &str = "external_declaration";

#[derive(Serialize, Deserialize)]
enum Version {
    #[serde(rename = "gazflow-tables-inlet-pressure-declaration/v1")]
    V1,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Declaration {
    schema_version: Version,
    tables_sha256: Fingerprint,
    review: Review,
    declaration_sha256: Fingerprint,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Review {
    net_sha256: Fingerprint,
    atmosphere_pa_abs: Pressure,
    decisions: Vec<Decision>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Decision {
    object: String,
    original_value: String,
    original_unit: String,
    minimum_pa_abs: Pressure,
    interpretation: Interpretation,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Interpretation {
    ZeroGauge,
    CorrectedAbsolute,
}

impl Review {
    // Bind only to the actual SQL head. Never search older imports by network hash.
    fn check(&self, network: &Network) -> Result<()> {
        if self.decisions.is_empty() {
            return Err(Problem::input(FILE, "déclaration vide"));
        }
        let mut limits = BTreeMap::new();
        for element in &network.elements {
            if let Element::Regulator { limits: active, .. }
            | Element::CompressorStation { limits: active, .. } = element
            {
                limits.insert(element.link().id.as_str(), active.inlet_min_pressure_pa_abs);
            }
        }
        for d in &self.decisions {
            if d.original_unit != "bar"
                || d.original_value.parse::<f64>() != Ok(0.0)
                || d.minimum_pa_abs.pascals() < self.atmosphere_pa_abs.pascals()
                || (matches!(d.interpretation, Interpretation::ZeroGauge)
                    && d.minimum_pa_abs != self.atmosphere_pa_abs)
                || limits.remove(d.object.as_str()) != Some(Some(d.minimum_pa_abs))
            {
                return Err(Problem::input(
                    FILE,
                    "déclaration incohérente avec les minima d’entrée ou doublon",
                )
                .with_object(d.object.clone()));
            }
        }
        Ok(())
    }

    pub(super) fn encode(self, network: &Network, tables_sha256: Fingerprint) -> Result<Vec<u8>> {
        self.check(network)?;
        let declaration_sha256 = fingerprint(&json!([tables_sha256, self]))?;
        serde_json::to_vec_pretty(&Declaration {
            schema_version: Version::V1,
            tables_sha256,
            review: self,
            declaration_sha256,
        })
        .map_err(Problem::internal)
    }
}

/// Project only the typed pressure decisions. In particular the reviewer's free
/// text, other applied values and the nomination must never leave the server.
pub(super) fn stored(metadata: Option<&str>) -> Result<Option<Review>> {
    let Some(metadata) = metadata else {
        return Ok(None);
    };
    let data: Value = serde_json::from_str(metadata).map_err(Problem::internal)?;
    let Some(applied) = data["applied"].as_array() else {
        return Ok(None);
    };
    let Some(item) = applied
        .iter()
        .find(|row| row["field"] == FIELD && row["object"] == "network")
    else {
        return Ok(None);
    };
    if data["format"] == "tables" && item["source"] == EXTERNAL {
        let declaration: Declaration =
            serde_json::from_value(item["value"].clone()).map_err(Problem::internal)?;
        return Ok(Some(declaration.review));
    }
    if data["format"] != "gaslib" || item["source"] != "review" {
        return Ok(None);
    }
    let review: InletPressureReview =
        serde_json::from_value(item["value"].clone()).map_err(Problem::internal)?;
    let mut originals = BTreeMap::new();
    for row in applied
        .iter()
        .filter(|row| row["field"] == "pressureInMin" && row["source"] == "review")
    {
        let bound = &row["value"];
        let id = bound["object"]
            .as_str()
            .ok_or_else(|| Problem::internal("ouvrage absent"))?;
        if row["object"] != id || originals.insert(id, bound).is_some() {
            return Err(Problem::internal("borne de revue incohérente"));
        }
    }
    let mut decisions = Vec::new();
    for decision in review.decisions {
        let bound = originals
            .remove(decision.object.as_str())
            .ok_or_else(|| Problem::internal("borne de revue absente"))?;
        let (interpretation, minimum_pa_abs) = match decision.interpretation {
            InletPressureInterpretation::ZeroGauge => {
                (Interpretation::ZeroGauge, review.atmosphere_pa_abs)
            }
            InletPressureInterpretation::CorrectedAbsolute { minimum_pa_abs } => {
                (Interpretation::CorrectedAbsolute, minimum_pa_abs)
            }
        };
        if bound["decision"] != json!(decision) || bound["minimum_pa_abs"] != json!(minimum_pa_abs)
        {
            return Err(Problem::internal("décision de revue incohérente"));
        }
        decisions.push(Decision {
            object: decision.object,
            original_value: serde_json::from_value(bound["original_value"].clone())
                .map_err(Problem::internal)?,
            original_unit: serde_json::from_value(bound["original_unit"].clone())
                .map_err(Problem::internal)?,
            minimum_pa_abs,
            interpretation,
        });
    }
    if !originals.is_empty() {
        return Err(Problem::internal("borne sans décision"));
    }
    Ok(Some(Review {
        net_sha256: review.net_sha256,
        atmosphere_pa_abs: review.atmosphere_pa_abs,
        decisions,
    }))
}

/// Never replay a decision on Tables data. Only record a matching declaration.
pub(super) fn read(parts: &Parts, network: &Network) -> Result<Vec<AppliedValue>> {
    let Some(bytes) = parts.get(FILE) else {
        return Ok(vec![]);
    };
    let declaration: Declaration =
        serde_json::from_slice(bytes).map_err(|error| Problem::input(FILE, error.to_string()))?;
    let hashes: BTreeMap<_, _> = parts
        .iter()
        .filter(|(name, _)| *name != FILE && *name != "format")
        .map(|(name, data)| (name, Fingerprint::from_bytes(data)))
        .collect();
    if declaration.tables_sha256 != fingerprint(&hashes)?
        || declaration.declaration_sha256
            != fingerprint(&json!([declaration.tables_sha256, declaration.review]))?
    {
        return Err(Problem::input(
            FILE,
            "empreinte des tables ou de la déclaration incohérente",
        ));
    }
    declaration.review.check(network)?;
    Ok(vec![AppliedValue {
        object: "network".into(),
        field: FIELD.into(),
        source: EXTERNAL,
        value: serde_json::to_value(declaration).map_err(Problem::internal)?,
    }])
}
