//! Compression work of a station, its operating margins and its command equation.

use super::*;

impl StationLaw {
    pub(super) fn compress<'a, R: Real, E: Eos + ?Sized>(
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
                let outlet_t = gas.discharge_temperature(inlet, outlet_p, efficiency)?;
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

    pub(super) fn port_margins<'a, R: Real>(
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

    pub(super) fn command_row<R: Real>(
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

    pub(super) fn setpoint_margin<'a, R: Real>(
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
