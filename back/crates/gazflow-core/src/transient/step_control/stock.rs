//! Instrumentation du banc 1590. La session emprunte ses entrées en lecture seule.
//! Aucune sérialisation des facteurs, aucune importation d'un état externe.
use super::*;
use crate::{
    options::PipeStorage,
    result::Fingerprint,
    steady::newton::TransientLinearCache,
};
use serde_json::Value;

pub(super) const CUT: f64 = 82_800.;
const END: f64 = 86_400.;

pub(super) struct Point {
    pub last: TimedSample,
    pub proposed: f64,
    pub seconds: f64,
    pub stages: u32,
    pub accepted: usize,
    pub rejected: u32,
    pub diagnostics: TransientDiagnostics,
    pub cache: TransientLinearCache,
}

/// Whole-day counters. Only newly computed samples are sent to the observer.
#[derive(Debug, Serialize)]
pub struct StockReport {
    pub accepted: usize,
    pub rejected: u32,
    pub stages: u32,
    pub reductions: Vec<StepReduction>,
    pub last_s: f64,
}

/// Work performed in this invocation, excluding previously accepted steps.
#[derive(Debug, Serialize)]
pub struct StockWork {
    inputs_sha256: Option<Fingerprint>,
    checkpoint: Option<CheckpointEvidence>,
    pub reused_steps: usize,
    pub solved_stages: u32,
}

#[derive(Debug, Serialize)]
struct CheckpointEvidence {
    sha256: Fingerprint,
    time_s: f64,
    stages: u32,
    accepted: usize,
    rejected: u32,
    last_step_s: f64,
    proposed_s: f64,
}

impl Point {
    fn evidence(&self) -> Result<CheckpointEvidence, serde_json::Error> {
        let bytes = serde_json::to_vec(&(
            &self.last, &self.last.values.exit_mass_kg, self.proposed, self.seconds,
            self.stages, self.accepted, self.rejected, &self.diagnostics,
        ))?;
        Ok(CheckpointEvidence {
            sha256: Fingerprint::from_bytes(&bytes),
            time_s: self.last.time_s,
            stages: self.stages,
            accepted: self.accepted,
            rejected: self.rejected,
            last_step_s: self.seconds,
            proposed_s: self.proposed,
        })
    }
}

/// Session C05, limitée à l'observateur des pas du banc de stock.
pub struct StockPrefix<'a, 'study> {
    network: &'a Network,
    config: &'a TransientConfig<'study>,
    initial: &'a TransientState,
    inputs: Option<Fingerprint>,
    point: Option<Point>,
}

fn program(schedule: &BoundarySchedule) -> Option<Value> {
    let knots = schedule.knots();
    if knots.len() != 25 || !schedule.conditional_events().is_empty()
        || !schedule.injection_composition_knots().is_empty()
        || !schedule.injection_temperature_knots().is_empty()
        || knots.iter().enumerate().any(|(i, k)| {
            k.time_s != i as f64 * 3600.
                || (i > 0 && k.transition != super::super::Transition::Linear)
        })
    {
        return None;
    }
    // Conserver toutes les commandes et transitions, y compris les débits de 24 h.
    let mut value = serde_json::to_value(schedule).ok()?;
    if value.get("left_limits").is_some() {
        return None;
    }
    value["knots"][24]["conditions"]["pressure_pa_abs"].as_object_mut()?.remove("source_11")?;
    Some(value)
}

fn inputs(
    network: &Network,
    initial: &TransientState,
    stamp: &ModelStamp,
    output_times_s: &Option<Vec<f64>>,
    schedule: &BoundarySchedule,
) -> Option<Fingerprint> {
    let options = stamp.solver_options();
    if stamp.model_options().pipe_storage != PipeStorage::ThermalRelaxation
        || options.integrator != Integrator::TrBdf2 || options.step_control.adaptive
        || options.step_control.max_seconds != 75.
    {
        return None;
    }
    let bytes = serde_json::to_vec(&(
        network, initial, stamp.model_options(), stamp.eos_evaluation(),
        options, output_times_s, program(schedule)?,
    )).ok()?;
    Some(Fingerprint::from_bytes(&bytes))
}

impl<'a, 'study> StockPrefix<'a, 'study> {
    /// Le réseau, les propriétés physiques et l'état initial restent empruntés
    /// au même calcul permanent pendant toute la durée de la session.
    pub fn new(network: &'a Network, config: &'a TransientConfig<'study>, initial: &'a TransientState) -> Self {
        Self { network, config, initial, inputs: None, point: None }
    }

    /// Une incompatibilité fait recalculer la journée courante depuis zéro.
    /// L'observateur reçoit les seuls pas recalculés. En cas de reprise,
    /// les `reused_steps` premières observations sont celles du témoin.
    pub fn run(
        &mut self,
        schedule: &BoundarySchedule,
        stamp: ModelStamp,
        mut observe: impl FnMut(&TimedSample),
    ) -> Result<(StockReport, StockWork), SolveError> {
        let cfg = self.config;
        let eligible = self.network.nodes.len() == 4197
            && cfg.prefix.is_none() && cfg.retain_outputs_only
            && cfg.step_windows.is_empty() && cfg.initial_step_s.is_none()
            && cfg.post_jump.is_none()
            && self.initial.quality.is_some() && cfg.hydraulic.thermal.is_none();
        let key = if eligible {
            inputs(self.network, self.initial, &stamp, &cfg.output_times_s, schedule)
        } else {
            None
        };
        let compatible = key.is_some() && (self.inputs.is_none() || self.inputs == key);
        if self.inputs.is_none() {
            self.inputs = key;
        }
        // Publish a snapshot only after successful integration and evidence
        // collection. An interrupted observer must not leave a partial baseline.
        let mut snapshot = self.point.take();
        let reused = snapshot.as_ref().filter(|_| compatible);
        let reused_steps = reused.map_or(0, |p| p.accepted);
        let reused_stages = reused.map_or(0, |p| p.stages);
        let mut diagnostics = TransientDiagnostics::default();
        let series = integrate_inner(
            self.network, schedule, cfg, self.initial, END, stamp, ThermalGrowth::Standard,
            |_, sample, _| { observe(sample); true }, &mut diagnostics,
            compatible.then_some(&mut snapshot),
        )?.expect("unconditional observer");
        let point = snapshot.as_ref().filter(|_| compatible);
        let checkpoint = point.map(Point::evidence).transpose()
            .map_err(|why| ill_posed(&series.model_stamp, why, vec![]))?;
        let work = StockWork {
            inputs_sha256: self.inputs.clone().filter(|_| compatible),
            checkpoint,
            reused_steps,
            solved_stages: series.implicit_stages - reused_stages,
        };
        self.point = snapshot;
        Ok((StockReport {
            accepted: series.accepted_steps,
            rejected: series.rejected_steps,
            stages: series.implicit_stages,
            reductions: series.step_reductions,
            last_s: series.samples.last().expect("completed day").time_s,
        }, work))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        options::{ModelOptions, SolverOptions},
        result::EosEvaluation,
        transient::{BoundaryKnot, Transition},
        units::{MassFlow, Pressure},
    };

    fn knots() -> Vec<BoundaryKnot> {
        (0..=24).map(|h| {
            let mut conditions = SimulationConditions::default();
            conditions.pressure_pa_abs.insert("source_11".into(), Pressure::from_pascals(5e6).unwrap());
            conditions.mass_injection_kg_s.insert("source_2".into(), MassFlow::from_kg_per_second(3.).unwrap());
            BoundaryKnot {
                time_s: h as f64 * 3600., conditions,
                transition: if h == 0 { Transition::Hold } else { Transition::Linear },
            }
        }).collect()
    }

    #[test]
    fn only_final_source_pressure_is_free() {
        let mut knots = knots();
        let key = |k: &[BoundaryKnot]| program(&BoundarySchedule::new(k.to_vec()).unwrap());
        let original = key(&knots).unwrap();
        knots[24].conditions.pressure_pa_abs.insert("source_11".into(), Pressure::from_pascals(6e6).unwrap());
        assert_eq!(key(&knots).unwrap(), original);
        let mut changed = knots.clone();
        changed[23].conditions.pressure_pa_abs.insert("source_11".into(), Pressure::from_pascals(6e6).unwrap());
        assert_ne!(key(&changed).unwrap(), original);
        knots[24].conditions.mass_injection_kg_s.insert("source_2".into(), MassFlow::from_kg_per_second(4.).unwrap());
        assert_ne!(key(&knots).unwrap(), original);
        assert!(key(&knots[..24]).is_none());
        let left = knots.iter().map(|k| k.conditions.clone()).collect();
        let extra = BoundarySchedule::with_left_limits(knots.clone(), left).unwrap();
        assert!(program(&extra).is_none());
        knots[24].transition = Transition::Hold;
        assert!(key(&knots).is_none());
    }

    #[test]
    fn changed_state_settings_and_grid_are_not_reused() {
        let network = Network { nodes: vec![], elements: vec![], gas_sources: Default::default() };
        let mut initial: TransientState = serde_json::from_value(serde_json::json!({
            "pressure_pa_abs": {}, "pipes": {}, "element_inlet_flow_kg_s": {}
        })).unwrap();
        let plan = BoundarySchedule::new(knots()).unwrap();
        let stamp = |solver| ModelStamp::new(
            ModelOptions::default(), solver, Fingerprint::from_bytes(b"network"),
            Fingerprint::from_bytes(b"plan"), EosEvaluation::Direct,
        ).unwrap();
        let mut solver = SolverOptions {
            integrator: Integrator::TrBdf2,
            step_control: StepControl { adaptive: false, max_seconds: 75., ..Default::default() },
            ..Default::default()
        };
        let original = inputs(&network, &initial, &stamp(solver), &None, &plan);
        assert!(original.is_some());
        assert_ne!(inputs(&network, &initial, &stamp(solver), &Some(vec![CUT]), &plan), original);
        initial.cumulative_boundary_mass_kg = 1.;
        assert_ne!(inputs(&network, &initial, &stamp(solver), &None, &plan), original);
        initial.cumulative_boundary_mass_kg = 0.;
        solver.relative_tolerance *= 0.1;
        assert_ne!(inputs(&network, &initial, &stamp(solver), &None, &plan), original);
        solver.step_control.adaptive = true;
        assert!(inputs(&network, &initial, &stamp(solver), &None, &plan).is_none());
        solver.step_control.adaptive = false;
        solver.step_control.max_seconds = 37.5;
        assert!(inputs(&network, &initial, &stamp(solver), &None, &plan).is_none());
    }

    #[test]
    fn resumed_suffix_matches_cold_parcels_and_controller() {
        use crate::{
            elements::pipe::PipeFriction,
            gas::{
                calorific::{CombustionTemperature, MeteringTemperature},
                composition::{Component, Composition},
                eos::IdealGas,
            },
            options::EosModel,
            quality::QualityInput,
            steady::{SteadyConfig, solve},
            transient::initial_state,
            units::Temperature,
        };
        let network: Network = serde_json::from_value(serde_json::json!({
            "nodes": [
                {"id":"source_11","kind":"entry","elevation_m":0.0},
                {"id":"sink","kind":"exit","elevation_m":0.0}
            ],
            "edges": [
                {"kind":"pipe","id":"p","from":"source_11","to":"sink",
                 "length_m":1000.0,"diameter_m":0.8,"roughness_m":0.0}
            ]
        })).unwrap();
        let eos = IdealGas::new(2200.).unwrap();
        let methane = Composition::pure(Component::Methane);
        let mut hydraulic = SteadyConfig::new(&eos, &methane, Temperature::from_kelvin(300.).unwrap());
        hydraulic.friction = Some(PipeFriction::Constant(0.02));
        let mut input = QualityInput::new(CombustionTemperature::C25, MeteringTemperature::C15);
        input.injection_composition.insert("source_11".into(), Composition::pure(Component::Methane));
        hydraulic.quality = Some(&input);
        let mut cfg = TransientConfig::new(hydraulic);
        cfg.retain_outputs_only = true;
        let mut commands = knots();
        for knot in &mut commands {
            knot.conditions.mass_injection_kg_s.clear();
            knot.conditions.mass_injection_kg_s.insert("sink".into(), MassFlow::from_kg_per_second(-2.).unwrap());
        }
        let stamp = ModelStamp::new(
            ModelOptions { eos: EosModel::IdealGas, quality: true, ..Default::default() },
            SolverOptions {
                integrator: Integrator::TrBdf2,
                step_control: StepControl { adaptive: false, max_seconds: 75., ..Default::default() },
                ..Default::default()
            },
            Fingerprint::from_bytes(b"pipe"), Fingerprint::from_bytes(b"conditions"),
            EosEvaluation::Direct,
        ).unwrap();
        let solution = solve(&network, &commands[0].conditions, &cfg.hydraulic, None, stamp.clone()).unwrap();
        let initial = initial_state(&network, &cfg, &solution).unwrap();
        // Exercise the same integrator on one pipe without needing GasLib in unit tests.
        let run = |schedule: &BoundarySchedule, point: Option<&mut Option<Point>>| {
            let mut observed = vec![];
            let series = integrate_inner(
                &network, schedule, &cfg, &initial, END, stamp.clone(), ThermalGrowth::Standard,
                |_, sample, _| {
                    observed.push(serde_json::to_vec(sample).unwrap());
                    true
                },
                &mut TransientDiagnostics::default(), point,
            ).unwrap().unwrap();
            (observed, series.accepted_steps, series.implicit_stages, series.rejected_steps)
        };
        let mut point = None;
        let base = run(&BoundarySchedule::new(commands.clone()).unwrap(), Some(&mut point));
        let cut = point.as_ref().unwrap().accepted;
        assert_eq!(cut, 23 * 48);
        commands[24].conditions.pressure_pa_abs.insert("source_11".into(), Pressure::from_pascals(5e6 + 250.).unwrap());
        let changed = BoundarySchedule::new(commands).unwrap();
        let cold = run(&changed, None);
        let warm = run(&changed, Some(&mut point));
        assert_eq!((cold.1, cold.2, cold.3), (warm.1, warm.2, warm.3));
        assert!(cold.0[..cut] == base.0[..cut]);
        assert!(cold.0[cut..] != base.0[cut..]);
        assert!(cold.0[cut..] == warm.0);
    }
}
