//! Réseau hydraulique v2. Les données de topologie sont distinctes des commandes de simulation.

mod compression;
pub mod regulation;
mod station;
mod validate;

pub use compression::*;
pub use regulation::{CvSizing, RegulationControl, RegulatorLossData};
pub use station::{
    EnvelopePoint, SimplifiedModel, SimplifiedStation, StationBypassDirection, StationControl,
    StationService, StationSetpoint,
};
pub use validate::NetworkError;

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::units::{Length, MassFlow, NormalVolumeFlow, Pressure, Temperature};

/// Intervalle technique dont les bornes peuvent être déclarées indépendamment.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(bound(deserialize = "T: Deserialize<'de>"))]
pub struct Bounds<T> {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min: Option<T>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max: Option<T>,
}

impl<T> Default for Bounds<T> {
    fn default() -> Self {
        Self {
            min: None,
            max: None,
        }
    }
}

impl<T> Bounds<T> {
    pub fn is_empty(&self) -> bool {
        self.min.is_none() && self.max.is_none()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NodeKind {
    Entry,
    Exit,
    Interior,
}

/// Coordonnées géographiques en degrés, ordre longitude puis latitude.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Coordinates {
    pub longitude_deg: f64,
    pub latitude_deg: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Node {
    pub id: String,
    pub kind: NodeKind,
    pub elevation_m: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub coordinates: Option<Coordinates>,
    #[serde(default, skip_serializing_if = "Bounds::is_empty")]
    pub pressure_bounds_pa_abs: Bounds<Pressure>,
    #[serde(default, skip_serializing_if = "Bounds::is_empty")]
    pub mass_flow_bounds_kg_s: Bounds<MassFlow>,
}

/// Propriétés du gaz d'une entrée. Les pseudo-critiques ne codent aucune composition implicite.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct GasSource {
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub mole_fractions: BTreeMap<String, f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub temperature_k: Option<Temperature>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub normal_density_kg_m3: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub molar_mass_kg_mol: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pseudocritical_pressure_pa_abs: Option<Pressure>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pseudocritical_temperature_k: Option<Temperature>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub calorific_value_j_m3: Option<f64>,
    /// Coefficients A, B, C selon la convention polynomiale de la source GasLib.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub heat_capacity_coefficients: Option<[f64; 3]>,
}

/// Identité et orientation communes à tout élément.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Link {
    pub id: String,
    pub from: String,
    pub to: String,
    #[serde(default, skip_serializing_if = "Bounds::is_empty")]
    pub mass_flow_bounds_kg_s: Bounds<MassFlow>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "model", rename_all = "snake_case")]
pub enum Resistance {
    Drag { zeta: f64, diameter_m: Length },
    FixedLoss { pressure_loss_pa: f64 },
}

/// Données d'une extrémité de station ou de régulateur, lorsque déclarées.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct TerminalLoss {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub diameter_m: Option<Length>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub drag_factor: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pressure_loss_pa: Option<f64>,
}

impl TerminalLoss {
    pub fn is_empty(&self) -> bool {
        self.diameter_m.is_none() && self.drag_factor.is_none() && self.pressure_loss_pa.is_none()
    }
}

/// Limites de pression et pertes aux bornes d'un organe actif.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ActiveLimits {
    #[serde(default, skip_serializing_if = "TerminalLoss::is_empty")]
    pub inlet_loss: TerminalLoss,
    #[serde(default, skip_serializing_if = "TerminalLoss::is_empty")]
    pub outlet_loss: TerminalLoss,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub inlet_min_pressure_pa_abs: Option<Pressure>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub outlet_max_pressure_pa_abs: Option<Pressure>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub internal_bypass_required: Option<bool>,
}

/// L'élément ne contient que les paramètres propres à son comportement.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Element {
    Pipe {
        #[serde(flatten)]
        link: Link,
        length_m: Length,
        diameter_m: Length,
        roughness_m: Length,
        #[serde(skip_serializing_if = "Option::is_none")]
        pressure_max_pa_abs: Option<Pressure>,
        #[serde(skip_serializing_if = "Option::is_none")]
        heat_transfer_w_m2_k: Option<f64>,
    },
    ShortPipe {
        #[serde(flatten)]
        link: Link,
    },
    Valve {
        #[serde(flatten)]
        link: Link,
        #[serde(skip_serializing_if = "Option::is_none")]
        max_differential_pa: Option<f64>,
    },
    CheckValve {
        #[serde(flatten)]
        link: Link,
    },
    Resistor {
        #[serde(flatten)]
        link: Link,
        resistance: Resistance,
    },
    Regulator {
        #[serde(default, skip_serializing_if = "RegulatorLossData::is_empty")]
        open_loss: RegulatorLossData,
        #[serde(flatten)]
        link: Link,
        #[serde(default)]
        limits: ActiveLimits,
        #[serde(default, skip_serializing_if = "Bounds::is_empty")]
        differential_bounds_pa: Bounds<f64>,
        /// GasLib local (non-remote) regulator outlet setpoint, absolute Pa.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pressure_set_pa_abs: Option<Pressure>,
        #[serde(skip_serializing_if = "Option::is_none")]
        gas_preheater_existing: Option<bool>,
    },
    CvValve {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        sizing: Option<CvSizing>,
        #[serde(flatten)]
        link: Link,
        cv: f64,
    },
    CompressorStation {
        #[serde(flatten)]
        link: Link,
        #[serde(default)]
        limits: ActiveLimits,
        #[serde(skip_serializing_if = "Option::is_none")]
        fuel_gas_node: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        gas_cooler_existing: Option<bool>,
        #[serde(skip_serializing_if = "Option::is_none")]
        equipment: Option<StationEquipment>,
    },
}

impl Element {
    pub fn link(&self) -> &Link {
        match self {
            Self::Pipe { link, .. }
            | Self::ShortPipe { link }
            | Self::Valve { link, .. }
            | Self::CheckValve { link }
            | Self::Resistor { link, .. }
            | Self::Regulator { link, .. }
            | Self::CvValve { link, .. }
            | Self::CompressorStation { link, .. } => link,
        }
    }

    pub fn link_mut(&mut self) -> &mut Link {
        match self {
            Self::Pipe { link, .. }
            | Self::ShortPipe { link }
            | Self::Valve { link, .. }
            | Self::CheckValve { link }
            | Self::Resistor { link, .. }
            | Self::Regulator { link, .. }
            | Self::CvValve { link, .. }
            | Self::CompressorStation { link, .. } => link,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Network {
    pub nodes: Vec<Node>,
    #[serde(rename = "edges", alias = "elements")]
    pub elements: Vec<Element>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub gas_sources: BTreeMap<String, GasSource>,
}

/// Conditions imposées explicitement. Les bornes d'une nomination sont des données séparées.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SimulationConditions {
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub bypass_directions: BTreeMap<String, StationBypassDirection>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub stations: BTreeMap<String, StationControl>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub regulation: BTreeMap<String, RegulationControl>,
    #[serde(default)]
    pub pressure_pa_abs: BTreeMap<String, Pressure>,
    #[serde(default)]
    pub mass_injection_kg_s: BTreeMap<String, MassFlow>,
    /// Nominated normal volume injections at exits, positive for reverse injection.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub normal_volume_flow: BTreeMap<String, NormalVolumeFlow>,
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub closed_elements: BTreeSet<String>,
}
