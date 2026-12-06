use std::collections::BTreeMap;

use gazflow_core::{
    network::{Bounds, Network},
    units::MassFlow,
};
use serde::{Deserialize, Serialize};

use crate::v2::ImportError;

use super::{units::number, xml::Tag};

/// Débit ou puissance conservé dans l'unité déclarée par GasLib.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct DeclaredFlow {
    pub value: f64,
    pub unit: FlowUnit,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum FlowUnit {
    #[serde(rename = "m_cube_per_s")]
    CubicMetresPerSecond,
    #[serde(rename = "m_cube_per_hour")]
    CubicMetresPerHour,
    #[serde(rename = "1000m_cube_per_hour")]
    ThousandCubicMetresPerHour,
    #[serde(rename = "kg_per_s")]
    KilogramsPerSecond,
    #[serde(rename = "kg_per_hour")]
    KilogramsPerHour,
    #[serde(rename = "W")]
    Watts,
    #[serde(rename = "mW")]
    Milliwatts,
    #[serde(rename = "kW")]
    Kilowatts,
    #[serde(rename = "MW")]
    Megawatts,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Dimension {
    Volume,
    Mass,
    Power,
}

/// Surcharges par ID et densité de repli quand le fichier ne donne pas une valeur locale.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct FlowDensities {
    pub common_kg_m3: Option<f64>,
    pub by_id_kg_m3: BTreeMap<String, f64>,
}

impl DeclaredFlow {
    pub(super) fn from_tag(
        id: &str,
        field: &str,
        tag: &Tag,
        default_unit: FlowUnit,
    ) -> Result<Self, ImportError> {
        // Scenario.xsd and framework:flowType use different declared defaults.
        let unit = match tag.attr("unit") {
            None => default_unit,
            Some(raw_unit) => match raw_unit {
                "m_cube_per_s" | "m_cube_per_second" => FlowUnit::CubicMetresPerSecond,
                "m_cube_per_hour" => FlowUnit::CubicMetresPerHour,
                "1000m_cube_per_hour" => FlowUnit::ThousandCubicMetresPerHour,
                "kg_per_s" | "kg_per_second" => FlowUnit::KilogramsPerSecond,
                "kg_per_hour" => FlowUnit::KilogramsPerHour,
                "W" => FlowUnit::Watts,
                "mW" => FlowUnit::Milliwatts,
                "kW" => FlowUnit::Kilowatts,
                "MW" => FlowUnit::Megawatts,
                _ => {
                    return Err(ImportError::new(
                        id,
                        field,
                        format!("unknown flow unit {raw_unit:?}"),
                    ));
                }
            },
        };
        let value = number(id, field, tag.required_attr(id, "value")?)?;
        let flow = Self { value, unit };
        if flow.canonical().0
            != (Self {
                value,
                unit: default_unit,
            })
            .canonical()
            .0
        {
            return Err(ImportError::new(
                id,
                field,
                "unit belongs to a different physical quantity",
            ));
        }
        Ok(flow)
    }

    fn canonical(self) -> (Dimension, f64) {
        use Dimension::*;
        use FlowUnit::*;
        match self.unit {
            CubicMetresPerSecond => (Volume, self.value),
            CubicMetresPerHour => (Volume, self.value / 3600.0),
            ThousandCubicMetresPerHour => (Volume, self.value / 3.6),
            KilogramsPerSecond => (Mass, self.value),
            KilogramsPerHour => (Mass, self.value / 3600.0),
            Watts => (Power, self.value),
            Milliwatts => (Power, self.value * 1e-3),
            Kilowatts => (Power, self.value * 1e3),
            Megawatts => (Power, self.value * 1e6),
        }
    }

    pub(super) fn equivalent(self, other: Self) -> bool {
        self.canonical() == other.canonical()
    }

    pub(super) fn normal_m3_s(self) -> Option<f64> {
        let (dimension, value) = self.canonical();
        (dimension == Dimension::Volume).then_some(value)
    }

    pub(super) fn to_mass_flow(
        self,
        id: &str,
        field: &str,
        direction: f64,
        density: &DensityContext<'_>,
    ) -> Result<MassFlow, ImportError> {
        let (dimension, value) = self.canonical();
        let kg_s = match dimension {
            Dimension::Mass => value,
            Dimension::Volume => value * density.required(id, field)?,
            Dimension::Power => {
                return Err(ImportError::new(
                    id,
                    field,
                    "power requires explicit energy-to-mass conversion",
                ));
            }
        };
        MassFlow::from_kg_per_second(direction * kg_s)
            .map_err(|error| ImportError::new(id, field, error.to_string()))
    }
}

pub(super) fn check_bounds(
    id: &str,
    field: &str,
    bounds: Bounds<DeclaredFlow>,
) -> Result<(), ImportError> {
    if let (Some(min), Some(max)) = (bounds.min, bounds.max) {
        let (min_dimension, min) = min.canonical();
        let (max_dimension, max) = max.canonical();
        if min_dimension != max_dimension {
            return Err(ImportError::new(
                id,
                field,
                "bounds use different physical quantities",
            ));
        }
        if min > max {
            return Err(ImportError::new(id, field, "minimum exceeds maximum"));
        }
    }
    Ok(())
}

pub(super) struct DensityContext<'a> {
    supplied: &'a FlowDensities,
    network: &'a Network,
    nomination: BTreeMap<&'a str, f64>,
    common_from_sources: Option<f64>,
}

impl<'a> DensityContext<'a> {
    pub fn new(network: &'a Network, supplied: &'a FlowDensities) -> Self {
        Self::with_nomination(network, supplied, BTreeMap::new())
    }

    pub fn with_nomination(
        network: &'a Network,
        supplied: &'a FlowDensities,
        nomination: BTreeMap<&'a str, f64>,
    ) -> Self {
        let mut sources = network
            .gas_sources
            .iter()
            .map(|(id, gas)| {
                nomination
                    .get(id.as_str())
                    .copied()
                    .or(gas.normal_density_kg_m3)
            })
            .chain(
                nomination
                    .iter()
                    .filter(|(id, _)| !network.gas_sources.contains_key(**id))
                    .map(|(_, rho)| Some(*rho)),
            );
        let common_from_sources = sources
            .next()
            .flatten()
            .filter(|density| sources.all(|other| other == Some(*density)));
        Self {
            supplied,
            network,
            nomination,
            common_from_sources,
        }
    }

    pub(super) fn optional(&self, id: &str, field: &str) -> Result<Option<f64>, ImportError> {
        let declared = self
            .supplied
            .by_id_kg_m3
            .get(id)
            .copied()
            .or_else(|| self.nomination.get(id).copied())
            .or_else(|| {
                self.network
                    .gas_sources
                    .get(id)
                    .and_then(|gas| gas.normal_density_kg_m3)
            })
            .or(self.supplied.common_kg_m3)
            .or(self.common_from_sources);
        match declared {
            Some(rho) if rho.is_finite() && rho > 0.0 => Ok(Some(rho)),
            Some(_) => Err(ImportError::new(
                id,
                field,
                "reference density must be finite and positive",
            )),
            None => Ok(None),
        }
    }

    fn required(&self, id: &str, field: &str) -> Result<f64, ImportError> {
        self.optional(id, field)?.ok_or_else(|| {
            ImportError::new(
                id,
                field,
                "reference density required for volumetric flow",
            )
        })
    }
}
