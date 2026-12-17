use std::collections::BTreeMap;

use gazflow_core::{result::Fingerprint, units::Pressure};
use serde::{Deserialize, Serialize};

use super::{ReadOptions, units::number, xml::Tag};
use crate::v2::ImportError;

const FIELD: &str = "pressureInMin";

/// Version of the portable review for explicitly zero inlet pressure limits.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum ReviewVersion {
    #[serde(rename = "gazflow-gaslib-inlet-pressure-review/v1")]
    V1,
}

/// Decisions made against the exact original UTF-8 topology and reference pressure.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct InletPressureReview {
    pub schema_version: ReviewVersion,
    pub net_sha256: Fingerprint,
    pub atmosphere_pa_abs: Pressure,
    pub decisions: Vec<InletPressureDecision>,
}

/// One source-backed interpretation of an explicitly zero bar limit.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct InletPressureDecision {
    pub object: String,
    pub source: String,
    pub interpretation: InletPressureInterpretation,
}

/// The reviewer can interpret the original zero as gauge or supply a declared lower limit.
#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum InletPressureInterpretation {
    ZeroGauge,
    CorrectedAbsolute { minimum_pa_abs: Pressure },
}

/// Trace of an applied review. The original XML unit and lexical value remain visible.
#[derive(Debug, Serialize)]
pub struct ReviewedInletPressure {
    pub object: String,
    pub original_value: String,
    pub original_unit: &'static str,
    pub minimum_pa_abs: Pressure,
    pub decision: InletPressureDecision,
}

pub(super) fn resolved(
    net: &str,
    root: &Tag,
    options: ReadOptions,
    review: &InletPressureReview,
) -> Result<Vec<ReviewedInletPressure>, ImportError> {
    if review.net_sha256 != Fingerprint::from_bytes(net.as_bytes())
        || review.atmosphere_pa_abs != options.gauge_atmosphere
    {
        return Err(ImportError::new(
            "network",
            "inlet_pressure_review",
            "l’empreinte de la topologie ou la pression atmosphérique diffère de la revue",
        ));
    }
    let mut decisions = BTreeMap::new();
    for decision in &review.decisions {
        if decisions
            .insert(decision.object.as_str(), decision)
            .is_some()
        {
            return Err(ImportError::new(
                &decision.object,
                FIELD,
                "décision en double",
            ));
        }
    }
    let mut applied = Vec::new();
    for tag in &root.required_child("network", "connections")?.children {
        if !matches!(tag.name.as_str(), "controlValve" | "compressorStation") {
            continue;
        }
        let id = tag.required_attr(&tag.name, "id")?;
        let Some(bound) = tag.child(id, FIELD)? else {
            continue;
        };
        let raw = bound.required_attr(id, "value")?;
        if bound.attr("unit") != Some("bar") || number(id, FIELD, raw)? != 0.0 {
            continue;
        }
        let decision = decisions.remove(id).ok_or_else(|| {
            ImportError::new(
                id,
                FIELD,
                "décision requise pour le minimum d’entrée déclaré à 0 bar",
            )
        })?;
        if decision.source.trim().is_empty()
            || decision.source.chars().count() > 512
            || decision.source.chars().any(char::is_control)
        {
            return Err(ImportError::new(
                id,
                FIELD,
                "source de la décision requise, sur 512 caractères au plus",
            ));
        }
        let minimum = match decision.interpretation {
            InletPressureInterpretation::ZeroGauge => options.gauge_atmosphere,
            InletPressureInterpretation::CorrectedAbsolute { minimum_pa_abs } => minimum_pa_abs,
        };
        if minimum.pascals() < options.gauge_atmosphere.pascals() {
            return Err(ImportError::new(
                id,
                FIELD,
                "le minimum corrigé doit être au moins égal à 0 barg",
            ));
        }
        applied.push(ReviewedInletPressure {
            object: id.into(),
            original_value: raw.into(),
            original_unit: "bar",
            minimum_pa_abs: minimum,
            decision: decision.clone(),
        });
    }
    if let Some((id, _)) = decisions.first_key_value() {
        return Err(ImportError::new(
            id,
            FIELD,
            "cet ouvrage ne déclare pas de minimum d’entrée à 0 bar",
        ));
    }
    if applied.is_empty() {
        return Err(ImportError::new(
            "network",
            "inlet_pressure_review",
            "aucune borne à zéro à examiner",
        ));
    }
    Ok(applied)
}
