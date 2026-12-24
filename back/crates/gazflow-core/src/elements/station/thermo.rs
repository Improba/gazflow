//! Suction-state isentropic closure, GazFlow model §4.5 and Pfetsch et al., §2.3.
use crate::elements::pipe::{ElementError, IsothermalGas};
use crate::gas::composition::Composition;
use crate::gas::eos::{Eos, EosError};
use crate::units::{Pressure, Temperature};
use serde::Serialize;
use thiserror::Error;

#[derive(Clone, Debug, Error, PartialEq)]
pub enum MachineError {
    #[error("invalid machine parameter or state: {0}")]
    Invalid(&'static str),
    #[error(transparent)]
    EquationOfState(#[from] EosError),
}

/// Suction quantities are evaluated together so the head, inlet volume flow and temperature use one EOS.
#[derive(Clone, Copy)]
pub struct Suction<'a> {
    eos: &'a (dyn Eos + 'a),
    composition: Composition,
    pressure: Pressure,
    temperature: Temperature,
    density: f64,
    exponent: f64,
}

impl std::fmt::Debug for Suction<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Suction")
            .field("composition", &self.composition)
            .field("pressure", &self.pressure)
            .field("temperature", &self.temperature)
            .field("density", &self.density)
            .field("exponent", &self.exponent)
            .finish_non_exhaustive()
    }
}

#[derive(Clone, Copy, Debug, Serialize)]
pub struct CompressionPoint {
    pub adiabatic_head_j_kg: f64,
    pub shaft_power_w: f64,
    pub inlet_volume_flow_m3_s: f64,
    pub outlet_temperature_k: Temperature,
}

impl<'a> Suction<'a> {
    pub fn evaluate(
        eos: &'a impl Eos,
        pressure: Pressure,
        temperature: Temperature,
        composition: &Composition,
    ) -> Result<Self, MachineError> {
        let gas = eos.evaluate(pressure, temperature, composition)?.values;
        if !gas.isentrope_exponent.is_finite()
            || gas.isentrope_exponent <= 0.0
            || !gas.density_kg_m3.is_finite()
            || gas.density_kg_m3 <= 0.0
        {
            return Err(MachineError::Invalid(
                "suction density or isentropic exponent",
            ));
        }
        Ok(Self {
            eos,
            composition: *composition,
            pressure,
            temperature,
            density: gas.density_kg_m3,
            exponent: (gas.isentrope_exponent - 1.0) / gas.isentrope_exponent,
        })
    }

    /// Absolute pressure at the machine suction port.
    pub fn pressure(&self) -> Pressure {
        self.pressure
    }

    /// Density supplied by the equation of state at the suction port, in kg/m³.
    pub fn density_kg_m3(&self) -> f64 {
        self.density
    }

    /// GasLib's adiabatic head specification already describes an isentropic head.
    pub fn outlet_pressure(&self, head_j_kg: f64) -> Result<Pressure, MachineError> {
        if !head_j_kg.is_finite() || head_j_kg < 0.0 {
            return Err(MachineError::Invalid("adiabatic head"));
        }
        let scaled = head_j_kg * (self.density / self.pressure.pascals());
        // log1p/expm1 preserve the limit for weak compression and near κ=1.
        let log_ratio = if self.exponent == 0.0 {
            scaled
        } else {
            (self.exponent * scaled).ln_1p() / self.exponent
        };
        Pressure::from_pascals(self.pressure.pascals() * log_ratio.exp())
            .map_err(|_| MachineError::Invalid("outlet pressure"))
    }

    pub fn compression(
        &self,
        outlet: Pressure,
        flow_kg_s: f64,
        efficiency: f64,
    ) -> Result<CompressionPoint, MachineError> {
        if outlet.pascals() < self.pressure.pascals() {
            return Err(MachineError::Invalid("compression ratio below one"));
        }
        if !flow_kg_s.is_finite() || flow_kg_s < 0.0 {
            return Err(MachineError::Invalid("forward mass flow"));
        }
        if !(efficiency > 0.0 && efficiency <= 1.0) {
            return Err(MachineError::Invalid("adiabatic efficiency"));
        }
        let log_ratio =
            ((outlet.pascals() - self.pressure.pascals()) / self.pressure.pascals()).ln_1p();
        let change = (self.exponent * log_ratio).exp_m1();
        let factor = if self.exponent == 0.0 {
            log_ratio
        } else {
            change / self.exponent
        };
        let head = self.pressure.pascals() / self.density * factor;
        let power = flow_kg_s * head / efficiency;
        let inlet_flow = flow_kg_s / self.density;
        if !head.is_finite() || !power.is_finite() || !inlet_flow.is_finite() {
            return Err(MachineError::Invalid("unrepresentable compression point"));
        }
        // First law of the adiabatic machine, h(p₂,T₂) = h₁ + H/η, as in the station law.
        let gas = IsothermalGas::new(self.eos, &self.composition, self.temperature);
        let discharge = gas
            .suction(self.pressure.pascals(), self.temperature.kelvin())
            .and_then(|inlet| gas.discharge_temperature(inlet, outlet.pascals(), efficiency))
            .map_err(|error| match error {
                ElementError::EquationOfState(error) => MachineError::EquationOfState(error),
                _ => MachineError::Invalid("outlet temperature"),
            })?;
        let outlet_temperature_k = Temperature::from_kelvin(discharge)
            .map_err(|_| MachineError::Invalid("outlet temperature"))?;
        Ok(CompressionPoint {
            adiabatic_head_j_kg: head,
            shaft_power_w: power,
            inlet_volume_flow_m3_s: inlet_flow,
            outlet_temperature_k,
        })
    }
}

/// Alternate GERG-2008 closure, solving s(p₂,T_s)=s₁ then h(p₂,T₂)=h₁+H/η.
/// Applies to stable homogeneous gas states inside both the EOS and supplied temperature bracket.
pub fn exact_gerg_compression(
    inlet: Pressure,
    inlet_temperature: Temperature,
    outlet: Pressure,
    flow_kg_s: f64,
    efficiency: f64,
    composition: &Composition,
    outlet_temperature_bracket: [Temperature; 2],
) -> Result<CompressionPoint, MachineError> {
    use crate::gas::eos::{Gerg2008, gerg_caloric};
    if outlet.pascals() < inlet.pascals()
        || !(efficiency > 0.0 && efficiency <= 1.0)
        || !flow_kg_s.is_finite()
        || flow_kg_s < 0.0
    {
        return Err(MachineError::Invalid("exact compression inputs"));
    }
    let rho = Gerg2008
        .evaluate(inlet, inlet_temperature, composition)?
        .values
        .density_kg_m3;
    let (h1, s1) = gerg_caloric(inlet, inlet_temperature, composition)?;
    let invert = |target, property: fn((f64, f64)) -> f64| -> Result<Temperature, MachineError> {
        let [mut low, mut high] = outlet_temperature_bracket.map(|t| t.kelvin());
        let value = |t| -> Result<f64, MachineError> {
            let t = Temperature::from_kelvin(t)
                .map_err(|_| MachineError::Invalid("temperature bracket"))?;
            Ok(property(gerg_caloric(outlet, t, composition)?))
        };
        if low >= high || target < value(low)? || target > value(high)? {
            return Err(MachineError::Invalid(
                "temperature root outside declared bracket",
            ));
        }
        // At fixed pressure dh/dT=cp and ds/dT=cp/T are positive in a stable phase.
        for _ in 0..64 {
            let middle = low + (high - low) * 0.5;
            if middle == low || middle == high {
                break;
            }
            let candidate = value(middle)?;
            if candidate == target {
                low = middle;
                high = middle;
                break;
            }
            if candidate < target {
                low = middle;
            } else {
                high = middle;
            }
        }
        Temperature::from_kelvin(low + (high - low) * 0.5)
            .map_err(|_| MachineError::Invalid("discharge temperature"))
    };
    let ts = invert(s1, |(_, s)| s)?;
    let head = if inlet == outlet {
        0.0
    } else {
        gerg_caloric(outlet, ts, composition)?.0 - h1
    };
    let temperature = invert(h1 + head / efficiency, |(h, _)| h)?;
    let power = flow_kg_s * head / efficiency;
    let inlet_flow = flow_kg_s / rho;
    if !(head >= 0.0 && power.is_finite() && inlet_flow.is_finite()) {
        return Err(MachineError::Invalid("exact compression result"));
    }
    Ok(CompressionPoint {
        adiabatic_head_j_kg: head,
        shaft_power_w: power,
        inlet_volume_flow_m3_s: inlet_flow,
        outlet_temperature_k: temperature,
    })
}
