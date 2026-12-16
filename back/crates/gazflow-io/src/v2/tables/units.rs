//! Grandeurs et unités acceptées dans les en-têtes `nom[unité]` des tables.
//!
//! Chaque grandeur nomme ses unités ; toute autre unité est refusée. Les facteurs sont exacts
//! (préfixes SI, 1 bar = 10^5 Pa, 1 kWh = 3,6 MJ, 1 t/h = 1/3,6 kg/s).

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Quantity {
    Length,
    /// Diamètre de dimensionnement, conservé en millimètres comme dans le noyau.
    DiameterMm,
    Pressure,
    PressureDifference,
    MassFlow,
    /// Débit volumique aux conditions normales du noyau, converti en Nm3/s.
    NormalVolumeFlow,
    InletVolumeFlow,
    Power,
    Temperature,
    Density,
    MolarMass,
    CalorificValue,
    HeatTransfer,
    Speed,
    SpecificEnergy,
    Torque,
    Volume,
    Angle,
    Cv,
    Droop,
    QuadraticLoss,
    Ratio,
}

impl Quantity {
    /// Table (unité, facteur multiplicatif vers l'unité SI interne).
    fn table(self) -> &'static [(&'static str, f64)] {
        match self {
            Self::Length => &[("m", 1.0), ("mm", 1e-3), ("km", 1e3)],
            Self::DiameterMm => &[("mm", 1.0), ("m", 1e3)],
            Self::Pressure | Self::PressureDifference => {
                &[("Pa", 1.0), ("kPa", 1e3), ("MPa", 1e6), ("bar", 1e5)]
            }
            Self::MassFlow => &[("kg/s", 1.0), ("kg/h", 1.0 / 3600.0), ("t/h", 1.0 / 3.6)],
            Self::NormalVolumeFlow => &[("Nm3/s", 1.0), ("Nm3/h", 1.0 / 3600.0), ("kNm3/h", 1e3 / 3600.0)],
            Self::InletVolumeFlow => &[("m3/s", 1.0), ("m3/h", 1.0 / 3600.0)],
            Self::Power => &[("W", 1.0), ("kW", 1e3), ("MW", 1e6)],
            Self::Density => &[("kg/m3", 1.0)],
            Self::MolarMass => &[("kg/mol", 1.0), ("g/mol", 1e-3), ("kg/kmol", 1e-3)],
            Self::CalorificValue => &[("J/m3", 1.0), ("MJ/m3", 1e6), ("kWh/m3", 3.6e6)],
            Self::HeatTransfer => &[("W/m2/K", 1.0)],
            Self::Speed => &[("1/s", 1.0), ("1/min", 1.0 / 60.0)],
            Self::SpecificEnergy => &[("J/kg", 1.0), ("kJ/kg", 1e3), ("MJ/kg", 1e6)],
            Self::Torque => &[("Nm", 1.0), ("kNm", 1e3)],
            Self::Volume => &[("m3", 1.0)],
            Self::Angle => &[("deg", 1.0)],
            Self::Cv => &[("Cv", 1.0)],
            Self::Droop => &[("Pa/(kg/s)", 1.0)],
            Self::QuadraticLoss => &[("Pa/(kg/s)^2", 1.0)],
            Self::Ratio => &[("1", 1.0)],
            Self::Temperature => &[("K", 1.0), ("C", 1.0)],
        }
    }

    pub fn accepted(self) -> String {
        self.table()
            .iter()
            .map(|(u, _)| *u)
            .collect::<Vec<_>>()
            .join(", ")
    }

    /// Convertit `value` exprimée en `unit`. Le message commence par « unité » si l'unité est en cause.
    pub fn to_si(self, unit: &str, value: f64) -> Result<f64, String> {
        if matches!(self, Self::Pressure | Self::PressureDifference) && unit == "barg" {
            return Err("unité barg refusée : les pressions sont absolues (convertir avec la pression atmosphérique du site)".into());
        }
        let Some((_, factor)) = self.table().iter().find(|(u, _)| *u == unit) else {
            return Err(format!(
                "unité {unit:?} inconnue pour cette grandeur, acceptées : {}",
                self.accepted()
            ));
        };
        let converted = match (self, unit) {
            (Self::Temperature, "C") => value + 273.15,
            _ => value * factor,
        };
        if converted.is_finite() {
            Ok(converted)
        } else {
            Err("valeur non finie après conversion".into())
        }
    }
}
