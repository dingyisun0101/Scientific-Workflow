//! Task-local run, observation bindings and confirmed work counts.
use super::compute::{Checkpoint, Observable, Run};
use crate::{
    UnitResult,
    simulation::{Measurement, RunningSimulation},
    state::StateTime,
};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    num::NonZeroU64,
    sync::{Arc, Mutex},
};

use std::rc::Rc;

/// Bind projections of a named sample to study observables on the same run.
/// Each requested observation reads the current state, including after resume.
pub struct NamedBindings<O> {
    run: ManagedRun,
    simulation: Rc<super::compute::Simulation<O>>,
}

impl<O: 'static> NamedBindings<O> {
    pub(super) fn new(run: ManagedRun, simulation: super::compute::Simulation<O>) -> Self {
        Self {
            run,
            simulation: Rc::new(simulation),
        }
    }

    /// Select an owned measurement from a named sample.
    pub fn bind<T: serde::Serialize + Clone + Send + 'static>(
        mut self,
        name: &str,
        select: impl Fn(O) -> T + 'static,
    ) -> UnitResult<Self> {
        let simulation = self.simulation.clone();
        self.run.add(
            name,
            Box::new(move |run| Ok(Measurement::new(select(simulation.sample(run)?)))),
        )?;
        Ok(self)
    }

    /// Retain all bindings on the ordinary managed run.
    pub fn into_run(self) -> ManagedRun {
        self.run
    }
}

type Read = Box<dyn Fn(&Run) -> UnitResult<Measurement>>;
/// One suite step advances one scientific iteration. Use custom coordination
/// for clocks with different semantics or scientific stops inside a batch.
pub struct ManagedRun {
    run: Run,
    observables: BTreeMap<String, Read>,
    cap: NonZeroU64,
    reports: Arc<Mutex<Vec<Value>>>,
    plan: usize,
    index: usize,
}

impl ManagedRun {
    pub(super) fn new(run: Run, reports: Arc<Mutex<Vec<Value>>>, plan: usize) -> Self {
        let index = {
            let mut guard = reports.lock().unwrap_or_else(|e| e.into_inner());
            let runs = guard[plan]["runs"].as_array_mut().expect("plan report");
            runs.push(json!({"confirmed_steps":0,"valid":true,"start":0}));
            runs.len() - 1
        };
        Self {
            run,
            observables: BTreeMap::new(),
            cap: NonZeroU64::MIN,
            reports,
            plan,
            index,
        }
    }
    /// Opt into execution between observation or cancellation boundaries.
    pub fn batch(mut self, cap: NonZeroU64) -> Self {
        self.cap = cap;
        self
    }
    /// Bind a typed suite measurement to a study observable.
    pub fn bind<O: Observable + 'static>(mut self, name: &str, observable: O) -> UnitResult<Self>
    where
        O::Output: serde::Serialize + Clone + Send + 'static,
    {
        self.add(
            name,
            Box::new(move |run| Ok(Measurement::new(run.observe(&observable)?))),
        )?;
        Ok(self)
    }
    fn add(&mut self, name: &str, read: Read) -> UnitResult {
        if name.trim().is_empty() || self.observables.contains_key(name) {
            return Err("invalid or duplicate observable".into());
        }
        self.observables.insert(name.into(), read);
        Ok(())
    }
    /// Borrow the run for custom observation and checkpoint capture.
    pub fn run(&self) -> &Run {
        &self.run
    }
    /// Explicit continuation after fresh admission and compatible checkpoint import.
    pub fn resume(mut self, checkpoint: &Checkpoint) -> UnitResult<Self> {
        if self.run.completed_steps() != 0 {
            return Err("resume requires a fresh run".into());
        }
        self.run.restore(checkpoint)?;
        self.reports.lock().unwrap_or_else(|e| e.into_inner())[self.plan]["runs"][self.index]["start"] =
            json!(self.run.completed_steps());
        Ok(self)
    }
    /// Execute a bounded block, retaining confirmed progress even on failure.
    pub fn execute_steps(&mut self, count: u64) -> UnitResult {
        let outcome = self.run.execute_steps(count);
        let mut reports = self.reports.lock().unwrap_or_else(|e| e.into_inner());
        let report = &mut reports[self.plan]["runs"][self.index];
        report["confirmed_steps"] =
            json!(self.run.completed_steps() - report["start"].as_u64().expect("initial steps"));
        report["valid"] = json!(self.run.is_valid());
        outcome.map_err(|e| {
            format!(
                "staged execution failed at step {} (valid={}): {e}",
                self.run.completed_steps(),
                self.run.is_valid()
            )
            .into()
        })
    }
}

impl RunningSimulation for ManagedRun {
    fn time(&self) -> StateTime {
        StateTime::from_iteration(self.run.completed_steps())
    }
    fn advance(&mut self) -> UnitResult {
        self.execute_steps(1)
    }
    fn batch_limit(&self) -> u64 {
        self.cap.get()
    }
    fn advance_by(&mut self, limit: u64) -> UnitResult {
        self.execute_steps(limit.min(self.cap.get()))
    }
    fn observe(&self, observable: &str) -> UnitResult<Measurement> {
        self.observables
            .get(observable)
            .ok_or_else(|| format!("unbound staged observable {observable}"))?(&self.run)
    }
}

impl super::compute::Evolution for ManagedRun {
    fn state(&self) -> &Run {
        self.run()
    }
    fn advance(&mut self, steps: u64) -> UnitResult {
        self.execute_steps(steps)
    }
}
