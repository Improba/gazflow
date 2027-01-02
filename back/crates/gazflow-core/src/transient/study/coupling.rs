//! Gas composition and flows of an implicit stage, solved together.

use super::*;
use crate::options::PipeStorage;

/// Limit on the displacement indicator, not a bound on the actual EOS density residual.
pub(super) const COUPLING_TOLERANCE: f64 = 1e-5;

/// Largest displacement indicator followed without moving all the parcels again.
const SMALL_CORRECTION: f64 = 0.02;

const MAX_COUPLING_CORRECTIONS: usize = 30;

/// Flows that carry the parcels from an accepted state to the instant of a stage.
pub(super) struct Span<'s> {
    pub(super) origin: &'s TransientState,
    pub(super) seconds: f64,
    /// First estimate of the mean flows over the span.
    pub(super) guess: SpanFlows,
    /// Flows already solved, with their quadrature weights.
    pub(super) known: Vec<(f64, SpanFlows)>,
    /// Quadrature weight of the flows of the stage being solved.
    pub(super) end_weight: f64,
    /// Converged prediction at an intermediate instant of the span.
    pub(super) earlier: Option<quality::Prediction>,
}

impl TransientStepper<'_, '_> {
    /// Solves one implicit stage with the gas composition and temperature of its own instant.
    ///
    /// The composition depends on the flows of the span, which depend on the composition. The
    /// first prediction uses `span.guess`. The solved flows then correct it until the
    /// displacement indicator meets `COUPLING_TOLERANCE`.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn solve_coupled_stage(
        &mut self,
        conditions: &SimulationConditions,
        previous: &TransientState,
        stage_seconds: f64,
        scheme: StageScheme<'_>,
        stamp: &ModelStamp,
        boundary: &TransportBoundary,
        span: Option<Span<'_>>,
        publish: bool,
    ) -> Result<(AcceptedStage, Option<quality::Prediction>), SolveError> {
        let error = |why| ill_posed(stamp, why, vec![]);
        let config = &self.config.hydraulic;
        let origin = span.as_ref().map_or(previous, |span| span.origin);
        let Some(span) = span.filter(|_| {
            stamp.solver_options().composition_coupling == CompositionCoupling::Predicted
        }) else {
            let gas = quality::field(self.network, config, origin, None, false).map_err(error)?;
            let nodes = gas.as_ref().map(|gas| gas.nodes);
            let conditions =
                resolve_normal_volumes(self.config, conditions, nodes, &boundary.recipes)
                    .map_err(error)?;
            let stage = self.solve_stage(
                &conditions, previous, stage_seconds, scheme, stamp, gas.as_ref(), None, publish,
                origin,
            )?;
            return Ok((stage, None));
        };
        let merge_k = stamp.solver_options().step_control.absolute_temperature_k;
        let constituents = quality::constituents(config);
        let relaxed = pipe_storage(self.config, stamp) == PipeStorage::ThermalRelaxation;
        let predict = |flows: &SpanFlows, earlier| {
            quality::predict(
                self.network, config, origin, boundary, merge_k, flows, span.seconds, earlier,
                relaxed,
            )
        };
        // The flows of the previous step can be impossible in this one, after a sudden change
        // of a condition. Start then from the accepted gas, and correct it.
        let mut prediction = predict(&span.guess, span.earlier)
            .or_else(|_| predict(&span.guess, None))
            .or_else(|_| predict(&SpanFlows::combine(&[(0.0, &span.guess)]), None))
            .map_err(error)?;
        let mut last: Option<(SpanFlows, Vec<f64>)> = None;
        let mut work = (0_u32, 0);
        let mut corrections = 0;
        let mut start = None;
        loop {
            let gas = quality::field(
                self.network,
                config,
                origin,
                Some(&prediction),
                stamp.uses_parcel_volumes(),
            )
            .map_err(error)?;
            let nodes = gas.as_ref().map(|gas| gas.nodes);
            let resolved = resolve_normal_volumes(self.config, conditions, nodes, &boundary.recipes)
                .map_err(error)?;
            let mut stage = self.solve_stage(
                &resolved, previous, stage_seconds, scheme, stamp, gas.as_ref(), start.as_ref(),
                publish, origin,
            )?;
            work.0 = work.0.saturating_add(stage.report.iterations);
            work.1 += stage.numeric_factorizations;
            let end = SpanFlows::new(
                &stage.state,
                &stage.transport.as_ref().expect("parcel stage flow history").flows,
            );
            let terms: Vec<_> = span
                .known
                .iter()
                .map(|(weight, flows)| (*weight, flows))
                .chain([(span.end_weight, &end)])
                .collect();
            let realized = SpanFlows::combine(&terms);
            let change = prediction.sensitivity(self.network, &constituents, boundary, &realized);
            let largest = change.iter().fold(0.0_f64, |top, effect| top.max(effect.abs()));
            let failure = |reason| SolveError::NotConverged {
                reason,
                report: stage.report.clone(),
                model_stamp: Box::new(stamp.clone()),
            };
            if largest <= COUPLING_TOLERANCE {
                if self.coupling_replay != CouplingReplay::Off {
                    let replay = predict(&realized, None);
                    let residual = replay.as_ref().map_err(Clone::clone).and_then(|replay| {
                        let fresh = quality::field(
                            self.network,
                            config,
                            origin,
                            Some(replay),
                            stamp.uses_parcel_volumes(),
                        )?;
                        CouplingResidual::measure(
                            config,
                            &stage.state,
                            gas.as_ref().expect("predicted gas"),
                            fresh.as_ref().expect("replayed gas"),
                            &prediction.flows,
                            &realized,
                        )
                    });
                    let audit = StageCouplingAudit {
                        mode: self.coupling_replay,
                        temperature_tolerance_k: merge_k,
                        span_seconds: span.seconds,
                        corrections,
                        stopping_indicator: largest,
                        residual,
                    };
                    let repeat = audit.retry();
                    self.coupling_audit.push(audit);
                    if repeat.map_err(failure)? {
                        reserve_correction(&mut corrections).map_err(failure)?;
                        prediction = replay.map_err(failure)?;
                        start = Some(stage.state);
                        // The shortcut and the replay define different maps.
                        last = None;
                        continue;
                    }
                }
                (stage.report.iterations, stage.numeric_factorizations) = work;
                return Ok((stage, Some(prediction)));
            }
            reserve_correction(&mut corrections).map_err(failure)?;
            // Secant step between the last two corrections. Its weight stays in [0, 1]: the
            // flows remain a mean of solved flows, hence balanced and without a new direction.
            let next = match &last {
                None => realized.clone(),
                Some((earlier, before)) => {
                    let (mut dot, mut norm) = (0.0, 0.0);
                    for (now, old) in change.iter().zip(before) {
                        dot += now * (now - old);
                        norm += (now - old).powi(2);
                    }
                    let share = if norm > 0.0 { (dot / norm).clamp(0.0, 1.0) } else { 0.0 };
                    SpanFlows::combine(&[(1.0 - share, &realized), (share, earlier)])
                }
            };
            if largest > SMALL_CORRECTION || prediction.correct(&next).is_err() {
                prediction = predict(&next, None).map_err(failure)?;
            }
            start = Some(stage.state);
            last = Some((realized, change));
        }
    }
}

fn reserve_correction(corrections: &mut usize) -> Result<(), String> {
    if *corrections >= MAX_COUPLING_CORRECTIONS {
        return Err("gas composition and flows do not converge together".into());
    }
    *corrections += 1;
    Ok(())
}

impl StageCouplingAudit {
    fn retry(&self) -> Result<bool, String> {
        if self.mode != CouplingReplay::Correct {
            return Ok(false);
        }
        self.residual
            .as_ref()
            .map_err(|why| format!("gas coupling replay failed: {why}"))?;
        Ok(!self.within_limits())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replay_fails_closed_and_shares_the_correction_budget() {
        let mut audit = StageCouplingAudit {
            mode: CouplingReplay::Audit,
            temperature_tolerance_k: 0.001,
            span_seconds: 10.0,
            corrections: 0,
            stopping_indicator: 0.0,
            residual: Err("unavailable".into()),
        };
        assert!(!audit.retry().unwrap());
        audit.mode = CouplingReplay::Correct;
        assert!(audit.retry().unwrap_err().contains("unavailable"));
        let mut d = CouplingResidual::default();
        d.mole_fraction[0] = 0.1;
        audit.residual = Ok(d);
        for _ in 0..MAX_COUPLING_CORRECTIONS {
            assert!(audit.retry().unwrap());
            reserve_correction(&mut audit.corrections).unwrap();
        }
        assert!(reserve_correction(&mut audit.corrections).is_err());
    }
}
