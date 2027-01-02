//! Shaft-power limits and energy/fuel balances for compressor drives.

use thiserror::Error;

use crate::gas::calorific::{CombustionTemperature, MeteringTemperature, calculate};
use crate::gas::composition::Composition;
use crate::network::{Drive, DriveKind};
use crate::real::Real;
use crate::units::Temperature;

/// Invalid input or an unavailable physical convention for a drive.
#[derive(Clone, Copy, Debug, Error, PartialEq, Eq)]
pub enum DriveError {
    #[error("invalid drive field: {0}")]
    Parameter(&'static str),
    #[error("missing calibrated maximum shaft-power curve")]
    MissingPowerCurve,
    #[error("missing calibrated input-energy-rate curve")]
    MissingEnergyCurve,
    #[error("ambient temperature is required by the maximum-power curve")]
    MissingAmbientTemperature,
    #[error("the running drive requires an explicit energy convention")]
    MissingEnergyConvention,
    #[error("energy convention is incompatible with the installed drive type")]
    IncompatibleEnergyConvention,
    #[error("input energy rate is below the requested shaft power")]
    InputBelowShaftPower,
    #[error("a suction fuel withdrawal exceeds the inlet mass flow")]
    FuelExceedsInlet,
}

/// Electrical input data. Neither interpretation is selected by default.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ElectricalInput {
    /// A declaration that the catalogue energy-rate curve represents electrical input in kW.
    CatalogInputCurve,
    /// Declared shaft-to-input power ratio in `(0,1]`.
    Efficiency(f64),
}

/// Energy convention and gas recipe supplied by the operating case.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DriveEnergy<'a> {
    /// Gas taken from the network and evaluated on an ISO 6976 net mass basis.
    NetworkGas {
        /// Composition at the physical fuel takeoff.
        composition: &'a Composition,
        /// Combustion reference for the mass-based net calorific value.
        combustion_temperature: CombustionTemperature,
    },
    /// Gas taken from the network with an explicitly declared net mass calorific value.
    NetworkGasLhv {
        /// Net calorific value in J/kg of fuel at the takeoff.
        net_j_kg: f64,
    },
    /// Electric supply, without a network gas withdrawal.
    Electrical(ElectricalInput),
}

/// Operating state of one drive. A running drive can have nonzero idle consumption.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DriveOperation<R> {
    /// Drive stopped, with zero input power and fuel.
    Off,
    /// Running drive. Linked compressors on a common shaft must supply the
    /// aggregate shaft power at their common speed.
    Running {
        /// Required shaft power in W, summed over connected compressors.
        shaft_power_w: R,
        /// Rotational speed in revolutions per second, not angular radians per second.
        speed_per_s: R,
        /// Absolute ambient temperature for a temperature-dependent drive.
        ambient_temperature_k: Option<Temperature>,
    },
}

/// Evaluated power envelope and supplies of a single drive.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DrivePoint<R> {
    /// Requested mechanical power in W.
    pub shaft_power_w: R,
    /// Maximum mechanical power in W. A stopped drive has no running point.
    pub maximum_shaft_power_w: Option<R>,
    /// Available minus requested shaft power in W. Negative means outside the drive envelope.
    pub shaft_power_margin_w: Option<R>,
    /// Chemical or electrical input energy rate in W.
    pub input_power_w: R,
    /// Electric input power in W, zero for a gas-fired drive.
    pub electrical_input_w: R,
    /// Network fuel mass flow in kg/s, zero for an electric drive.
    pub mass_fuel_kg_s: R,
    /// Net mass calorific value in J/kg, when used.
    pub net_calorific_value_j_kg: Option<f64>,
}

#[derive(Clone, Copy, Debug)]
enum MaximumPower {
    Speed([f64; 3]),
    SpeedAndAmbient([f64; 9]),
}

/// Validated drive curves for an installed equipment ID.
///
/// Coefficients use the declared RPM, degree Celsius and kW basis.
#[derive(Clone, Debug)]
pub struct DriveLaw {
    id: String,
    kind: DriveKind,
    maximum_power: MaximumPower,
    energy_rate: Option<[f64; 3]>,
}

impl DriveLaw {
    /// Compatibility constructor for callers using the original catalogue name.
    pub fn from_gaslib(drive: &Drive) -> Result<Self, DriveError> {
        Self::from_catalogue(drive)
    }

    /// Loads the calibrated catalogue curves. Measurements alone do not
    /// define an interpolation or the units of any replacement curve.
    pub fn from_catalogue(drive: &Drive) -> Result<Self, DriveError> {
        if drive.id.trim().is_empty() {
            return Err(DriveError::Parameter("drive ID"));
        }
        let power = drive
            .max_power_coefficients
            .as_deref()
            .ok_or(DriveError::MissingPowerCurve)?;
        let maximum_power = match (drive.kind, power.len()) {
            (DriveKind::GasDrivenMotor | DriveKind::ElectricMotor, 3) => {
                MaximumPower::Speed(coefficients(power, "maximum power coefficients")?)
            }
            (DriveKind::GasTurbine | DriveKind::ElectricMotor, 9) => {
                MaximumPower::SpeedAndAmbient(coefficients(power, "maximum power coefficients")?)
            }
            _ => {
                return Err(DriveError::Parameter(
                    "maximum power coefficient count for drive type",
                ));
            }
        };
        let energy_rate = drive
            .energy_rate_coefficients
            .as_deref()
            .map(|coeffs| coefficients(coeffs, "energy-rate coefficients"))
            .transpose()?;
        Ok(Self {
            id: drive.id.clone(),
            kind: drive.kind,
            maximum_power,
            energy_rate,
        })
    }

    /// ID of this drive in the station catalogue.
    pub fn id(&self) -> &str {
        &self.id
    }

    /// Installed drive type.
    pub fn kind(&self) -> DriveKind {
        self.kind
    }

    /// The published upper mechanical-power curve, returned in W.
    pub fn maximum_shaft_power_w<R: Real>(
        &self,
        speed_per_s: R,
        ambient_temperature_k: Option<Temperature>,
    ) -> Result<R, DriveError> {
        positive(speed_per_s.value(), "rotational speed, revolutions/s")?;
        let rpm = R::from_f64(60.) * speed_per_s;
        let power_kw = match self.maximum_power {
            MaximumPower::Speed(power) => quadratic(power, rpm),
            MaximumPower::SpeedAndAmbient(power) => {
                let celsius = ambient_temperature_k
                    .ok_or(DriveError::MissingAmbientTemperature)?
                    .kelvin()
                    - 273.15;
                let t = R::from_f64(celsius);
                let [a, b, c, d, e, f, g, h, i] = power;
                // Column-first: each consecutive triple is a polynomial in RPM.
                (quadratic([g, h, i], rpm) * t + quadratic([d, e, f], rpm)) * t
                    + quadratic([a, b, c], rpm)
            }
        };
        let power_w = R::from_f64(1000.) * power_kw;
        nonnegative(power_w.value(), "maximum shaft power, W")?;
        Ok(power_w)
    }

    fn input_rate_w<R: Real>(&self, shaft_power_w: R) -> Result<R, DriveError> {
        let coeff = self.energy_rate.ok_or(DriveError::MissingEnergyCurve)?;
        Ok(R::from_f64(1000.) * quadratic(coeff, shaft_power_w / R::from_f64(1000.)))
    }

    /// Evaluates a point and returns its power margin. A closed or negative
    /// margin is available as a constraint instead of being clipped to a new operating point.
    pub fn evaluate<R: Real>(
        &self,
        operation: DriveOperation<R>,
        energy: Option<DriveEnergy<'_>>,
    ) -> Result<DrivePoint<R>, DriveError> {
        let zero = R::from_f64(0.);
        let DriveOperation::Running {
            shaft_power_w,
            speed_per_s,
            ambient_temperature_k,
        } = operation
        else {
            return Ok(DrivePoint {
                shaft_power_w: zero,
                maximum_shaft_power_w: None,
                shaft_power_margin_w: None,
                input_power_w: zero,
                electrical_input_w: zero,
                mass_fuel_kg_s: zero,
                net_calorific_value_j_kg: None,
            });
        };
        nonnegative(shaft_power_w.value(), "requested shaft power, W")?;
        let maximum = self.maximum_shaft_power_w(speed_per_s, ambient_temperature_k)?;
        let energy = energy.ok_or(DriveError::MissingEnergyConvention)?;
        let (input, electric, fuel, calorific) = match (self.kind, energy) {
            (DriveKind::GasTurbine | DriveKind::GasDrivenMotor, _) => {
                let lower = match energy {
                    DriveEnergy::NetworkGas {
                        composition,
                        combustion_temperature,
                    } => {
                        // The metering temperature affects volume quantities, not the mass value.
                        calculate(composition, combustion_temperature, MeteringTemperature::C0)
                            .net_j_kg
                    }
                    DriveEnergy::NetworkGasLhv { net_j_kg } => net_j_kg,
                    DriveEnergy::Electrical(_) => {
                        return Err(DriveError::IncompatibleEnergyConvention);
                    }
                };
                positive(lower, "net mass calorific value, J/kg")?;
                let input = self.input_rate_w(shaft_power_w)?;
                (input, zero, input / R::from_f64(lower), Some(lower))
            }
            (DriveKind::ElectricMotor, DriveEnergy::Electrical(convention)) => {
                let input = match convention {
                    ElectricalInput::CatalogInputCurve => self.input_rate_w(shaft_power_w)?,
                    ElectricalInput::Efficiency(eta) => {
                        if !(eta > 0. && eta <= 1.) {
                            return Err(DriveError::Parameter("electrical efficiency"));
                        }
                        shaft_power_w / R::from_f64(eta)
                    }
                };
                (input, input, zero, None)
            }
            _ => return Err(DriveError::IncompatibleEnergyConvention),
        };
        nonnegative(input.value(), "input energy rate, W")?;
        nonnegative(fuel.value(), "network fuel mass flow, kg/s")?;
        if input.value() < shaft_power_w.value() {
            return Err(DriveError::InputBelowShaftPower);
        }
        Ok(DrivePoint {
            shaft_power_w,
            maximum_shaft_power_w: Some(maximum),
            shaft_power_margin_w: Some(maximum - shaft_power_w),
            input_power_w: input,
            electrical_input_w: electric,
            mass_fuel_kg_s: fuel,
            net_calorific_value_j_kg: calorific,
        })
    }
}

/// Physical location of the gas withdrawal relative to the compressor station mass path.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GasWithdrawal {
    /// Fuel is taken from the station inlet stream before compression.
    Suction,
    /// Fuel comes through a separately connected network takeoff.
    SeparateNode,
}

/// Mass flows in the orientation of a running station and any separately fed fuel takeoff.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StationMassBalance<R> {
    /// Incoming flow before any suction withdrawal, in kg/s.
    pub inlet_kg_s: R,
    /// Delivered gas flow, in kg/s.
    pub outlet_kg_s: R,
    /// Nonnegative consumption at the separately connected fuel node, in kg/s.
    pub separate_fuel_withdrawal_kg_s: R,
}

/// Balances the station with the inlet flow as the hydraulic unknown. The caller
/// must count either the suction loss or the independent fuel withdrawal once.
pub fn station_mass_balance<R: Real>(
    inlet_kg_s: R,
    fuel_kg_s: R,
    withdrawal: GasWithdrawal,
) -> Result<StationMassBalance<R>, DriveError> {
    nonnegative(inlet_kg_s.value(), "station inlet mass flow, kg/s")?;
    nonnegative(fuel_kg_s.value(), "station fuel mass flow, kg/s")?;
    let (outlet_kg_s, separate_fuel_withdrawal_kg_s) = match withdrawal {
        GasWithdrawal::Suction => {
            if fuel_kg_s.value() > inlet_kg_s.value() {
                return Err(DriveError::FuelExceedsInlet);
            }
            (inlet_kg_s - fuel_kg_s, R::from_f64(0.))
        }
        GasWithdrawal::SeparateNode => (inlet_kg_s, fuel_kg_s),
    };
    Ok(StationMassBalance {
        inlet_kg_s,
        outlet_kg_s,
        separate_fuel_withdrawal_kg_s,
    })
}

fn coefficients<const N: usize>(
    values: &[f64],
    name: &'static str,
) -> Result<[f64; N], DriveError> {
    let values = <[f64; N]>::try_from(values).map_err(|_| DriveError::Parameter(name))?;
    if values.into_iter().any(|value| !value.is_finite()) {
        return Err(DriveError::Parameter(name));
    }
    Ok(values)
}

fn quadratic<R: Real>([a, b, c]: [f64; 3], x: R) -> R {
    (R::from_f64(c) * x + R::from_f64(b)) * x + R::from_f64(a)
}

fn positive(value: f64, field: &'static str) -> Result<(), DriveError> {
    if value.is_finite() && value > 0. {
        Ok(())
    } else {
        Err(DriveError::Parameter(field))
    }
}

fn nonnegative(value: f64, field: &'static str) -> Result<(), DriveError> {
    if value.is_finite() && value >= 0. {
        Ok(())
    } else {
        Err(DriveError::Parameter(field))
    }
}
