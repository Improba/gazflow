//! Local equations of a compressor station and its fixed operating command.

use serde::Serialize;
use thiserror::Error;

use crate::elements::complementarity::NcpMethod;
use crate::elements::pipe::{ElementError, IsothermalGas};
use crate::gas::calorific::CombustionTemperature;
use crate::gas::eos::Eos;
use crate::network::{
    ActiveLimits, DriveKind, Element, SimplifiedStation, StationBypassCharacteristic,
    StationBypassDirection, StationControl, StationService, StationSetpoint, TerminalLoss,
};
use crate::real::Real;
use crate::units::Pressure;

use super::configuration::{Allocation, Configuration, MachineLaw};
use super::drive::{DriveEnergy, DriveError, DriveOperation, ElectricalInput};
use super::thermo::MachineError;
use super::turbo::{TurboError, TurboMarginUnit};

mod simplified;
pub use simplified::{SimplifiedKind, SimplifiedPoint};

#[derive(Debug, Error)]
pub enum StationError {
    #[error("invalid compressor station: {0}")]
    Invalid(&'static str),
    #[error("unknown station configuration {0}")]
    UnknownConfiguration(String),
    #[error("unknown station machine {0}")]
    UnknownMachine(String),
    #[error("unknown station drive {0}")]
    UnknownDrive(String),
    #[error("undetermined load sharing in configuration {0}; declare individual shaft speeds")]
    UndeterminedLoadSharing(String),
    #[error(transparent)]
    Gas(#[from] ElementError),
    #[error(transparent)]
    Machine(#[from] MachineError),
    #[error(transparent)]
    Turbo(#[from] TurboError),
    #[error(transparent)]
    Drive(#[from] DriveError),
}

#[derive(Clone, Copy, Debug)]
pub struct StationScales {
    pressure: f64,
    flow: f64,
    head: f64,
    power: f64,
    temperature: f64,
    volume_flow: f64,
}

impl StationScales {
    /// Pressure and mass scales come from the network and the other scales are explicit.
    pub fn new(pressure_pa: f64, flow_kg_s: f64) -> Result<Self, StationError> {
        let head = 1e5;
        let power = flow_kg_s * head;
        let volume_flow = flow_kg_s * (150_000.0 / pressure_pa);
        if ![pressure_pa, flow_kg_s, power, volume_flow]
            .into_iter()
            .all(positive)
        {
            return Err(StationError::Invalid("station scales"));
        }
        Ok(Self {
            pressure: pressure_pa,
            flow: flow_kg_s,
            head,
            power,
            temperature: 300.0,
            volume_flow,
        })
    }
}

fn positive(value: f64) -> bool {
    value.is_finite() && value > 0.0
}

/// A fixed discharge target below suction cannot be met by compression: the
/// discharge setpoint, or the maximum discharge pressure that caps every operating point.
pub(crate) fn compression_target_below_suction(
    setpoint: &StationSetpoint,
    outlet_max_pa_abs: Option<Pressure>,
    suction_pa_abs: f64,
) -> bool {
    matches!(*setpoint, StationSetpoint::OutletPressurePaAbs { value } if value.pascals() < suction_pa_abs)
        || outlet_max_pa_abs.is_some_and(|limit| limit.pascals() < suction_pa_abs)
}

#[derive(Clone, Copy, Debug)]
pub struct StationPorts<R> {
    pub p_in_pa_abs: R,
    pub p_out_pa_abs: R,
    pub m_in_kg_s: R,
}

#[derive(Clone, Copy, Debug)]
pub struct StationBalance<R> {
    pub m_out_kg_s: R,
    pub fuel_kg_s: R,
}

#[derive(Clone, Debug)]
pub struct StationUnknown {
    pub id: String,
    pub scale: f64,
    pub initial_si: f64,
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialOrd, PartialEq, Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StationMode {
    Stopped,
    Bypass,
    BypassClosed,
    BypassCoincident,
    Compression,
    Recycling,
    OutsideEnvelope,
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialOrd, PartialEq, Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StationEquation {
    Stopped,
    BelowSuction,
    BypassPressure,
    BypassClosed,
    Setpoint,
    MinimumInletPressure,
    MaximumOutletPressure,
    MaximumInletFlow,
    MinimumInletFlow,
    MaximumSpeed,
    MinimumSpeed,
    Surge,
    Choke,
    MaximumPower,
    MaximumTorque,
    MaximumRatio,
    NonnegativeHead,
    NonnegativeDeliveredFlow,
    NonnegativeMachineFlow,
    PistonTorqueUndeclared,
    PistonReducedDisplacementUndeclared,
}

/// Active row for a group of stations operating at a common pressure setpoint.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Sharing {
    Target,
    /// Available inlet capacity at the current pressures, in network flow units.
    Capacity(f64),
    Independent,
}

fn sharing_mode(mode: StationMode, equation: StationEquation) -> bool {
    mode == StationMode::Compression && equation == StationEquation::Setpoint
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialOrd, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum StationMarginUnit {
    Pascal,
    KilogramPerSecond,
    RevolutionPerSecond,
    JoulePerKilogram,
    CubicMeterPerSecond,
    Watt,
    NewtonMeter,
    Ratio,
}

#[derive(Clone, Debug, Serialize)]
pub struct StationMargin {
    pub equation: StationEquation,
    pub subject: Option<String>,
    pub value_si: f64,
    pub scale_si: f64,
    pub unit: StationMarginUnit,
}

#[derive(Clone, Debug, Serialize)]
pub struct StationMachinePoint {
    pub machine_id: String,
    pub stage: usize,
    pub inlet_pressure_pa_abs: f64,
    pub outlet_pressure_pa_abs: f64,
    pub inlet_temperature_k: f64,
    pub discharge_temperature_k: f64,
    pub mass_flow_kg_s: f64,
    pub inlet_volume_flow_m3_s: f64,
    pub speed_per_s: f64,
    pub head_j_kg: f64,
    pub adiabatic_efficiency: f64,
    pub shaft_power_w: f64,
}

#[derive(Clone, Debug, Serialize)]
pub struct StationDrivePoint {
    pub drive_id: String,
    pub shaft_power_w: f64,
    pub maximum_shaft_power_w: Option<f64>,
    pub input_power_w: f64,
    pub electrical_input_w: f64,
    pub fuel_kg_s: f64,
    pub net_calorific_value_j_kg: Option<f64>,
}

/// Local SI variables of an equipped steady station, in its declared layout order.
#[derive(Clone, Debug, Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StationEquilibriumSeed {
    pub configuration_id: String,
    pub unknowns_si: Vec<(String, f64)>,
}

#[derive(Clone, Debug, Serialize)]
pub struct StationReport {
    pub mode: StationMode,
    pub configuration_id: Option<String>,
    pub bypass_characteristic: StationBypassCharacteristic,
    pub bypass_direction: Option<StationBypassDirection>,
    pub setpoint: Option<StationSetpoint>,
    pub active_equation: StationEquation,
    pub active_limits: Vec<StationMargin>,
    pub violated_limits: Vec<StationMargin>,
    pub margins: Vec<StationMargin>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub simplified_point: Option<SimplifiedPoint<f64>>,
    pub machines: Vec<StationMachinePoint>,
    pub drives: Vec<StationDrivePoint>,
    pub m_in_kg_s: f64,
    pub m_out_kg_s: f64,
    pub fuel_kg_s: f64,
    pub fuel_node_id: Option<String>,
    pub recycle_kg_s: f64,
    pub discharge_temperature_k: Option<f64>,
    pub max_normalized_residual: f64,
    #[serde(skip)]
    pub(crate) shares_load: bool,
    /// Passed to initial_state only. The public station report is unchanged.
    #[serde(skip)]
    pub(crate) equilibrium_seed: Option<StationEquilibriumSeed>,
}

/// Prepared local element. Row zero is always the station command or bypass row.
#[derive(Debug)]
pub struct StationLaw {
    mode: PreparedMode,
    scales: StationScales,
    limits: ActiveLimits,
    link_flow_bounds: [Option<f64>; 2],
    bypass: bool,
    bypass_characteristic: StationBypassCharacteristic,
    bypass_direction: Option<StationBypassDirection>,
    external_fuel: Option<String>,
    unknowns: Vec<StationUnknown>,
}

#[derive(Debug)]
enum PreparedMode {
    Stopped,
    Bypass,
    Service(Box<PreparedService>),
    Simplified {
        command: Box<SimplifiedStation>,
        inlet_loss: PortLoss,
        outlet_loss: PortLoss,
    },
}

#[derive(Debug)]
struct PreparedService {
    parameters: StationService,
    configuration: Configuration,
    layout: LocalLayout,
    inlet_loss: PortLoss,
    outlet_loss: PortLoss,
}

#[derive(Debug)]
struct LocalLayout {
    pressures: Vec<usize>,
    splits: Vec<Vec<usize>>,
    speeds: Vec<usize>,
    allocation_rows: Vec<usize>,
    fuel: Option<usize>,
    recycle: Option<(usize, usize)>,
}

#[derive(Clone, Copy, Debug)]
enum PortLoss {
    Fixed(f64),
    Dynamic(f64),
}

impl PortLoss {
    fn prepare(loss: TerminalLoss) -> Result<Self, StationError> {
        match (loss.pressure_loss_pa, loss.drag_factor, loss.diameter_m) {
            (Some(dp), None, _) if dp.is_finite() && dp >= 0.0 => Ok(Self::Fixed(dp)),
            (None, None, _) | (None, Some(0.0), _) => Ok(Self::Fixed(0.0)),
            (None, Some(zeta), Some(d)) if positive(zeta) => {
                let area = std::f64::consts::FRAC_PI_4 * d.metres().powi(2);
                let coefficient = zeta / (2.0 * area * area);
                if positive(coefficient) {
                    Ok(Self::Dynamic(coefficient))
                } else {
                    Err(StationError::Invalid("station terminal loss coefficient"))
                }
            }
            _ => Err(StationError::Invalid("station terminal loss data")),
        }
    }

    fn evaluate<R: Real, E: Eos + ?Sized>(
        self,
        gas: &IsothermalGas<'_, E>,
        pressure: R,
        t: R,
        mass: R,
    ) -> Result<R, StationError> {
        match self {
            Self::Fixed(value) => Ok(R::from_f64(value)),
            Self::Dynamic(coefficient) => {
                let density = gas.suction(pressure, t)?.density_kg_m3;
                Ok(R::from_f64(coefficient) * mass * mass.abs() / density)
            }
        }
    }
}

impl StationLaw {
    pub fn prepare(
        element: &Element,
        control: &StationControl,
        scales: StationScales,
    ) -> Result<Self, StationError> {
        let Element::CompressorStation {
            link,
            limits,
            equipment,
            fuel_gas_node,
            gas_cooler_existing,
        } = element
        else {
            return Err(StationError::Invalid("compressor station element"));
        };
        let bypass = limits.internal_bypass_required == Some(true);
        let bypass_characteristic = equipment
            .as_ref()
            .map_or_else(StationBypassCharacteristic::default, |equipment| {
                equipment.bypass_characteristic
            });
        let mut external_fuel = None;
        let mut unknowns = Vec::new();
        let mode = match control {
            StationControl::Stopped => PreparedMode::Stopped,
            StationControl::ForcedBypass if bypass => PreparedMode::Bypass,
            StationControl::ForcedBypass => {
                return Err(StationError::Invalid("no declared internal bypass"));
            }
            StationControl::Simplified(command) => {
                command.check().map_err(StationError::Invalid)?;
                PreparedMode::Simplified {
                    command: Box::new(command.clone()),
                    inlet_loss: PortLoss::prepare(limits.inlet_loss)?,
                    outlet_loss: PortLoss::prepare(limits.outlet_loss)?,
                }
            }
            StationControl::InService(service) => {
                if service.cooler_setpoint_k.is_some() && *gas_cooler_existing != Some(true) {
                    return Err(StationError::Invalid("no declared station cooler"));
                }
                let equipment = equipment
                    .as_ref()
                    .ok_or(StationError::Invalid("missing station equipment"))?;
                let configuration = Configuration::prepare(equipment, service)?;
                let uses_gas = configuration
                    .drives
                    .iter()
                    .any(|d| d.law.kind() != DriveKind::ElectricMotor);
                if uses_gas {
                    external_fuel = fuel_gas_node
                        .as_ref()
                        .filter(|id| **id != link.from)
                        .cloned();
                }
                let layout = LocalLayout::new(
                    &configuration,
                    &mut unknowns,
                    scales,
                    uses_gas && external_fuel.is_none(),
                    equipment.recycle_installed,
                );
                PreparedMode::Service(Box::new(PreparedService {
                    parameters: service.clone(),
                    configuration,
                    layout,
                    inlet_loss: PortLoss::prepare(limits.inlet_loss)?,
                    outlet_loss: PortLoss::prepare(limits.outlet_loss)?,
                }))
            }
        };
        Ok(Self {
            mode,
            scales,
            limits: limits.clone(),
            bypass,
            bypass_characteristic,
            bypass_direction: None,
            external_fuel,
            unknowns,
            link_flow_bounds: [
                link.mass_flow_bounds_kg_s.min,
                link.mass_flow_bounds_kg_s.max,
            ]
            .map(|value| value.map(|f| f.kg_per_second())),
        })
    }

    /// Selects the actual mixture at a distinct external fuel node when needed.
    pub(crate) fn set_local_fuel_composition(
        &mut self,
        composition: &crate::gas::composition::Composition,
    ) {
        use crate::gas::calorific::{MeteringTemperature, calculate};
        if let PreparedMode::Service(service) = &mut self.mode {
            service.parameters.fuel_lhv_j_kg.get_or_insert_with(|| {
                calculate(
                    composition,
                    CombustionTemperature::C0,
                    MeteringTemperature::C0,
                )
                .net_j_kg
            });
        }
    }

    pub fn unknowns(&self) -> &[StationUnknown] {
        &self.unknowns
    }

    pub fn fuel_node_id(&self) -> Option<&str> {
        self.external_fuel.as_deref()
    }

    /// The topology of the declared internal bypass, including its flow direction.
    pub fn bypass_characteristic(&self) -> StationBypassCharacteristic {
        self.bypass_characteristic
    }

    /// Outer `Some` certifies the affine pressure row of an explicitly open bypass.
    pub(crate) fn fixed_open_bypass_direction(&self) -> Option<Option<StationBypassDirection>> {
        (matches!(self.mode, PreparedMode::Bypass)
            && self.bypass_characteristic == StationBypassCharacteristic::GasLibOpenValve)
            .then_some(self.bypass_direction)
    }

    /// Applies a direction explicitly selected for the bypass branch of this study.
    pub fn with_bypass_direction(mut self, direction: Option<StationBypassDirection>) -> Self {
        self.bypass_direction = direction;
        self
    }

    /// The link's signed limits intersected with the selected bypass direction.
    pub fn bypass_bounds_kg_s(&self) -> [Option<f64>; 2] {
        let [mut min, mut max] = self.link_flow_bounds;
        if self.bypass_characteristic == StationBypassCharacteristic::NativeCheckValve
            || self.bypass_direction == Some(StationBypassDirection::Forward)
        {
            min = Some(min.map_or(0.0, |q| q.max(0.0)));
        }
        if self.bypass_direction == Some(StationBypassDirection::Backward) {
            max = Some(max.map_or(0.0, |q| q.min(0.0)));
        }
        [min, max]
    }

    pub fn initial_values(&self, ports: StationPorts<f64>) -> Vec<f64> {
        let mut values: Vec<_> = self.unknowns.iter().map(|u| u.initial_si).collect();
        if let PreparedMode::Service(service) = &self.mode {
            let layout = &service.layout;
            let stages = service.configuration.stages.len();
            if positive(ports.p_in_pa_abs) && positive(ports.p_out_pa_abs) {
                for (i, &position) in layout.pressures.iter().enumerate() {
                    values[position] = ports.p_in_pa_abs
                        * (ports.p_out_pa_abs / ports.p_in_pa_abs)
                            .powf((i + 1) as f64 / stages as f64);
                }
            }
            for splits in &layout.splits {
                for &position in splits {
                    values[position] = ports.m_in_kg_s.max(0.0) / (splits.len() + 1) as f64;
                }
            }
        }
        values
    }
}

impl LocalLayout {
    fn new(
        config: &Configuration,
        unknowns: &mut Vec<StationUnknown>,
        scales: StationScales,
        suction_fuel: bool,
        recycle_installed: bool,
    ) -> Self {
        let mut add = |id, scale, initial_si| {
            let index = unknowns.len();
            unknowns.push(StationUnknown {
                id,
                scale,
                initial_si,
            });
            index
        };
        let pressures: Vec<_> = config
            .stages
            .iter()
            .take(config.stages.len() - 1)
            .map(|stage| {
                add(
                    format!("stage/{}/discharge_pressure", stage.number),
                    scales.pressure,
                    scales.pressure,
                )
            })
            .collect();
        let splits: Vec<Vec<_>> = config
            .stages
            .iter()
            .map(|stage| {
                stage
                    .members
                    .iter()
                    .take(stage.members.len() - 1)
                    .map(|&i| {
                        add(
                            format!("machine/{}/mass_flow", config.machines[i].id),
                            scales.flow,
                            0.0,
                        )
                    })
                    .collect()
            })
            .collect();
        let speeds = config
            .machines
            .iter()
            .map(|unit| {
                add(
                    format!("machine/{}/speed", unit.id),
                    unit.speed_scale,
                    unit.nominal_speed,
                )
            })
            .collect();
        let allocation_rows = pressures
            .iter()
            .copied()
            .chain(splits.iter().flatten().copied())
            .collect();
        let fuel = suction_fuel.then(|| add("fuel".to_owned(), scales.flow, 0.0));
        let recycle = recycle_installed.then(|| {
            (
                add("recycle/mass_flow".to_owned(), scales.flow, 0.0),
                add(
                    "recycle/suction_temperature".to_owned(),
                    scales.temperature,
                    288.15,
                ),
            )
        });
        Self {
            pressures,
            splits,
            speeds,
            allocation_rows,
            fuel,
            recycle,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Role {
    Control,
    MachineLower,
    Check,
}

#[derive(Clone, Copy)]
struct Margin<'a, R> {
    equation: StationEquation,
    subject: Option<&'a str>,
    value: R,
    scale: f64,
    unit: StationMarginUnit,
    role: Role,
}

impl<'a, R: Real> Margin<'a, R> {
    fn new(
        equation: StationEquation,
        subject: Option<&'a str>,
        value: R,
        scale: f64,
        unit: StationMarginUnit,
        role: Role,
    ) -> Self {
        Self {
            equation,
            subject,
            value,
            scale,
            unit,
            role,
        }
    }

    fn normalized(self) -> R {
        self.value / R::from_f64(self.scale)
    }

    fn report(self) -> StationMargin {
        StationMargin {
            equation: self.equation,
            subject: self.subject.map(str::to_owned),
            value_si: self.value.value(),
            scale_si: self.scale,
            unit: self.unit,
        }
    }
}

struct MachinePoint<R> {
    stage: usize,
    p_in: R,
    p_out: R,
    t_in: R,
    t_out: R,
    mass: R,
    volume: R,
    speed: R,
    head: R,
    efficiency: R,
    power: R,
}

struct Worked<'a, R> {
    mode: StationMode,
    equation: StationEquation,
    balance: StationBalance<R>,
    margins: Vec<Margin<'a, R>>,
    simplified_point: Option<SimplifiedPoint<R>>,
    machines: Vec<MachinePoint<R>>,
    drives: Vec<super::drive::DrivePoint<R>>,
    recycle: R,
    temperature: Option<R>,
    /// The command row closed the station: no limit can vanish at positive flow.
    closed: bool,
}

impl<R: Real> Worked<'_, R> {
    fn idle(mode: StationMode, equation: StationEquation, mass: R) -> Self {
        let zero = R::from_f64(0.);
        Self {
            mode,
            equation,
            balance: StationBalance {
                m_out_kg_s: mass,
                fuel_kg_s: zero,
            },
            margins: Vec::new(),
            simplified_point: None,
            machines: Vec::new(),
            drives: Vec::new(),
            recycle: zero,
            temperature: None,
            closed: false,
        }
    }
}

#[cfg(feature = "nlp-ipopt")]
pub(crate) struct CompressionDomain<R> {
    pub equations: Vec<R>,
    pub margins: Vec<(StationEquation, R)>,
    pub balance: StationBalance<R>,
    pub mechanical_power_w: R,
    pub recycle: Option<(R, R)>,
}

impl StationLaw {
    /// Evaluates all normalized equations against local variables expressed in SI.
    pub fn evaluate<R: Real, E: Eos + ?Sized>(
        &self,
        ports: StationPorts<R>,
        local: &[R],
        gas: &IsothermalGas<'_, E>,
        method: NcpMethod,
        residuals: &mut [R],
    ) -> Result<StationBalance<R>, StationError> {
        Ok(self
            .evaluate_sharing(ports, local, gas, method, residuals)?
            .0)
    }

    pub(crate) fn evaluate_sharing<R: Real, E: Eos + ?Sized>(
        &self,
        ports: StationPorts<R>,
        local: &[R],
        gas: &IsothermalGas<'_, E>,
        method: NcpMethod,
        residuals: &mut [R],
    ) -> Result<(StationBalance<R>, Sharing), StationError> {
        let point = self.work(ports, local, gas, method, residuals)?;
        let share = match (point.mode, point.equation) {
            (StationMode::Compression, StationEquation::Setpoint) => Sharing::Target,
            (
                StationMode::Compression,
                StationEquation::MaximumInletFlow | StationEquation::MaximumPower,
            ) => {
                let flow = ports.m_in_kg_s.value();
                let cap = point
                    .margins
                    .iter()
                    .filter_map(|m| match m.equation {
                        StationEquation::MaximumInletFlow => Some(flow + m.value.value()),
                        StationEquation::MaximumPower => {
                            let power = point.simplified_point.as_ref()?.shaft_power_w.value();
                            (power > 0.).then(|| flow * (1. + m.value.value() / power))
                        }
                        _ => None,
                    })
                    .reduce(f64::min);
                cap.filter(|c| c.is_finite())
                    .map_or(Sharing::Independent, |c| {
                        Sharing::Capacity(c / self.scales.flow)
                    })
            }
            _ => Sharing::Independent,
        };
        Ok((point.balance, share))
    }

    /// Reuses the compression equations and envelope with the operating mode fixed and
    /// the command row omitted. The replay derives its discharge setpoint from the candidate.
    #[cfg(feature = "nlp-ipopt")]
    pub(crate) fn compression_domain<R: Real, E: Eos + ?Sized>(
        &self,
        ports: StationPorts<R>,
        local: &[R],
        gas: &IsothermalGas<'_, E>,
    ) -> Result<CompressionDomain<R>, StationError> {
        let PreparedMode::Service(service) = &self.mode else {
            return Err(StationError::Invalid(
                "NLP compression requires an in-service configuration",
            ));
        };
        if local.len() != self.unknowns.len()
            || !positive(ports.p_in_pa_abs.value())
            || !positive(ports.p_out_pa_abs.value())
            || !ports.m_in_kg_s.value().is_finite()
            || local.iter().any(|q| !q.value().is_finite())
        {
            return Err(StationError::Invalid("NLP station port or internal state"));
        }
        let zero = R::from_f64(0.);
        let mut rows = vec![zero; 1 + local.len()];
        let point = self.compress(
            service,
            ports,
            local,
            gas,
            (NcpMethod::Min, false),
            &mut rows,
        )?;
        let mechanical_power_w = point
            .drives
            .iter()
            .fold(zero, |sum, drive| sum + drive.shaft_power_w);
        let mut equations = rows[1..].to_vec();
        let recycle = if let Some((q, _)) = service.layout.recycle {
            equations.remove(q);
            let lower = point
                .margins
                .iter()
                .copied()
                .filter(|m| m.role == Role::MachineLower)
                .map(Margin::normalized)
                .reduce(Real::min)
                .ok_or(StationError::Invalid(
                    "recycle without a lower machine limit",
                ))?;
            Some((local[q] / R::from_f64(self.scales.flow), lower))
        } else {
            None
        };
        Ok(CompressionDomain {
            equations,
            margins: point
                .margins
                .into_iter()
                .skip(1)
                .map(|m| (m.equation, m.normalized()))
                .collect(),
            balance: point.balance,
            mechanical_power_w,
            recycle,
        })
    }

    /// The primal report lists the active command, tied limits and violated physical margins.
    pub fn report<E: Eos + ?Sized>(
        &self,
        ports: StationPorts<f64>,
        local: &[f64],
        gas: &IsothermalGas<'_, E>,
        tolerance: f64,
    ) -> Result<StationReport, StationError> {
        if tolerance < 0.0 || !tolerance.is_finite() {
            return Err(StationError::Invalid("station report tolerance"));
        }
        let mut residuals = vec![0.0; local.len() + 1];
        let result = self.work(ports, local, gas, NcpMethod::Min, &mut residuals)?;
        let mut mode = result.mode;
        if self.bypass_characteristic == StationBypassCharacteristic::NativeCheckValve
            && matches!(mode, StationMode::Bypass | StationMode::BypassClosed)
            && ports.m_in_kg_s.abs() <= tolerance * self.scales.flow
            && (ports.p_out_pa_abs - ports.p_in_pa_abs).abs() <= tolerance * self.scales.pressure
        {
            mode = StationMode::BypassCoincident;
        }
        // A station closed by the law at zero flow is not outside its envelope: the
        // negative margins are the limits in cause and no operating point is published.
        let closed = result.closed
            && (result.balance.m_out_kg_s.abs() <= tolerance * self.scales.flow)
            && ports.m_in_kg_s.abs() <= tolerance * self.scales.flow;
        let active_limits = result
            .margins
            .iter()
            .filter(|m| {
                let value = m.normalized();
                if closed {
                    m.role == Role::Control && value <= tolerance
                } else {
                    value.abs() <= tolerance
                }
            })
            .map(|m| m.report())
            .collect();
        let violated_limits: Vec<_> = result
            .margins
            .iter()
            .filter(|m| !closed && m.normalized() < -tolerance)
            .map(|m| m.report())
            .collect();
        if !violated_limits.is_empty() {
            mode = StationMode::OutsideEnvelope;
        } else if mode == StationMode::Compression && result.recycle > tolerance * self.scales.flow
        {
            mode = StationMode::Recycling;
        }
        let (setpoint, machines, drives) = if let PreparedMode::Service(service) = &self.mode {
            let config = &service.configuration;
            let machines = config
                .machines
                .iter()
                .zip(result.machines)
                .map(|(unit, point)| StationMachinePoint {
                    machine_id: unit.id.clone(),
                    stage: point.stage,
                    inlet_pressure_pa_abs: point.p_in,
                    outlet_pressure_pa_abs: point.p_out,
                    inlet_temperature_k: point.t_in,
                    discharge_temperature_k: point.t_out,
                    mass_flow_kg_s: point.mass,
                    inlet_volume_flow_m3_s: point.volume,
                    speed_per_s: point.speed,
                    head_j_kg: point.head,
                    adiabatic_efficiency: point.efficiency,
                    shaft_power_w: point.power,
                })
                .collect();
            let drives = config
                .drives
                .iter()
                .zip(result.drives)
                .map(|(drive, point)| StationDrivePoint {
                    drive_id: drive.law.id().to_owned(),
                    shaft_power_w: point.shaft_power_w,
                    maximum_shaft_power_w: point.maximum_shaft_power_w,
                    input_power_w: point.input_power_w,
                    electrical_input_w: point.electrical_input_w,
                    fuel_kg_s: point.mass_fuel_kg_s,
                    net_calorific_value_j_kg: point.net_calorific_value_j_kg,
                })
                .collect();
            (Some(service.parameters.setpoint.clone()), machines, drives)
        } else if let PreparedMode::Simplified { command, .. } = &self.mode {
            (Some(command.setpoint.clone()), Vec::new(), Vec::new())
        } else {
            (None, Vec::new(), Vec::new())
        };
        Ok(StationReport {
            mode,
            configuration_id: match &self.mode {
                PreparedMode::Service(service) => Some(service.configuration.id.clone()),
                PreparedMode::Simplified { command, .. } => Some(command.configuration_id.clone()),
                _ => None,
            },
            bypass_characteristic: self.bypass_characteristic,
            bypass_direction: self.bypass_direction,
            setpoint,
            active_equation: result.equation,
            active_limits,
            violated_limits,
            margins: result.margins.into_iter().map(Margin::report).collect(),
            simplified_point: result.simplified_point,
            machines,
            drives,
            m_in_kg_s: ports.m_in_kg_s,
            m_out_kg_s: result.balance.m_out_kg_s,
            fuel_kg_s: result.balance.fuel_kg_s,
            fuel_node_id: self.external_fuel.clone(),
            recycle_kg_s: result.recycle,
            discharge_temperature_k: result.temperature,
            max_normalized_residual: residuals.into_iter().map(f64::abs).fold(0., f64::max),
            shares_load: sharing_mode(result.mode, result.equation),
            equilibrium_seed: None,
        })
    }

    fn work<'a, R: Real, E: Eos + ?Sized>(
        &'a self,
        ports: StationPorts<R>,
        local: &[R],
        gas: &IsothermalGas<'_, E>,
        method: NcpMethod,
        residuals: &mut [R],
    ) -> Result<Worked<'a, R>, StationError> {
        if local.len() != self.unknowns.len()
            || residuals.len() != 1 + local.len()
            || !positive(ports.p_in_pa_abs.value())
            || !positive(ports.p_out_pa_abs.value())
            || !ports.m_in_kg_s.value().is_finite()
            || local.iter().any(|u| !u.value().is_finite())
        {
            return Err(StationError::Invalid("station ports or local variables"));
        }
        let zero = R::from_f64(0.);
        let m = ports.m_in_kg_s / R::from_f64(self.scales.flow);
        let bypass = || {
            let pressure =
                (ports.p_out_pa_abs - ports.p_in_pa_abs) / R::from_f64(self.scales.pressure);
            let bounds = self.bypass_bounds_kg_s();
            if matches!(bounds, [Some(lo), Some(hi)] if lo > hi) {
                return Err(StationError::Invalid(
                    "incompatible bypass direction and link flow bounds",
                ));
            }
            let (row, mode, equation) =
                if self.bypass_characteristic == StationBypassCharacteristic::GasLibOpenValve {
                    (
                        pressure,
                        StationMode::Bypass,
                        StationEquation::BypassPressure,
                    )
                } else if m.value() > pressure.value() {
                    (
                        method.lower_bound(m, pressure),
                        StationMode::Bypass,
                        StationEquation::BypassPressure,
                    )
                } else {
                    (
                        method.lower_bound(m, pressure),
                        StationMode::BypassClosed,
                        StationEquation::BypassClosed,
                    )
                };
            let mut result = Worked::idle(mode, equation, ports.m_in_kg_s);
            for (bound, lower) in bounds.into_iter().zip([true, false]) {
                if let Some(bound) = bound {
                    let bound = R::from_f64(bound);
                    let (equation, signed) = if lower {
                        (StationEquation::MinimumInletFlow, ports.m_in_kg_s - bound)
                    } else {
                        (StationEquation::MaximumInletFlow, bound - ports.m_in_kg_s)
                    };
                    result.margins.push(Margin::new(
                        equation,
                        None,
                        signed,
                        self.scales.flow,
                        StationMarginUnit::KilogramPerSecond,
                        Role::Check,
                    ));
                }
            }
            Ok((row, result))
        };
        match &self.mode {
            PreparedMode::Stopped => {
                residuals[0] = m;
                Ok(Worked::idle(
                    StationMode::Stopped,
                    StationEquation::Stopped,
                    zero,
                ))
            }
            PreparedMode::Bypass => {
                let (row, result) = bypass()?;
                residuals[0] = row;
                Ok(result)
            }
            PreparedMode::Service(_) | PreparedMode::Simplified { .. } => {
                let setpoint = match &self.mode {
                    PreparedMode::Service(service) => &service.parameters.setpoint,
                    PreparedMode::Simplified { command, .. } => &command.setpoint,
                    _ => unreachable!(),
                };
                if compression_target_below_suction(
                    setpoint,
                    self.limits.outlet_max_pressure_pa_abs,
                    ports.p_in_pa_abs.value(),
                ) {
                    for ((row, &value), unknown) in
                        residuals[1..].iter_mut().zip(local).zip(&self.unknowns)
                    {
                        *row =
                            (value - R::from_f64(unknown.initial_si)) / R::from_f64(unknown.scale);
                    }
                    if self.bypass {
                        let (row, result) = bypass()?;
                        residuals[0] = row;
                        return Ok(result);
                    }
                    residuals[0] = m;
                    return Ok(Worked::idle(
                        StationMode::Stopped,
                        StationEquation::BelowSuction,
                        zero,
                    ));
                }
                match &self.mode {
                    PreparedMode::Service(service) => {
                        self.compress(service, ports, local, gas, (method, true), residuals)
                    }
                    PreparedMode::Simplified {
                        command,
                        inlet_loss,
                        outlet_loss,
                    } => self.simplified(
                        command,
                        (*inlet_loss, *outlet_loss),
                        ports,
                        gas,
                        method,
                        residuals,
                    ),
                    _ => unreachable!(),
                }
            }
        }
    }
}

impl StationLaw {
    fn compress<'a, R: Real, E: Eos + ?Sized>(
        &'a self,
        service: &'a PreparedService,
        ports: StationPorts<R>,
        local: &[R],
        gas: &IsothermalGas<'_, E>,
        (method, allow_closure): (NcpMethod, bool),
        residuals: &mut [R],
    ) -> Result<Worked<'a, R>, StationError> {
        use StationEquation as Eqn;
        use StationMarginUnit as Unit;
        let s = self.scales;
        let config = &service.configuration;
        let layout = &service.layout;
        let zero = R::from_f64(0.);
        let fresh_t = R::from_f64(gas.temperature().kelvin());
        let fuel_at_suction = layout.fuel.map_or(zero, |i| local[i]);
        let net = ports.m_in_kg_s - fuel_at_suction;
        let recycle = layout.recycle.map_or(zero, |(q, _)| local[q]);
        let machine_flow = net + recycle;
        let internal_inlet_p = ports.p_in_pa_abs
            - service
                .inlet_loss
                .evaluate(gas, ports.p_in_pa_abs, fresh_t, ports.m_in_kg_s)?;
        let internal_outlet_p = ports.p_out_pa_abs
            + service
                .outlet_loss
                .evaluate(gas, ports.p_out_pa_abs, fresh_t, net)?;
        let mut p = internal_inlet_p;
        let mut t = layout.recycle.map_or(fresh_t, |(_, i)| local[i]);
        let target =
            self.setpoint_margin(&service.parameters.setpoint, Some(service), ports, local)?;
        let mut margins = self.port_margins(ports, net, target);

        // Command row: 0 <= m ⟂ -c >= 0, with m the delivered flow and c the smallest
        // control margin. Row = -min(m, -c) = max(c, -m), equal to c whenever c >= -m.
        // A station closes when a port margin is negative and still below -m: its
        // internal unknowns then have no physical meaning and are held at their seeds.
        let flow_scale = R::from_f64(s.flow);
        let delivered = net / flow_scale;
        let speed_setpoint = matches!(
            service.parameters.setpoint,
            StationSetpoint::SpeedPerS { .. }
        );
        let port_margins = || {
            margins
                .iter()
                .copied()
                .enumerate()
                .filter(|(i, m)| m.role == Role::Control && (*i > 0 || !speed_setpoint))
                .map(|(_, m)| m)
        };
        let port_control = port_margins()
            .map(Margin::normalized)
            .reduce(|a, b| method.lower_bound(a, b));
        if let Some(port_control) = port_control
            && allow_closure
            && port_control.value() < 0.0
            && port_control.value() < -delivered.value()
        {
            for ((row, &value), unknown) in residuals[1..].iter_mut().zip(local).zip(&self.unknowns)
            {
                *row = (value - R::from_f64(unknown.initial_si)) / R::from_f64(unknown.scale);
            }
            residuals[0] = -method.lower_bound(delivered, -port_control);
            let active = port_margins()
                .min_by(|a, b| a.normalized().value().total_cmp(&b.normalized().value()))
                .map_or(margins[0].equation, |m| m.equation);
            if residuals.iter().any(|r| !r.value().is_finite()) {
                return Err(StationError::Invalid("nonfinite station equations"));
            }
            return Ok(Worked {
                mode: StationMode::Stopped,
                equation: active,
                balance: StationBalance {
                    m_out_kg_s: net,
                    fuel_kg_s: layout.fuel.map_or(zero, |_| fuel_at_suction),
                },
                margins,
                simplified_point: None,
                machines: Vec::new(),
                drives: Vec::new(),
                recycle: zero,
                temperature: None,
                closed: true,
            });
        }

        let mut points: Vec<MachinePoint<R>> = Vec::with_capacity(config.machines.len());
        for (stage_index, stage) in config.stages.iter().enumerate() {
            let outlet_p = layout
                .pressures
                .get(stage_index)
                .map_or(internal_outlet_p, |&i| local[i]);
            let inlet = gas.suction(p, t)?;
            let head = inlet.head(outlet_p)?;
            let mut remainder = machine_flow;
            let mut streams = Vec::with_capacity(stage.members.len());
            for (position, &unit_index) in stage.members.iter().enumerate() {
                let unit = &config.machines[unit_index];
                let speed_index = layout.speeds[unit_index];
                let speed = local[speed_index];
                let mass = layout.splits[stage_index]
                    .get(position)
                    .map_or(remainder, |&i| local[i]);
                remainder = remainder - mass;
                // The physical margin uses the signed iterate. The catalogue
                // is evaluated at zero on the reverse-flow side of a trial point.
                let volume = mass.max(zero) / inlet.density_kg_m3;
                let id = Some(unit.id.as_str());
                margins.push(Margin::new(
                    Eqn::NonnegativeMachineFlow,
                    id,
                    mass,
                    s.flow,
                    Unit::KilogramPerSecond,
                    Role::Check,
                ));
                margins.push(Margin::new(
                    Eqn::NonnegativeHead,
                    id,
                    head,
                    s.head,
                    Unit::JoulePerKilogram,
                    Role::Check,
                ));
                let (efficiency, row) = match &unit.law {
                    MachineLaw::Turbo(map) => {
                        let map_point = map.evaluate(volume, speed)?;
                        let m = map_point.margins;
                        for (equation, value, role) in [
                            (Eqn::MaximumSpeed, m.maximum_speed_per_s, Role::Control),
                            (Eqn::MinimumSpeed, m.minimum_speed_per_s, Role::MachineLower),
                        ] {
                            margins.push(Margin::new(
                                equation,
                                id,
                                value,
                                unit.speed_scale,
                                Unit::RevolutionPerSecond,
                                role,
                            ));
                        }
                        for (equation, bound, role) in [
                            (Eqn::Surge, m.surge, Role::MachineLower),
                            (Eqn::Choke, m.choke, Role::Control),
                        ] {
                            let (scale, dimension) = match bound.unit {
                                TurboMarginUnit::JoulesPerKilogram => {
                                    (s.head, Unit::JoulePerKilogram)
                                }
                                TurboMarginUnit::CubicMetersPerSecond => {
                                    (s.volume_flow, Unit::CubicMeterPerSecond)
                                }
                            };
                            margins.push(Margin::new(
                                equation,
                                id,
                                bound.value,
                                scale,
                                dimension,
                                role,
                            ));
                        }
                        (
                            map_point.efficiency,
                            (map_point.head_j_kg - head) / R::from_f64(s.head),
                        )
                    }
                    MachineLaw::Piston {
                        nominal,
                        efficiency,
                        displacement_m3,
                        min_speed,
                        max_speed,
                        torque_cap,
                        ratio_cap,
                        reduced_flow,
                    } => {
                        let efficiency = R::from_f64(*efficiency);
                        let torque = head * inlet.density_kg_m3 * R::from_f64(*displacement_m3)
                            / (R::from_f64(std::f64::consts::TAU) * efficiency);
                        for (equation, value, role) in [
                            (
                                Eqn::MaximumSpeed,
                                R::from_f64(*max_speed) - speed,
                                Role::Control,
                            ),
                            (
                                Eqn::MinimumSpeed,
                                speed - R::from_f64(*min_speed),
                                Role::MachineLower,
                            ),
                        ] {
                            margins.push(Margin::new(
                                equation,
                                id,
                                value,
                                unit.speed_scale,
                                Unit::RevolutionPerSecond,
                                role,
                            ));
                        }
                        if let Some(limit) = ratio_cap {
                            margins.push(Margin::new(
                                Eqn::MaximumRatio,
                                id,
                                R::from_f64(*limit) - outlet_p / p,
                                1.0,
                                Unit::Ratio,
                                Role::Control,
                            ));
                        }
                        if let Some(limit) = torque_cap {
                            margins.push(Margin::new(
                                Eqn::MaximumTorque,
                                id,
                                R::from_f64(*limit) - torque,
                                *limit,
                                Unit::NewtonMeter,
                                Role::Control,
                            ));
                        } else {
                            margins.push(Margin::new(
                                Eqn::PistonTorqueUndeclared,
                                id,
                                -torque.max(zero),
                                s.power / (std::f64::consts::TAU * unit.speed_scale),
                                Unit::NewtonMeter,
                                Role::Check,
                            ));
                        }
                        let q_scale = *displacement_m3 * unit.speed_scale;
                        if reduced_flow.is_some() {
                            margins.push(Margin::new(
                                Eqn::PistonReducedDisplacementUndeclared,
                                id,
                                volume - R::from_f64(*displacement_m3 * *min_speed),
                                q_scale,
                                Unit::CubicMeterPerSecond,
                                Role::Check,
                            ));
                        }
                        (
                            efficiency,
                            nominal.volume_flow_residual(volume, speed) / R::from_f64(q_scale),
                        )
                    }
                };
                // On an equal shaft and pressure pair, identical machine equations
                // coincide at equal flow. Use that allocation to select their shared point.
                residuals[1 + speed_index] = unit.identical_on_shaft.map_or(row, |other| {
                    (mass - points[other].mass) / R::from_f64(s.flow)
                });
                let outlet_t = inlet.discharge_temperature(outlet_p, efficiency)?;
                let power = mass.max(zero) * head.max(zero) / efficiency;
                if mass.value() > 0. {
                    streams.push((mass, outlet_p, outlet_t));
                }
                points.push(MachinePoint {
                    stage: stage.number,
                    p_in: p,
                    p_out: outlet_p,
                    t_in: t,
                    t_out: outlet_t,
                    mass,
                    volume,
                    speed,
                    head,
                    efficiency,
                    power,
                });
            }
            t = match streams.as_slice() {
                [] => t,
                [(_, _, temperature)] => *temperature,
                _ => gas.mixed_temperature_from_states(outlet_p, &streams)?,
            };
            p = outlet_p;
        }
        if let Some(target) = service.parameters.cooler_setpoint_k {
            t = t.min(R::from_f64(target.kelvin()));
        }

        for (&row, allocation) in layout.allocation_rows.iter().zip(&config.allocation) {
            residuals[1 + row] = match *allocation {
                Allocation::FixedSpeed { unit, speed } => {
                    let unit_scale = R::from_f64(config.machines[unit].speed_scale);
                    (points[unit].speed - R::from_f64(speed)) / unit_scale
                }
                Allocation::CommonShaft { first, other } => {
                    let unit_scale = R::from_f64(config.machines[first].speed_scale);
                    (points[first].speed - points[other].speed) / unit_scale
                }
                Allocation::EqualFlow { first, other } => {
                    (points[first].mass - points[other].mass) / R::from_f64(s.flow)
                }
            };
        }
        let mut drives = Vec::with_capacity(config.drives.len());
        let mut fuel = zero;
        for drive in &config.drives {
            let speed = points[drive.members[0]].speed;
            let power = drive
                .members
                .iter()
                .fold(zero, |sum, &i| sum + points[i].power);
            let parameters = &service.parameters;
            let energy = match drive.law.kind() {
                DriveKind::ElectricMotor => parameters
                    .electric_efficiency
                    .get(drive.law.id())
                    .map(|&eta| DriveEnergy::Electrical(ElectricalInput::Efficiency(eta))),
                DriveKind::GasTurbine | DriveKind::GasDrivenMotor => {
                    Some(parameters.fuel_lhv_j_kg.map_or(
                        DriveEnergy::NetworkGas {
                            composition: gas.composition(),
                            combustion_temperature: CombustionTemperature::C0,
                        },
                        |net_j_kg| DriveEnergy::NetworkGasLhv { net_j_kg },
                    ))
                }
            };
            // Without shaft power the drive is off: a piston at zero flow has zero speed,
            // where its power curve is undefined, and no limit applies.
            let operation = if power.value() > 0.0 {
                DriveOperation::Running {
                    shaft_power_w: power,
                    speed_per_s: speed,
                    ambient_temperature_k: parameters.ambient_temperature_k,
                }
            } else {
                DriveOperation::Off
            };
            let point = drive.law.evaluate(operation, energy)?;
            // The NLP needs the same rows at every iterate: a drive that is off at the
            // start point can run later, so its power margin is always present there. Off,
            // no limit applies and the margin is -power (zero at zero power, continuous with
            // a maximum power that vanishes with the speed).
            let margin = match point.shaft_power_margin_w {
                Some(margin) => Some(margin),
                None if !allow_closure => Some(zero - power),
                None => None,
            };
            if let Some(margin) = margin {
                margins.push(Margin::new(
                    Eqn::MaximumPower,
                    Some(drive.law.id()),
                    margin,
                    s.power,
                    Unit::Watt,
                    Role::Control,
                ));
            }
            fuel = fuel + point.mass_fuel_kg_s;
            drives.push(point);
        }
        if let Some(row) = layout.fuel {
            residuals[1 + row] = (fuel_at_suction - fuel) / R::from_f64(s.flow);
        }

        if let Some((q, inlet_t)) = layout.recycle {
            let lower = margins
                .iter()
                .copied()
                .filter(|m| m.role == Role::MachineLower)
                .map(Margin::normalized)
                .reduce(|a, b| method.lower_bound(a, b))
                .ok_or(StationError::Invalid(
                    "recycle without a lower machine limit",
                ))?;
            residuals[1 + q] = method.lower_bound(recycle / R::from_f64(s.flow), lower);
            let mixed_t = if recycle.value() > 0. {
                if net.value() > 0. {
                    gas.mixed_temperature_from_states(
                        internal_inlet_p,
                        &[
                            (net, internal_inlet_p, fresh_t),
                            (recycle, internal_outlet_p, t),
                        ],
                    )?
                } else {
                    gas.mixed_temperature_from_states(
                        internal_inlet_p,
                        &[(recycle, internal_outlet_p, t)],
                    )?
                }
            } else {
                fresh_t
            };
            residuals[1 + inlet_t] = (local[inlet_t] - mixed_t) / R::from_f64(s.temperature);
        }
        let equation = Self::command_row(&margins, delivered, method, residuals)?;
        Ok(Worked {
            mode: StationMode::Compression,
            equation,
            balance: StationBalance {
                m_out_kg_s: net,
                fuel_kg_s: layout.fuel.map_or(fuel, |_| fuel_at_suction),
            },
            margins,
            simplified_point: None,
            machines: points,
            drives,
            recycle,
            temperature: Some(t),
            closed: false,
        })
    }

    fn port_margins<'a, R: Real>(
        &self,
        ports: StationPorts<R>,
        net: R,
        target: Margin<'a, R>,
    ) -> Vec<Margin<'a, R>> {
        use StationEquation as Eqn;
        use StationMarginUnit as Unit;
        let s = self.scales;
        let mut margins = vec![target];
        for (limit, equation, value) in [
            (
                self.limits.inlet_min_pressure_pa_abs,
                Eqn::MinimumInletPressure,
                ports.p_in_pa_abs,
            ),
            (
                self.limits.outlet_max_pressure_pa_abs,
                Eqn::MaximumOutletPressure,
                ports.p_out_pa_abs,
            ),
        ] {
            if let Some(limit) = limit {
                let limit = R::from_f64(limit.pascals());
                let margin = if equation == Eqn::MinimumInletPressure {
                    value - limit
                } else {
                    limit - value
                };
                margins.push(Margin::new(
                    equation,
                    None,
                    margin,
                    s.pressure,
                    Unit::Pascal,
                    Role::Control,
                ));
            }
        }
        if let Some(limit) = self.link_flow_bounds[1] {
            margins.push(Margin::new(
                Eqn::MaximumInletFlow,
                None,
                R::from_f64(limit) - ports.m_in_kg_s,
                s.flow,
                Unit::KilogramPerSecond,
                Role::Control,
            ));
        }
        if let Some(limit) = self.link_flow_bounds[0] {
            margins.push(Margin::new(
                Eqn::MinimumInletFlow,
                None,
                ports.m_in_kg_s - R::from_f64(limit),
                s.flow,
                Unit::KilogramPerSecond,
                Role::Check,
            ));
        }
        margins.push(Margin::new(
            Eqn::NonnegativeDeliveredFlow,
            None,
            net,
            s.flow,
            Unit::KilogramPerSecond,
            Role::Check,
        ));

        margins
    }

    fn command_row<R: Real>(
        margins: &[Margin<'_, R>],
        delivered: R,
        method: NcpMethod,
        residuals: &mut [R],
    ) -> Result<StationEquation, StationError> {
        let mut active = margins[0];
        let mut control = active.normalized();
        for candidate in margins
            .iter()
            .copied()
            .skip(1)
            .filter(|m| m.role == Role::Control)
        {
            if candidate.normalized().value() < active.normalized().value() {
                active = candidate;
            }
            control = method.lower_bound(control, candidate.normalized());
        }
        residuals[0] = -method.lower_bound(delivered, -control);
        if residuals.iter().any(|r| !r.value().is_finite())
            || margins.iter().any(|m| !m.normalized().value().is_finite())
        {
            return Err(StationError::Invalid(
                "nonfinite station equations or margins",
            ));
        }
        Ok(active.equation)
    }

    fn setpoint_margin<'a, R: Real>(
        &self,
        setpoint: &'a StationSetpoint,
        detailed: Option<&PreparedService>,
        ports: StationPorts<R>,
        local: &[R],
    ) -> Result<Margin<'a, R>, StationError> {
        use StationMarginUnit as Unit;
        let s = self.scales;
        // Section 5.3 of `10-organes-pilotes.md`: `w` scales the distance of the target from the
        // neutral one (no head). Absent and one keep the unscaled expressions, bit for bit.
        let ramp = detailed.and_then(|s| s.parameters.ramp_fraction);
        if ramp.is_some() && matches!(setpoint, StationSetpoint::SpeedPerS { .. }) {
            return Err(StationError::Invalid("ramp fraction with a speed setpoint"));
        }
        let w = ramp.filter(|w| *w != 1.0).map(R::from_f64);
        let (subject, value, scale, unit) = match setpoint {
            StationSetpoint::OutletPressurePaAbs { value } => (
                None,
                match w {
                    None => R::from_f64(value.pascals()) - ports.p_out_pa_abs,
                    Some(w) => {
                        ports.p_in_pa_abs + w * (R::from_f64(value.pascals()) - ports.p_in_pa_abs)
                            - ports.p_out_pa_abs
                    }
                },
                s.pressure,
                Unit::Pascal,
            ),
            StationSetpoint::InletPressurePaAbs { value } => (
                None,
                match w {
                    None => ports.p_in_pa_abs - R::from_f64(value.pascals()),
                    Some(w) => {
                        ports.p_in_pa_abs
                            - (ports.p_out_pa_abs
                                + w * (R::from_f64(value.pascals()) - ports.p_out_pa_abs))
                    }
                },
                s.pressure,
                Unit::Pascal,
            ),
            StationSetpoint::InletMassFlowKgS { value } => (
                None,
                match w {
                    None => R::from_f64(value.kg_per_second()) - ports.m_in_kg_s,
                    Some(w) => w * R::from_f64(value.kg_per_second()) - ports.m_in_kg_s,
                },
                s.flow,
                Unit::KilogramPerSecond,
            ),
            StationSetpoint::PressureRatio { value } => {
                if !value.is_finite() || *value < 1.0 {
                    return Err(StationError::Invalid("pressure ratio setpoint"));
                }
                (
                    None,
                    match w {
                        None => R::from_f64(*value) * ports.p_in_pa_abs - ports.p_out_pa_abs,
                        Some(w) => {
                            (R::from_f64(1.0) + w * R::from_f64(*value - 1.0)) * ports.p_in_pa_abs
                                - ports.p_out_pa_abs
                        }
                    },
                    s.pressure,
                    Unit::Pascal,
                )
            }
            StationSetpoint::SpeedPerS { machine_id, value } => {
                let service =
                    detailed.ok_or(StationError::Invalid("speed target without a machine"))?;
                let index = service
                    .configuration
                    .machines
                    .iter()
                    .position(|m| m.id == *machine_id)
                    .ok_or_else(|| StationError::UnknownMachine(machine_id.clone()))?;
                (
                    Some(machine_id.as_str()),
                    R::from_f64(*value) - local[service.layout.speeds[index]],
                    service.configuration.machines[index].speed_scale,
                    Unit::RevolutionPerSecond,
                )
            }
        };
        Ok(Margin::new(
            StationEquation::Setpoint,
            subject,
            value,
            scale,
            unit,
            Role::Control,
        ))
    }
}

#[cfg(all(test, feature = "nlp-ipopt"))]
mod tests {
    use super::*;
    use crate::{
        elements::pipe::IsothermalGas,
        gas::{
            composition::{Component, Composition},
            eos::IdealGas,
        },
        network::Element,
        units::Temperature,
    };
    use serde_json::json;

    /// The NLP sizes each station block from its start point: the rows of the compression
    /// domain must not depend on whether the drive runs (shaft power > 0) or not.
    #[test]
    fn compression_domain_keeps_its_rows_whether_the_drive_runs_or_not() {
        let element: Element = serde_json::from_value(json!({
            "kind":"compressor_station","id":"station","from":"a","to":"b",
            "gas_cooler_existing":false,"limits":{},
            "equipment":{"recycle_installed":false,
                "compressors":[{"kind":"piston","id":"u","drive_id":"d",
                    "speed_bounds_per_s":{"min":1.0,"max":30.0},
                    "operating_volume_m3":0.1,"max_torque_nm":1e7,
                    "max_compression_ratio":4.0,"adiabatic_efficiency":0.8}],
                "drives":[{"id":"d","kind":"electric_motor",
                    "max_power_coefficients":[10000.0,0.0,0.0],
                    "max_power_measurements":[],"energy_consumption_measurements":[]}],
                "configurations":[{"id":"run","stages":[{"number":1,"parallel_units":
                    [{"compressor_id":"u","nominal_speed_per_s":4.0}]}]}]}
        }))
        .unwrap();
        let command: StationControl = serde_json::from_value(json!({
            "command":"in_service","configuration_id":"run",
            "setpoint":{"quantity":"inlet_pressure_pa_abs","value":3e6},
            "electric_efficiency":{"d":1.0},"fixed_machine_speed_per_s":{}
        }))
        .unwrap();
        let law =
            StationLaw::prepare(&element, &command, StationScales::new(1e6, 8.0).unwrap())
                .unwrap();
        let eos = IdealGas::with_specific_gas_constant(1750.0, 500.0).unwrap();
        let composition = Composition::pure(Component::Methane);
        let gas = IsothermalGas::new(
            &eos,
            &composition,
            Temperature::from_kelvin(300.0).unwrap(),
        );
        let count = |mass: f64, speed: f64| {
            let ports = StationPorts {
                p_in_pa_abs: 3e6,
                p_out_pa_abs: 3.4e6,
                m_in_kg_s: mass,
            };
            let mut local = law.initial_values(ports);
            let index = law
                .unknowns()
                .iter()
                .position(|u| u.id == "machine/u/speed")
                .unwrap();
            local[index] = speed;
            let domain = law.compression_domain(ports, &local, &gas).unwrap();
            let power = domain
                .margins
                .iter()
                .filter(|(equation, _)| *equation == StationEquation::MaximumPower)
                .count();
            (domain.margins.len(), power)
        };
        let off = count(0.0, 0.0);
        let on = count(5.0, 4.0);
        assert_eq!(off, on);
        assert_eq!(on.1, 1);
    }
}
