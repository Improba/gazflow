//! One in-memory checkpoint for fixed-step linepack and hydraulic experiments.
//! A session borrows its model and opening state and cannot import a snapshot.
use super::super::prefix::{common_cut_s, input_key};
use super::*;
use crate::{result::Fingerprint, steady::newton::TransientLinearCache};

pub(super) struct Slot {
    pub cut_s: f64,
    pub point: Option<Point>,
}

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

/// Whole-run counters. Only newly computed samples are sent to the observer.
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
            &self.last,
            &self.last.values.exit_mass_kg,
            self.proposed,
            self.seconds,
            self.stages,
            self.accepted,
            self.rejected,
            &self.diagnostics,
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

/// A baseline and its suffix variants. Only the integrator can populate the slot.
pub struct StockPrefix<'a, 'study> {
    network: &'a Network,
    config: &'a TransientConfig<'study>,
    initial: &'a TransientState,
    duration_s: f64,
    cut_s: Option<f64>,
    baseline: Option<(Fingerprint, Point)>,
}

impl<'a, 'study> StockPrefix<'a, 'study> {
    /// Compatibility constructor for day studies. Select the last interior knot.
    pub fn new(
        network: &'a Network,
        config: &'a TransientConfig<'study>,
        initial: &'a TransientState,
    ) -> Self {
        Self {
            network,
            config,
            initial,
            duration_s: 86_400.,
            cut_s: None,
            baseline: None,
        }
    }

    /// Reuse through an existing interior hydraulic knot. Invalid cuts disable reuse.
    pub fn at_cut(
        network: &'a Network,
        config: &'a TransientConfig<'study>,
        initial: &'a TransientState,
        duration_s: f64,
        cut_s: f64,
    ) -> Self {
        Self {
            network,
            config,
            initial,
            duration_s,
            cut_s: Some(cut_s),
            baseline: None,
        }
    }

    /// Select the latest common interior knot of the proposed family. Every run
    /// independently verifies the selected prefix, including unlisted variants.
    pub fn for_family(
        network: &'a Network,
        config: &'a TransientConfig<'study>,
        initial: &'a TransientState,
        duration_s: f64,
        schedules: &[&BoundarySchedule],
    ) -> Self {
        Self::at_cut(
            network,
            config,
            initial,
            duration_s,
            common_cut_s(schedules, duration_s).unwrap_or(0.),
        )
    }

    /// Return the total trajectory counters. The observer visits newly computed
    /// steps only. Copy the first `reused_steps` observations from the baseline.
    /// Unsupported or incompatible inputs perform a complete integration.
    pub fn run(
        &mut self,
        schedule: &BoundarySchedule,
        stamp: ModelStamp,
        mut observe: impl FnMut(&TimedSample),
    ) -> Result<(StockReport, StockWork), SolveError> {
        let cfg = self.config;
        if cfg.prefix.is_some() {
            return Err(ill_posed(&stamp, "cannot nest prefix sessions", vec![]));
        }
        let cut_s = self
            .cut_s
            .or_else(|| common_cut_s(&[schedule], self.duration_s))
            .unwrap_or(0.);
        let key = input_key(
            self.network,
            schedule,
            cfg,
            self.initial,
            self.duration_s,
            cut_s,
            &stamp,
        );
        // Keep the original baseline across mismatches. Rebuild from zero after
        // a failure or panicking observer during an otherwise compatible run.
        let compatible = key.is_some()
            && self
                .baseline
                .as_ref()
                .is_none_or(|(original, _)| Some(original) == key.as_ref());
        let mut slot = Slot {
            cut_s,
            point: if compatible {
                self.baseline.take().map(|(_, p)| p)
            } else {
                None
            },
        };
        let reused = slot.point.as_ref();
        let reused_steps = reused.map_or(0, |p| p.accepted);
        let reused_stages = reused.map_or(0, |p| p.stages);
        let mut diagnostics = TransientDiagnostics::default();
        let series = integrate_inner(
            self.network,
            schedule,
            cfg,
            self.initial,
            self.duration_s,
            stamp,
            ThermalGrowth::Standard,
            false,
            |_, sample, _| {
                observe(sample);
                true
            },
            &mut diagnostics,
            #[cfg(test)]
            None,
            compatible.then_some(&mut slot),
        )?
        .expect("unconditional observer");
        let checkpoint = slot
            .point
            .as_ref()
            .map(Point::evidence)
            .transpose()
            .map_err(|why| ill_posed(&series.model_stamp, why, vec![]))?;
        let work = StockWork {
            inputs_sha256: key.clone().filter(|_| checkpoint.is_some()),
            checkpoint,
            reused_steps,
            solved_stages: series.implicit_stages - reused_stages,
        };
        if let Some(baseline) = key.zip(slot.point) {
            self.baseline = Some(baseline);
        }
        Ok((
            StockReport {
                accepted: series.accepted_steps,
                rejected: series.rejected_steps,
                stages: series.implicit_stages,
                reductions: series.step_reductions,
                last_s: series.samples.last().expect("completed integration").time_s,
            },
            work,
        ))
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

    fn knots(transition: Transition) -> Vec<BoundaryKnot> {
        [0., 60., 120., 240.]
            .into_iter()
            .map(|time_s| {
                let mut conditions = SimulationConditions::default();
                conditions
                    .pressure_pa_abs
                    .insert("inlet".into(), Pressure::from_pascals(5e6).unwrap());
                conditions
                    .mass_injection_kg_s
                    .insert("sink".into(), MassFlow::from_kg_per_second(-2.).unwrap());
                BoundaryKnot {
                    time_s,
                    conditions,
                    transition,
                }
            })
            .collect()
    }

    fn set_flow(knot: &mut BoundaryKnot, rate: f64) {
        knot.conditions
            .mass_injection_kg_s
            .insert("sink".into(), MassFlow::from_kg_per_second(rate).unwrap());
    }

    #[test]
    fn first_divergence_reads_both_sides_of_each_knot() {
        let mut commands = knots(Transition::Linear);
        let base = BoundarySchedule::new(commands.clone()).unwrap();
        let mut left: Vec<_> = commands.iter().map(|k| k.conditions.clone()).collect();
        set_flow(&mut commands[2], -2.05);
        let ramp = BoundarySchedule::new(commands.clone()).unwrap();
        let jump = BoundarySchedule::with_left_limits(commands.clone(), left.clone()).unwrap();
        assert_eq!(common_cut_s(&[&base, &jump], 240.), Some(120.));
        assert_eq!(common_cut_s(&[&base, &jump, &ramp], 240.), Some(60.));
        left[1] = commands[2].conditions.clone();
        let early = BoundarySchedule::with_left_limits(commands.clone(), left).unwrap();
        assert_eq!(common_cut_s(&[&base, &early], 240.), None);
        let mut delayed = commands.clone();
        delayed[2].time_s = 135.;
        let moved = BoundarySchedule::new(delayed).unwrap();
        assert_ne!(ramp.sample(90.).unwrap(), moved.sample(90.).unwrap());
        assert_eq!(common_cut_s(&[&ramp, &moved], 240.), Some(60.));
        commands[1].time_s = 59.;
        let shifted = BoundarySchedule::new(commands).unwrap();
        assert_eq!(common_cut_s(&[&base, &shifted], 240.), None);
        assert_eq!(common_cut_s(&[&base], 60.), None);
    }

    fn pipe() -> Network {
        serde_json::from_value(serde_json::json!({
            "nodes": [
                {"id":"inlet","kind":"entry","elevation_m":0.0},
                {"id":"sink","kind":"exit","elevation_m":0.0}
            ],
            "edges": [
                {"kind":"pipe","id":"p","from":"inlet","to":"sink",
                 "length_m":1000.0,"diameter_m":0.8,"roughness_m":0.0}
            ]
        }))
        .unwrap()
    }

    #[test]
    fn audited_history_is_bounded_and_interrupted_replay_is_never_reused() {
        use crate::{
            gas::{
                composition::{Component, Composition},
                eos::IdealGas,
            },
            options::EosModel,
            steady::{SteadyConfig, solve},
            transient::{initial_state, prefix::C12Prefix},
            units::Temperature,
        };
        use std::sync::Mutex;
        let network = pipe();
        let base = BoundarySchedule::new(knots(Transition::Linear)).unwrap();
        let eos = IdealGas::new(2200.).unwrap();
        let methane = Composition::pure(Component::Methane);
        let mut cfg = TransientConfig::new(SteadyConfig::new(
            &eos,
            &methane,
            Temperature::from_kelvin(300.).unwrap(),
        ));
        cfg.retain_outputs_only = true;
        let stamp = ModelStamp::new(
            ModelOptions {
                eos: EosModel::IdealGas,
                ..Default::default()
            },
            SolverOptions {
                integrator: Integrator::ImplicitEuler,
                step_control: StepControl {
                    adaptive: false,
                    max_seconds: 15.,
                    ..Default::default()
                },
                ..Default::default()
            },
            Fingerprint::from_bytes(b"pipe"),
            Fingerprint::from_bytes(b"conditions"),
            EosEvaluation::Direct,
        )
        .unwrap();
        let stationary = solve(
            &network,
            &base.sample(0.).unwrap(),
            &cfg.hydraulic,
            None,
            stamp.clone(),
        )
        .unwrap();
        let initial = initial_state(&network, &cfg, &stationary).unwrap();
        let mut history = vec![];
        let cold = simulate_observed(
            &network,
            &base,
            &cfg,
            &initial,
            240.,
            stamp.clone(),
            |sample| {
                if sample.time_s <= 120. {
                    history.push(sample.clone());
                }
            },
        )
        .unwrap();
        let bytes = serde_json::to_vec(&history).unwrap().len();
        let session = |limit| {
            Mutex::new(
                C12Prefix::at_cut(true, Fingerprint::from_bytes(b"family"), 120.)
                    .with_history_limit(limit),
            )
        };
        let short = session(bytes - 1);
        let exact = session(bytes);
        let mut cfg = cfg.clone();
        cfg.prefix = Some(&short);
        let error = simulate(&network, &base, &cfg, &initial, 240., stamp.clone()).unwrap_err();
        assert!(error.to_string().contains("JSON byte budget"));
        assert!(short.lock().unwrap().work().is_empty());
        cfg.prefix = Some(&exact);
        for reused in [0, history.len()] {
            let actual = simulate(&network, &base, &cfg, &initial, 240., stamp.clone()).unwrap();
            assert_eq!(
                serde_json::to_vec(&actual).unwrap(),
                serde_json::to_vec(&cold).unwrap()
            );
            let guard = exact.lock().unwrap();
            let work = guard.work().last().unwrap();
            assert_eq!(work.reused_steps, reused);
            assert_eq!(work.history_json_bytes, bytes);
        }
        let stopped = simulate_while(
            &network,
            &base,
            &cfg,
            &initial,
            240.,
            stamp.clone(),
            |_, _| false,
        )
        .unwrap();
        assert!(stopped.is_none());
        assert!(simulate(&network, &base, &cfg, &initial, 240., stamp).is_err());
        assert_eq!(exact.lock().unwrap().work().len(), 2);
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
        let network = pipe();
        let eos = IdealGas::new(2200.).unwrap();
        let methane = Composition::pure(Component::Methane);
        let mut hydraulic =
            SteadyConfig::new(&eos, &methane, Temperature::from_kelvin(300.).unwrap());
        hydraulic.friction = Some(PipeFriction::Constant(0.02));
        let mut input = QualityInput::new(CombustionTemperature::C25, MeteringTemperature::C15);
        input
            .injection_composition
            .insert("inlet".into(), Composition::pure(Component::Methane));
        hydraulic.quality = Some(&input);
        let mut cfg = TransientConfig::new(hydraulic);
        cfg.retain_outputs_only = true;
        cfg.measure_exit_masses = true;
        let stamp = |step| {
            ModelStamp::new(
                ModelOptions {
                    eos: EosModel::IdealGas,
                    quality: true,
                    ..Default::default()
                },
                SolverOptions {
                    integrator: Integrator::TrBdf2,
                    step_control: StepControl {
                        adaptive: false,
                        max_seconds: step,
                        ..Default::default()
                    },
                    ..Default::default()
                },
                // Deliberately keep both caller-supplied digests constant across changed inputs.
                Fingerprint::from_bytes(b"pipe"),
                Fingerprint::from_bytes(b"conditions"),
                EosEvaluation::Direct,
            )
            .unwrap()
        };
        let solution = solve(
            &network,
            &knots(Transition::Linear)[0].conditions,
            &cfg.hydraulic,
            None,
            stamp(15.),
        )
        .unwrap();
        let initial = initial_state(&network, &cfg, &solution).unwrap();
        let encode = |sample: &TimedSample| {
            serde_json::to_vec(&(sample, &sample.values.exit_mass_kg)).unwrap()
        };
        for (transition, step, cut) in [(Transition::Linear, 15., 4), (Transition::Hold, 12., 10)] {
            let mut commands = knots(transition);
            let base = BoundarySchedule::new(commands.clone()).unwrap();
            set_flow(&mut commands[2], -2.05);
            let changed = BoundarySchedule::new(commands.clone()).unwrap();
            let mut session =
                StockPrefix::for_family(&network, &cfg, &initial, 240., &[&base, &changed]);
            let mut baseline = vec![];
            let (_, first) = session
                .run(&base, stamp(step), |s| baseline.push(encode(s)))
                .unwrap();
            assert_eq!(first.reused_steps, 0);
            let mut cold = vec![];
            let reference =
                simulate_observed(&network, &changed, &cfg, &initial, 240., stamp(step), |s| {
                    cold.push(encode(s))
                })
                .unwrap();
            let mut warm = vec![];
            let (report, work) = session
                .run(&changed, stamp(step), |s| warm.push(encode(s)))
                .unwrap();
            assert_eq!(work.reused_steps, cut);
            assert_eq!(
                work.solved_stages + 2 * cut as u32,
                reference.implicit_stages
            );
            assert_eq!(report.stages, reference.implicit_stages);
            assert_eq!(report.accepted, reference.accepted_steps);
            assert_eq!(report.rejected, reference.rejected_steps);
            assert_eq!(report.reductions, reference.step_reductions);
            assert_eq!(report.last_s, 240.);
            assert!(cold[..cut] == baseline[..cut]);
            assert!(cold[cut..] != baseline[cut..]);
            assert!(cold[cut..] == warm);

            // An unlisted variant changes the pressure over the first ramp.
            commands[1].transition = Transition::Linear;
            commands[1]
                .conditions
                .pressure_pa_abs
                .insert("inlet".into(), Pressure::from_pascals(5e6 + 250.).unwrap());
            let earlier = BoundarySchedule::new(commands).unwrap();
            for (plan, settings) in [(&earlier, stamp(step)), (&changed, stamp(20.))] {
                let mut count = 0;
                let (report, work) = session.run(plan, settings, |_| count += 1).unwrap();
                assert_eq!(work.reused_steps, 0);
                assert_eq!(count, report.accepted);
                assert_eq!(work.solved_stages, report.stages);
            }
            assert_eq!(
                session
                    .run(&changed, stamp(step), |_| {})
                    .unwrap()
                    .1
                    .reused_steps,
                cut
            );

            let key = |config: &TransientConfig<'_>, state: &TransientState, model: ModelStamp| {
                input_key(&network, &base, config, state, 240., 60., &model)
            };
            let original = key(&cfg, &initial, stamp(step));
            assert!(original.is_some());
            let mut revised = initial.clone();
            revised.cumulative_boundary_mass_kg += 1.;
            assert_ne!(key(&cfg, &revised, stamp(step)), original);
            let mut settings = cfg.clone();
            settings.output_times_s = Some(vec![60.]);
            assert_ne!(key(&settings, &initial, stamp(step)), original);
            settings.post_jump = Some(crate::transient::PostJump {
                span_s: 30.,
                max_seconds: step,
            });
            assert!(key(&settings, &initial, stamp(step)).is_none());
        }

        // The archived day constructor still works on a one-pipe network.
        let first = knots(Transition::Linear).remove(0);
        let mut day: Vec<_> = (0..=24)
            .map(|hour| BoundaryKnot {
                time_s: hour as f64 * 3600.,
                ..first.clone()
            })
            .collect();
        let base = BoundarySchedule::new(day.clone()).unwrap();
        day[24]
            .conditions
            .pressure_pa_abs
            .insert("inlet".into(), Pressure::from_pascals(5e6 + 250.).unwrap());
        let revised = BoundarySchedule::new(day).unwrap();
        let mut session = StockPrefix::new(&network, &cfg, &initial);
        let mut actual = vec![];
        session
            .run(&base, stamp(75.), |s| actual.push(encode(s)))
            .unwrap();
        actual.truncate(23 * 48);
        let (_, work) = session
            .run(&revised, stamp(75.), |s| actual.push(encode(s)))
            .unwrap();
        assert_eq!(work.reused_steps, 23 * 48);
        let mut expected = vec![];
        simulate_observed(
            &network,
            &revised,
            &cfg,
            &initial,
            86_400.,
            stamp(75.),
            |s| expected.push(encode(s)),
        )
        .unwrap();
        assert!(actual == expected);
    }
}
