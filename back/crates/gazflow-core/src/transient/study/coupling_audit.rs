//! Optional check of a candidate stage by fresh advection from its accepted origin.

use std::collections::BTreeMap;

use super::{Element, SpanFlows, SteadyConfig, TransientState, TransientStepper, quality};
use crate::elements::pipe::cross_section;
use crate::gas::composition::COMPONENT_COUNT;
use crate::transient::CompensatedSum;

/// Absolute molar scale (10 ppm), independent of the relative density scale.
const REPLAY_MOLE_FRACTION_TOLERANCE: f64 = 1e-5;

/// Local stepper experiment for predicted coupling. Record separately from the model stamp.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CouplingReplay {
    /// Production iteration, without any extra transport or EOS calls.
    #[default]
    Off,
    /// Observe candidate stages without influencing the solve.
    Audit,
    /// Require agreement with a fresh prediction in pipe cells before accepting the stage.
    Correct,
}

/// One observation of the predicted gas used in an implicit hydraulic solve.
#[derive(Debug)]
pub struct StageCouplingAudit {
    /// Replay policy used to obtain this observation.
    pub mode: CouplingReplay,
    /// Absolute temperature limit from the step controller, in K.
    pub temperature_tolerance_k: f64,
    /// Physical time from the accepted origin, in seconds.
    pub span_seconds: f64,
    /// Number of flow corrections after the first prediction.
    pub corrections: usize,
    /// Displacement times ideal density contrast, used to stop the iteration.
    pub stopping_indicator: f64,
    /// Replay errors are diagnostic in Audit mode and reject the stage in Correct mode.
    pub residual: Result<CouplingResidual, String>,
}

/// Absolute differences between the stage field and a fresh prediction with
/// the solved span-mean flows. Maxima cover pipe cells only. EOS properties
/// use both solved end pressures of each cell, before storage offsets.
#[derive(Debug, Default)]
pub struct CouplingResidual {
    /// Maximum per GERG component, or per source slot for global gas.
    pub mole_fraction: [f64; COMPONENT_COUNT],
    /// Maximum cell temperature difference, in K.
    pub temperature_k: f64,
    /// Maximum specific enthalpy difference, in J/kg.
    pub enthalpy_j_kg: f64,
    /// Maximum density difference divided by the replay density.
    pub relative_density: f64,
    /// Pipe ends at which the last prediction and replay have opposite flow signs.
    pub reversed_ports: usize,
}

/// Ideal-gas consistency in one equal-volume hydraulic cell. Positive
/// defects mean that the hydraulic pressure exceeds the parcel integral.
#[derive(Clone, Copy, Debug)]
pub struct CellPressureAudit {
    /// Mean hydraulic pressure minus the integral of parcel m R T per volume.
    pub defect_pa: f64,
    /// Mass-weighted covariance of specific R and temperature times mass / volume.
    /// Adding this to the defect compares with a product of separate means.
    pub covariance_pa: f64,
    /// More than one parcel composition overlaps this cell.
    pub heterogeneous: bool,
}

impl TransientStepper<'_, '_> {
    fn ideal_pressure_eos(&self) -> Result<crate::gas::eos::EosSpecification, String> {
        let config = &self.config.hydraulic;
        config
            .eos
            .specification()
            .filter(|spec| spec.model() == crate::options::EosModel::IdealGas)
            .filter(|_| config.source_gas.is_none() && config.thermal.is_some())
            .ok_or_else(|| {
                "pressure closure requires ideal gas with thermal molecular transport".into()
            })
    }

    /// Resolve the signed pressure defect in each cell of an accepted state
    /// from this study, in pipe order. Map parcel boundaries by normalized
    /// mass as in transport. The covariance describes unresolved composition
    /// and temperature structure. It is not a pressure correction.
    pub fn ideal_cell_pressure_audit(
        &self,
        state: &TransientState,
    ) -> Result<BTreeMap<String, Vec<CellPressureAudit>>, String> {
        let eos = self.ideal_pressure_eos()?;
        let gas = state.quality.as_ref().ok_or("missing parcel state")?;
        let mut result = BTreeMap::new();
        for element in &self.network.elements {
            let Element::Pipe {
                link,
                diameter_m,
                length_m,
                ..
            } = element
            else {
                continue;
            };
            let id = &link.id;
            let stocks = quality::cell_stocks(state, element)?;
            let linepack = stocks.iter().sum::<f64>();
            let column = gas
                .transport
                .columns()
                .get(id)
                .ok_or_else(|| format!("{id}: missing parcels"))?;
            let mass = column.mass_kg();
            let balance = gas
                .pipe_linepack_error_kg
                .get(id)
                .ok_or_else(|| format!("{id}: missing inventory balance"))?;
            if !(mass > 0.
                && linepack.is_finite()
                && (mass - linepack - balance).abs() <= 64. * f64::EPSILON * linepack)
            {
                return Err(format!(
                    "{id}: inconsistent hydraulic and transport inventories"
                ));
            }
            let volume =
                cross_section(diameter_m.metres()) * (length_m.metres() / stocks.len() as f64);
            let mut rows = Vec::with_capacity(stocks.len());
            let mut scan = column.scan();
            let (mut left, mut cumulative) = (0., 0.);
            for (stock, pair) in stocks.into_iter().zip(state.pipes[id].windows(2)) {
                cumulative += stock;
                let right = (cumulative / linepack) * mass;
                let mut rt = CompensatedSum::default();
                let mut r = CompensatedSum::default();
                let mut t = CompensatedSum::default();
                let mut m = CompensatedSum::default();
                let mut first = None;
                let mut heterogeneous = false;
                scan.visit_interval(left, right, |parcel, dm| {
                    let temp = parcel.temperature().ok_or("missing temperature")?;
                    let product = eos
                        .ideal_isothermal_coefficient(temp, &parcel.composition)
                        .ok_or("expected ideal gas")?;
                    let k = temp.kelvin();
                    m.add(dm);
                    rt.add(dm * product);
                    r.add(dm * (product / k));
                    t.add(dm * k);
                    heterogeneous |= *first.get_or_insert(parcel.composition) != parcel.composition;
                    Ok(())
                })
                .map_err(|why| format!("{id}[{}]: {why}", rows.len() + 1))?;
                let [a, b] = [pair[0].pressure_pa_abs, pair[1].pressure_pa_abs];
                let defect_pa = 0.5 * a + 0.5 * b - rt.value() / volume;
                let covariance_pa = (rt.value() - r.value() * (t.value() / m.value())) / volume;
                if !(a > 0. && b > 0. && defect_pa.is_finite() && covariance_pa.is_finite()) {
                    return Err(format!("{id}: invalid cell pressure audit"));
                }
                rows.push(CellPressureAudit {
                    defect_pa,
                    covariance_pa,
                    heterogeneous,
                });
                left = right;
            }
            result.insert(id.clone(), rows);
        }
        Ok(result)
    }

    /// Signed volume-mean pressure defects (Pa) by pipe in an accepted
    /// thermal state from this study. Subtract the ideal-gas parcel integral
    /// Σ m R T / V from the hydraulic box mean. Includes storage, averaging
    /// and transport effects, which can cancel within a pipe.
    ///
    /// Requires explicit molecular compositions and ideal gas. No solve,
    /// replay or modification of the accepted state is performed.
    pub fn ideal_pressure_defects_pa(
        &self,
        state: &TransientState,
    ) -> Result<BTreeMap<String, f64>, String> {
        let eos = self.ideal_pressure_eos()?;
        let columns = state
            .quality
            .as_ref()
            .ok_or("missing parcel state")?
            .transport
            .columns();
        let mut defects = BTreeMap::new();
        for element in &self.network.elements {
            let Element::Pipe {
                link,
                diameter_m,
                length_m,
                ..
            } = element
            else {
                continue;
            };
            let id = &link.id;
            let points = state
                .pipes
                .get(id)
                .filter(|points| points.len() >= 2)
                .ok_or_else(|| format!("{id}: missing pressure profile"))?;
            let mut pressure = CompensatedSum::default();
            for pair in points.windows(2) {
                let [a, b] = [pair[0].pressure_pa_abs, pair[1].pressure_pa_abs];
                if !(a > 0.0 && b > 0.0) {
                    return Err(format!("{id}: invalid absolute pressure"));
                }
                pressure.add(0.5 * a + 0.5 * b);
            }
            let column = columns
                .get(id)
                .ok_or_else(|| format!("{id}: missing parcels"))?;
            let mut integral = CompensatedSum::default();
            for parcel in column.parcels() {
                let t = parcel
                    .temperature()
                    .ok_or_else(|| format!("{id}: missing temperature"))?;
                let rt = eos
                    .ideal_isothermal_coefficient(t, &parcel.composition)
                    .ok_or_else(|| format!("{id}: expected ideal gas"))?;
                integral.add(parcel.mass_kg * rt);
            }
            let volume = cross_section(diameter_m.metres()) * length_m.metres();
            let defect = pressure.value() / (points.len() - 1) as f64 - integral.value() / volume;
            if !defect.is_finite() {
                return Err(format!("{id}: nonfinite pressure defect"));
            }
            defects.insert(id.clone(), defect);
        }
        Ok(defects)
    }

    /// Change the policy and discard prior observations. This only affects
    /// predicted stages of subsequent direct `euler` and `tr_bdf2` calls.
    pub fn set_coupling_replay(&mut self, mode: CouplingReplay) {
        self.coupling_replay = mode;
        self.coupling_audit.clear();
    }

    /// Observations of the last direct step, in solve order. A span can repeat
    /// after a failed field check. A rejected step can leave partial results.
    pub fn coupling_audit(&self) -> &[StageCouplingAudit] {
        &self.coupling_audit
    }
}

impl StageCouplingAudit {
    /// Whether all three pipe-field checks passed, independently of replay mode.
    /// A replay error always yields false.
    pub fn within_limits(&self) -> bool {
        self.residual.as_ref().is_ok_and(|d| {
            d.relative_density <= super::coupling::COUPLING_TOLERANCE
                && d.temperature_k <= self.temperature_tolerance_k
                && d.mole_fraction
                    .iter()
                    .all(|&x| x <= REPLAY_MOLE_FRACTION_TOLERANCE)
        })
    }
}

impl CouplingResidual {
    pub(super) fn measure(
        config: &SteadyConfig<'_>,
        solved: &TransientState,
        predicted: &quality::GasField<'_>,
        replay: &quality::GasField<'_>,
        used: &SpanFlows,
        realized: &SpanFlows,
    ) -> Result<Self, String> {
        let mut defect = Self::default();
        for (id, points) in &solved.pipes {
            let before = used.ports.element_ports_kg_s[id];
            let after = realized.ports.element_ports_kg_s[id];
            for (a, b) in before.into_iter().zip(after) {
                if (a < 0.0 && b > 0.0) || (a > 0.0 && b < 0.0) {
                    defect.reversed_ports += 1;
                }
            }
            for (index, ends) in points.windows(2).enumerate() {
                let left = &predicted.elements[id][index];
                let right = &replay.elements[id][index];
                let x = left.composition.mixture.fractions();
                let y = right.composition.mixture.fractions();
                for (peak, (a, b)) in defect.mole_fraction.iter_mut().zip(x.iter().zip(y)) {
                    *peak = peak.max((a - b).abs());
                }
                let dt = left.temperature.kelvin() - right.temperature.kelvin();
                defect.temperature_k = defect.temperature_k.max(dt.abs());
                let evaluate = |cell: &quality::LocalGas| {
                    let gas =
                        quality::initial_pipe_gas(config, &cell.composition, cell.temperature)?;
                    let at = |i: usize| {
                        let p = ends[i].pressure_pa_abs;
                        let mut values = gas.density(p)
                            .map_err(|why| format!("{id}[{index}]: {why}"))?.1;
                        if let Some(t) = cell.volume_temperature {
                            let storage = quality::initial_pipe_gas(config, &cell.composition, t)?;
                            values.density_kg_m3 = storage.density_only(p)
                                .map_err(|why| format!("{id}[{index}]: {why}"))?;
                        }
                        Ok::<_, String>(values)
                    };
                    Ok::<_, String>([at(0)?, at(1)?])
                };
                for (a, b) in evaluate(left)?.into_iter().zip(evaluate(right)?) {
                    let dh = (a.enthalpy_j_kg - b.enthalpy_j_kg).abs();
                    let drho = (a.density_kg_m3 - b.density_kg_m3).abs() / b.density_kg_m3;
                    if !(dh.is_finite() && drho.is_finite()) {
                        return Err(format!("{id}[{index}]: invalid coupling residual"));
                    }
                    defect.enthalpy_j_kg = defect.enthalpy_j_kg.max(dh);
                    defect.relative_density = defect.relative_density.max(drho);
                }
            }
        }
        Ok(defect)
    }
}
