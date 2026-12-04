use gazflow_core::units::{
    Length, Pressure as AbsolutePressure, Temperature as AbsoluteTemperature,
};

use crate::v2::ImportError;

use super::xml::Tag;

#[derive(Clone, Copy)]
pub(super) enum Quantity {
    Distance,
    Pressure(AbsolutePressure),
    PressureDifference,
    Temperature,
    Density,
    MolarMass,
    CalorificValue,
    HeatTransfer,
    Speed,
    Head,
    Torque,
    Volume,
    Power,
    InletFlow,
    Ratio,
}

pub(super) fn number(object: &str, field: &str, raw: &str) -> Result<f64, ImportError> {
    match raw.parse::<f64>() {
        Ok(value) if value.is_finite() => Ok(value),
        _ => Err(ImportError::new(
            object,
            field,
            format!("invalid finite number {raw:?}"),
        )),
    }
}

pub(super) fn amount(
    object: &str,
    field: &str,
    tag: &Tag,
    kind: Quantity,
) -> Result<f64, ImportError> {
    let value = number(object, field, tag.required_attr(object, "value")?)?;
    use Quantity::*;
    // Omitted units use the defaults of PhysicalValues.xsd and CompressorStations.xsd.
    let unit = tag.attr("unit").or(match kind {
        Distance => Some("m"),
        Pressure(_) => Some("barg"),
        PressureDifference => Some("bar"),
        Temperature => Some("K"),
        Density => Some("kg_per_m_cube"),
        MolarMass => Some("kg_per_kmol"),
        CalorificValue => Some("MJ_per_m_cube"),
        HeatTransfer => Some("W_per_m_square_per_K"),
        Speed => Some("per_min"),
        Head => Some("kJ_per_kg"),
        Torque => Some("kNm"),
        Volume => Some("m_cube"),
        Power => Some("kW"),
        InletFlow => Some("m_cube_per_s"),
        Ratio => None,
    });
    // Data 2017, 2(4), 40 §2.2 and the BIPM SI Brochure for SI prefixes.
    let converted = match (kind, unit) {
        (Distance, Some("m")) => value,
        (Distance, Some("mm")) => value * 1e-3,
        (Distance, Some("cm")) => value * 1e-2,
        (Distance, Some("km")) => value * 1e3,
        (Pressure(_) | PressureDifference, Some("bar")) => value * 1e5,
        (Pressure(_) | PressureDifference, Some("Pa")) => value,
        (Pressure(atmosphere), Some("barg")) => AbsolutePressure::from_bar_gauge(value, atmosphere)
            .map_err(|error| ImportError::new(object, field, error.to_string()))?
            .pascals(),
        (Temperature, Some("K")) => value,
        (Temperature, Some("Celsius")) => AbsoluteTemperature::from_celsius(value)
            .map_err(|error| ImportError::new(object, field, error.to_string()))?
            .kelvin(),
        // NIST SP 811, appendix B.8, degree Fahrenheit to degree Celsius.
        (Temperature, Some("Fahrenheit")) => {
            AbsoluteTemperature::from_celsius((value - 32.0) / 1.8)
                .map_err(|error| ImportError::new(object, field, error.to_string()))?
                .kelvin()
        }
        (Density, Some("kg_per_m_cube")) => value,
        (MolarMass, Some("kg_per_kmol")) => value / 1e3,
        (MolarMass, Some("kg_per_mol")) => value,
        (CalorificValue, Some("MJ_per_m_cube")) => value * 1e6,
        (CalorificValue, Some("kWh_per_m_cube")) => value * 3.6e6,
        (HeatTransfer, Some("W_per_m_square_per_K")) => value,
        (Speed, Some("per_min")) => value / 60.0,
        (Speed, Some("per_s")) => value,
        (Head, Some("kJ_per_kg")) => value * 1e3,
        (Head, Some("J_per_kg")) => value,
        (Torque, Some("kNm")) => value * 1e3,
        (Torque, Some("Nm")) => value,
        (Volume, Some("mm_cube")) => value * 1e-9,
        (Volume, Some("cm_cube")) => value * 1e-6,
        (Volume, Some("m_cube")) => value,
        (Volume, Some("km_cube")) => value * 1e9,
        (Power, Some("mW")) => value * 1e-3,
        (Power, Some("W")) => value,
        (Power, Some("kW")) => value * 1e3,
        (Power, Some("MW")) => value * 1e6,
        (InletFlow, Some("m_cube_per_s")) => value,
        (InletFlow, Some("m_cube_per_hour")) => value / 3600.0,
        (Ratio, None | Some("1" | "dimensionless")) => value,
        _ => {
            return Err(ImportError::new(
                object,
                field,
                format!("unknown or missing unit {unit:?}"),
            ));
        }
    };
    if !converted.is_finite() {
        return Err(ImportError::new(
            object,
            field,
            "non-finite converted value",
        ));
    }
    Ok(converted)
}

pub(super) fn optional(
    object: &str,
    tag: &Tag,
    field: &str,
    kind: Quantity,
) -> Result<Option<f64>, ImportError> {
    tag.child(object, field)?
        .map(|value| amount(object, field, value, kind))
        .transpose()
}

pub(super) fn required(
    object: &str,
    tag: &Tag,
    field: &str,
    kind: Quantity,
) -> Result<f64, ImportError> {
    amount(object, field, tag.required_child(object, field)?, kind)
}

pub(super) fn length(object: &str, field: &str, value: f64) -> Result<Length, ImportError> {
    Length::from_metres(value).map_err(|error| ImportError::new(object, field, error.to_string()))
}

pub(super) fn pressure(
    object: &str,
    field: &str,
    value: f64,
) -> Result<AbsolutePressure, ImportError> {
    AbsolutePressure::from_pascals(value)
        .map_err(|error| ImportError::new(object, field, error.to_string()))
}

pub(super) fn temperature(
    object: &str,
    field: &str,
    value: f64,
) -> Result<AbsoluteTemperature, ImportError> {
    AbsoluteTemperature::from_kelvin(value)
        .map_err(|error| ImportError::new(object, field, error.to_string()))
}
