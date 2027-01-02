//! A prepared series/parallel connection with an explicit load allocation.

use crate::network::{
    Compressor, CompressorKind, Drive, StationEquipment, StationService, StationSetpoint,
};

use super::drive::DriveLaw;
use super::law::StationError;
use super::piston::Piston;
use super::turbo::TurboMap;

#[derive(Debug)]
pub(super) struct Configuration {
    pub id: String,
    pub stages: Vec<Stage>,
    pub machines: Vec<Machine>,
    pub drives: Vec<DriveGroup>,
    pub allocation: Vec<Allocation>,
}

#[derive(Debug)]
pub(super) struct Stage {
    pub number: usize,
    pub members: Vec<usize>,
}

#[derive(Debug)]
pub(super) struct Machine {
    pub id: String,
    pub law: MachineLaw,
    pub nominal_speed: f64,
    pub speed_scale: f64,
    pub identical_on_shaft: Option<usize>,
}

#[derive(Debug)]
pub(super) enum MachineLaw {
    Turbo(TurboMap),
    Piston {
        nominal: Piston,
        efficiency: f64,
        displacement_m3: f64,
        min_speed: f64,
        max_speed: f64,
        torque_cap: Option<f64>,
        ratio_cap: Option<f64>,
        reduced_flow: Option<f64>,
    },
}

#[derive(Debug)]
pub(super) struct DriveGroup {
    pub law: DriveLaw,
    pub members: Vec<usize>,
}

#[derive(Debug)]
pub(super) enum Allocation {
    FixedSpeed { unit: usize, speed: f64 },
    CommonShaft { first: usize, other: usize },
    EqualFlow { first: usize, other: usize },
}

impl Configuration {
    pub fn prepare(
        equipment: &StationEquipment,
        service: &StationService,
    ) -> Result<Self, StationError> {
        let config = equipment
            .configurations
            .iter()
            .find(|c| c.id == service.configuration_id)
            .ok_or_else(|| StationError::UnknownConfiguration(service.configuration_id.clone()))?;
        let mut ordered: Vec<_> = config.stages.iter().collect();
        ordered.sort_by_key(|stage| stage.number);
        if ordered.is_empty() || ordered.windows(2).any(|s| s[0].number == s[1].number) {
            return Err(StationError::Invalid("configuration stages"));
        }

        let mut stages = Vec::new();
        let mut records: Vec<(&Compressor, &Drive, usize)> = Vec::new();
        let mut machines = Vec::new();
        let mut drives: Vec<DriveGroup> = Vec::new();
        for stage in ordered {
            if stage.parallel_units.is_empty() {
                return Err(StationError::Invalid("empty parallel stage"));
            }
            let mut members = Vec::with_capacity(stage.parallel_units.len());
            for unit in &stage.parallel_units {
                let record = equipment
                    .compressors
                    .iter()
                    .find(|m| m.id == unit.compressor_id)
                    .ok_or_else(|| StationError::UnknownMachine(unit.compressor_id.clone()))?;
                if records.iter().any(|(m, _, _)| m.id == record.id) {
                    return Err(StationError::Invalid(
                        "machine belongs to more than one stage position",
                    ));
                }
                let index = machines.len();
                let drive = equipment
                    .drives
                    .iter()
                    .find(|d| d.id == record.drive_id)
                    .ok_or_else(|| StationError::UnknownDrive(record.drive_id.clone()))?;
                if let Some(group) = drives.iter_mut().find(|g| g.law.id() == drive.id) {
                    group.members.push(index);
                } else {
                    drives.push(DriveGroup {
                        law: DriveLaw::from_catalogue(drive)?,
                        members: vec![index],
                    });
                }
                let speed = service
                    .fixed_machine_speed_per_s
                    .get(&record.id)
                    .copied()
                    .or(unit.nominal_speed_per_s);
                machines.push(Machine::prepare(record, speed)?);
                records.push((record, drive, stages.len()));
                members.push(index);
            }
            stages.push(Stage {
                number: stage.number,
                members,
            });
        }

        for machine_id in service.fixed_machine_speed_per_s.keys() {
            if !machines.iter().any(|m| m.id == *machine_id) {
                return Err(StationError::UnknownMachine(machine_id.clone()));
            }
        }
        let targeted = if let StationSetpoint::SpeedPerS { machine_id, value } = &service.setpoint {
            let unit = machines
                .iter()
                .position(|m| m.id == *machine_id)
                .ok_or_else(|| StationError::UnknownMachine(machine_id.clone()))?;
            if !value.is_finite() || *value <= 0.0 {
                return Err(StationError::Invalid("speed setpoint"));
            }
            Some(unit)
        } else {
            None
        };
        let mut allocation = Vec::new();
        let mut free = Vec::new();
        for drive in &drives {
            let first = drive.members[0];
            let mut fixed = None;
            for (position, &unit) in drive.members.iter().enumerate() {
                let (sample, _, stage) = records[unit];
                machines[unit].identical_on_shaft =
                    drive.members[..position].iter().copied().find(|&other| {
                        let (reference, _, placement) = records[other];
                        stage == placement
                            && sample.machine == reference.machine
                            && sample.speed_bounds_per_s == reference.speed_bounds_per_s
                    });
                if let Some(&speed) = service.fixed_machine_speed_per_s.get(&machines[unit].id) {
                    if !(speed.is_finite() && speed > 0.0) || fixed.is_some_and(|n| n != speed) {
                        return Err(StationError::Invalid(
                            "conflicting speed settings on one shaft",
                        ));
                    }
                    fixed = Some(speed);
                }
                if unit != first {
                    allocation.push(Allocation::CommonShaft { first, other: unit });
                }
            }
            if let Some(speed) = fixed {
                if targeted.is_some_and(|unit| drive.members.contains(&unit)) {
                    return Err(StationError::Invalid(
                        "speed setpoint duplicates a fixed shaft command",
                    ));
                }
                for &unit in &drive.members {
                    machines[unit].nominal_speed = speed;
                }
                allocation.push(Allocation::FixedSpeed { unit: first, speed });
            } else {
                free.push(drive);
            }
        }
        if free.is_empty() {
            return Err(StationError::Invalid(
                "no shaft available for the station setpoint",
            ));
        }
        let first = free[0].members[0];
        let (reference, reference_drive, stage) = records[first];
        let symmetric = |unit: usize| {
            let (sample, drive, placement) = records[unit];
            placement == stage
                && sample.speed_bounds_per_s == reference.speed_bounds_per_s
                && sample.machine == reference.machine
                && drive.kind == reference_drive.kind
                && drive.max_power_coefficients == reference_drive.max_power_coefficients
        };
        if free.len() > 1 {
            if free
                .iter()
                .any(|group| group.members.len() != 1 || !symmetric(group.members[0]))
            {
                return Err(StationError::UndeterminedLoadSharing(config.id.clone()));
            }
            for group in &free[1..] {
                allocation.push(Allocation::EqualFlow {
                    first,
                    other: group.members[0],
                });
            }
        }
        debug_assert_eq!(allocation.len() + 1, machines.len());
        Ok(Self {
            id: config.id.clone(),
            stages,
            machines,
            drives,
            allocation,
        })
    }
}

impl Machine {
    fn prepare(record: &Compressor, nominal_speed: Option<f64>) -> Result<Self, StationError> {
        let [Some(lo), Some(hi)] = [record.speed_bounds_per_s.min, record.speed_bounds_per_s.max]
        else {
            return Err(StationError::Invalid("machine speed bounds"));
        };
        let nominal_speed = nominal_speed.unwrap_or(lo + 0.5 * (hi - lo));
        if !(nominal_speed.is_finite() && nominal_speed > 0.0 && hi.is_finite() && hi > 0.0) {
            return Err(StationError::Invalid("machine speed initial value"));
        }
        let law = match record.machine {
            CompressorKind::Turbo { .. } => MachineLaw::Turbo(TurboMap::new(record)?),
            CompressorKind::Piston {
                adiabatic_efficiency,
                operating_volume_m3,
                max_torque_nm,
                max_compression_ratio,
                additional_volume_flow_reduction,
                ..
            } => MachineLaw::Piston {
                nominal: Piston::new(record)?,
                efficiency: adiabatic_efficiency
                    .ok_or(StationError::Invalid("piston efficiency"))?,
                displacement_m3: operating_volume_m3,
                min_speed: lo,
                max_speed: hi,
                torque_cap: (max_torque_nm > 0.0).then_some(max_torque_nm),
                ratio_cap: max_compression_ratio,
                reduced_flow: additional_volume_flow_reduction,
            },
        };
        Ok(Self {
            id: record.id.clone(),
            nominal_speed,
            speed_scale: hi,
            identical_on_shaft: None,
            law,
        })
    }
}
