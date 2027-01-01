//! Audited hydraulic replay through the last locked dispatch period.
use std::{
    cell::RefCell,
    sync::{Arc, Mutex},
};

use gazflow_core::{
    network::Network,
    result::Fingerprint,
    transient::{TimedSample, TransientDiagnostics, balance::BalanceSummary, prefix::C12Prefix},
};
use serde::Serialize;

use super::{Dispatch, PlanComparison, ReplayLimits, SearchBudget, Validated, input, replay};
use crate::{Execution, Result, TransientInput, fingerprint};

/// In-memory family, invalidated on any mismatch. No process-wide or disk cache.
pub struct Family {
    pub(super) session: Mutex<C12Prefix>,
    traces: RefCell<Vec<Trace>>,
}

#[derive(Default, Serialize)]
pub(super) struct Trace {
    samples_sha256: Option<Fingerprint>,
    prefix_samples_sha256: Option<Fingerprint>,
    prefix_balance_sha256: Option<Fingerprint>,
    final_balance_sha256: Option<Fingerprint>,
    accepted_times_s: Vec<f64>,
}

impl Trace {
    pub(super) fn accept(
        &mut self,
        cut_s: f64,
        sample: &TimedSample,
        diagnostics: &TransientDiagnostics,
        balance: &BalanceSummary,
    ) -> Result<()> {
        self.accepted_times_s.push(sample.time_s);
        if balance.accepted_steps != self.accepted_times_s.len()
            || balance.last_accepted_time_s != Some(sample.time_s)
            || sample.values.state.quality.is_some()
            || sample.values.quality.is_some()
            || sample.values.thermal.is_some()
        {
            return Err(input(
                "état de transport ou journal incompatible avec le préfixe C12",
            ));
        }
        self.samples_sha256 = Some(fingerprint(&(&self.samples_sha256, sample, diagnostics))?);
        if sample.time_s == cut_s {
            self.prefix_samples_sha256 = self.samples_sha256.clone();
            self.prefix_balance_sha256 = Some(fingerprint(&balance)?);
        }
        Ok(())
    }
}

fn identity(
    network: &Network,
    template: &TransientInput,
    dispatch: &Dispatch,
    budget: SearchBudget,
    limits: ReplayLimits,
) -> Result<(Fingerprint, f64)> {
    let case = Validated::new(dispatch)?;
    if case.cut == 0 || case.cut == dispatch.periods.len() {
        return Err(input("a locked prefix and an unlocked suffix are required"));
    }
    let key = fingerprint(&(
        "c12-locked-v1",
        network,
        template,
        dispatch.opening_stock_kg,
        dispatch.operating_stock_kg,
        dispatch.terminal_stock_kg,
        dispatch.transition,
        &dispatch.sources,
        &dispatch.periods[..case.cut],
        budget,
        limits,
    ))?;
    Ok((key, case.times[case.cut]))
}

impl Family {
    /// Bind an experiment to the locked periods and verification parameters.
    pub fn new(
        reuse: bool,
        network: &Network,
        template: &TransientInput,
        dispatch: &Dispatch,
        budget: SearchBudget,
        limits: ReplayLimits,
    ) -> Result<Self> {
        let (key, cut_s) = identity(network, template, dispatch, budget, limits)?;
        Ok(Self {
            session: Mutex::new(C12Prefix::at_cut(reuse, key, cut_s)),
            traces: RefCell::default(),
        })
    }

    /// Run both C11 searches, rejecting incompatible studies before resuming.
    pub fn compare(
        &self,
        network: Arc<Network>,
        template: &TransientInput,
        dispatch: &Dispatch,
        budget: SearchBudget,
        limits: ReplayLimits,
    ) -> Result<PlanComparison> {
        let (key, _) = identity(&network, template, dispatch, budget, limits)?;
        if !self
            .session
            .try_lock()
            .map_err(|_| input("session C12 occupée"))?
            .matches(&key)
        {
            return Err(input("révision du préfixe ou paramètres C12 différents"));
        }
        replay::compare(network, template, dispatch, budget, limits, Some(self))
    }

    pub(super) fn record(&self, mut trace: Trace, execution: &Execution) -> Result<()> {
        let session = self
            .session
            .try_lock()
            .map_err(|_| input("session C12 occupée"))?;
        let mut traces = self.traces.borrow_mut();
        if session.work().len() != traces.len() + 1 {
            return Err(input(
                execution
                    .reason
                    .clone()
                    .unwrap_or_else(|| "intégration C12 incomplète".into()),
            ));
        }
        if trace.accepted_times_s != execution.accepted_times_s
            || trace.prefix_samples_sha256.is_none()
            || traces.first().is_some_and(|prior| {
                prior.prefix_balance_sha256 != trace.prefix_balance_sha256
                    || prior.prefix_samples_sha256 != trace.prefix_samples_sha256
            })
        {
            return Err(input(
                "journal ou extrema incompatibles avec la reprise C12",
            ));
        }
        trace.final_balance_sha256 = Some(fingerprint(&execution.summary)?);
        traces.push(trace);
        Ok(())
    }

    /// Complete acceptance journal digests and solved work, one entry per candidate.
    pub fn evidence(&self) -> Result<serde_json::Value> {
        let session = self
            .session
            .try_lock()
            .map_err(|_| input("session C12 occupée"))?;
        Ok(serde_json::json!({"traces": &*self.traces.borrow(), "work": session.work()}))
    }
}
