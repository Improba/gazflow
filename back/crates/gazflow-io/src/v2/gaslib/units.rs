use gazflow_core::units::{
    Length, Pressure, ReferenceConditions, Temperature as AbsoluteTemperature,
};

use crate::v2::ImportError;

use super::xml::Tag;

#[derive(Clone, Copy)]
pub(super) enum Quantity {
    Distance,
    Pressure,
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
    let unit = tag.attr("unit");
    use Quantity::*;
    // GasLib PhysicalValues.xsd and Data 2017, 2(4), 40 §2.2. SI prefixes per BIPM SI Brochure.
    let converted = match (kind, unit) {
        (Distance, Some("m")) => value,
        (Distance, Some("mm")) => value * 1e-3,
        (Distance, Some("cm")) => value * 1e-2,
        (Distance, Some("km")) => value * 1e3,
        (Pressure | PressureDifference, Some("bar")) => value * 1e5,
        (Pressure | PressureDifference, Some("Pa")) => value,
        (Pressure | PressureDifference, Some("kPa")) => value * 1e3,
        (Pressure | PressureDifference, Some("MPa")) => value * 1e6,
        (Pressure, Some("barg")) => {
            value * 1e5 + ReferenceConditions::default().pressure_pa.pascals()
        }
        (Temperature, Some("K")) => value,
        (Temperature, Some("Celsius")) => AbsoluteTemperature::from_celsius(value)
            .map_err(|error| ImportError::new(object, field, error.to_string()))?
            .kelvin(),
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
        (Volume, Some("m_cube")) => value,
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

pub(super) fn pressure(object: &str, field: &str, value: f64) -> Result<Pressure, ImportError> {
    Pressure::from_pascals(value)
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
