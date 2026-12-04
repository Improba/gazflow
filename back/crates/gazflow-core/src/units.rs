//! Grandeurs SI. La sérialisation des scalaires emploie la valeur dans l'unité interne.
use serde::{Deserialize, Serialize};
use thiserror::Error;

// BIPM, SI Brochure (9th ed.), table 8: 1 bar = 10^5 Pa.
const PASCALS_PER_BAR: f64 = 100_000.0;
// BIPM, SI Brochure §2.3.1: t/°C = T/K - 273.15.
const CELSIUS_OFFSET_K: f64 = 273.15;

#[derive(Clone, Copy, Debug, Error, PartialEq)]
#[error("{quantity}: invalid SI value {value}")]
pub struct UnitError {
    pub quantity: &'static str,
    pub value: f64,
}

macro_rules! quantity {
    ($(#[$doc:meta])* $name:ident, $new:ident, $get:ident, $valid:expr) => {
        $(#[$doc])*
        #[derive(Clone, Copy, Debug, PartialEq, PartialOrd, Serialize)]
        #[serde(transparent)]
        pub struct $name(f64);

        impl $name {
            pub fn $new(value: f64) -> Result<Self, UnitError> {
                if value.is_finite() && ($valid)(value) {
                    Ok(Self(value))
                } else {
                    Err(UnitError { quantity: stringify!($name), value })
                }
            }

            pub fn $get(self) -> f64 { self.0 }
        }

        impl<'de> Deserialize<'de> for $name {
            fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
                Self::$new(f64::deserialize(d)?).map_err(serde::de::Error::custom)
            }
        }
    };
}

quantity!(/// Absolute pressure in Pa.
    Pressure, from_pascals, pascals, |v| v > 0.0);
quantity!(/// Signed mass flow in kg/s, positive in the element's orientation.
    MassFlow, from_kg_per_second, kg_per_second, |_| true);
quantity!(/// Absolute temperature in kelvin.
    Temperature, from_kelvin, kelvin, |v| v > 0.0);
quantity!(/// Nonnegative distance in metres. Element validation checks geometry-specific bounds.
    Length, from_metres, metres, |v| v >= 0.0);

impl Pressure {
    pub fn from_bar_abs(bar_abs: f64) -> Result<Self, UnitError> {
        Self::from_pascals(bar_abs * PASCALS_PER_BAR)
    }
    pub fn bar_abs(self) -> f64 {
        self.0 / PASCALS_PER_BAR
    }
    pub fn from_bar_gauge(bar_gauge: f64, atmosphere: Self) -> Result<Self, UnitError> {
        Self::from_pascals(bar_gauge * PASCALS_PER_BAR + atmosphere.0)
    }
    pub fn bar_gauge(self, atmosphere: Self) -> f64 {
        (self.0 - atmosphere.0) / PASCALS_PER_BAR
    }
}

impl Temperature {
    pub fn from_celsius(degrees: f64) -> Result<Self, UnitError> {
        Self::from_kelvin(degrees + CELSIUS_OFFSET_K)
    }
    pub fn celsius(self) -> f64 {
        self.0 - CELSIUS_OFFSET_K
    }
}

impl Length {
    pub fn from_kilometres(km: f64) -> Result<Self, UnitError> {
        Self::from_metres(km * 1000.0)
    }
    pub fn kilometres(self) -> f64 {
        self.0 / 1000.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ReferenceConditions {
    pub temperature_k: Temperature,
    pub pressure_pa: Pressure,
}

impl Default for ReferenceConditions {
    fn default() -> Self {
        // GazFlow plan §3.2, named normal conditions: 0 °C and 101325 Pa.
        Self {
            temperature_k: Temperature(CELSIUS_OFFSET_K),
            pressure_pa: Pressure(101_325.0),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct NormalVolumeFlow {
    #[serde(deserialize_with = "finite_volume")]
    value: f64,
    reference: ReferenceConditions,
}

fn finite_volume<'de, D: serde::Deserializer<'de>>(d: D) -> Result<f64, D::Error> {
    let v = f64::deserialize(d)?;
    if v.is_finite() {
        Ok(v)
    } else {
        Err(serde::de::Error::custom("non-finite volume flow"))
    }
}

impl NormalVolumeFlow {
    pub fn from_cubic_metres_per_second(
        value: f64,
        reference: ReferenceConditions,
    ) -> Result<Self, UnitError> {
        if !value.is_finite() {
            return Err(UnitError {
                quantity: "NormalVolumeFlow",
                value,
            });
        }
        Ok(Self { value, reference })
    }
    pub fn from_cubic_metres_per_hour(
        value: f64,
        reference: ReferenceConditions,
    ) -> Result<Self, UnitError> {
        Self::from_cubic_metres_per_second(value / 3600.0, reference)
    }
    pub fn cubic_metres_per_second(self) -> f64 {
        self.value
    }
    pub fn cubic_metres_per_hour(self) -> f64 {
        self.value * 3600.0
    }
    pub fn reference(self) -> ReferenceConditions {
        self.reference
    }
}
