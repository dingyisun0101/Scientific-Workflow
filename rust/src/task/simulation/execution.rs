//! Generic bridge; applications never maintain a second numerical state owner.

use super::{RunningSimulation, Simulation, recording::RecordingPlan};
use crate::{
    InitializationContext, MemberCompletion, MemberView, UnitResult,
    config::ResolvedExecutionUnitParameters,
    observation::BoundObservationPlan,
    state::{SystemState, SystemStateSchema},
    task::execution::LiveSimulation,
};

/// Owns the live model and a disposable projection of observations due now.
pub(in crate::task) struct SimulationExecution<Model: Simulation> {
    identities: Vec<Box<str>>,
    complete: Vec<bool>,
    targets: Vec<u64>,
    running_simulation: Model::Running,
    projections: Vec<SystemState>,
    recording_plan: RecordingPlan,
}

/// Validates the deferred model and binds recording intent before execution.
pub(in crate::task) fn preflight_simulation<Model: Simulation>(
    parameters: &ResolvedExecutionUnitParameters,
    schema: &SystemStateSchema,
) -> UnitResult<BoundObservationPlan> {
    let _simulation = Model::define(parameters.decode()?)?;
    let recording_plan = parameters
        .simulation_plan()
        .ok_or("registered simulation requires a `simulation` task declaration")?;
    Ok(RecordingPlan::bind(recording_plan, schema)?.observations)
}

/// Initializes the generic bridge using Config's retained, separate run intent.
pub(in crate::task) fn initialize_simulation<Model: Simulation>(
    scientific_parameters: Model::Parameters,
    schema: &SystemStateSchema,
    initialization: &InitializationContext,
    task_parameters: &ResolvedExecutionUnitParameters,
) -> UnitResult<SimulationExecution<Model>> {
    let recording_plan = task_parameters
        .simulation_plan()
        .ok_or("simulation run declaration is missing")?;
    let recording_plan = RecordingPlan::bind(recording_plan, schema)?;
    let simulation = Model::define(scientific_parameters)?;
    let running_simulation = simulation.start(initialization)?;
    let count = running_simulation.member_count();
    let mut targets = Vec::with_capacity(count);
    let mut identities = Vec::with_capacity(count);
    let mut projections = Vec::with_capacity(count);
    let mut seen = std::collections::HashSet::new();
    for i in 0..count {
        let id = running_simulation
            .member_identity(i)
            .or_else(|| (count == 1).then(|| task_parameters.execution_unit()))
            .ok_or("missing ensemble member identity")?;
        if id.trim() != id || id.is_empty() || !seen.insert(id) {
            return Err("invalid or duplicate simulation identity".into());
        }
        identities.push(id.into());
        let initial = running_simulation.member_time(i);
        let ceiling = recording_plan.target_iteration;
        let target = running_simulation
            .member_target_iteration(i)
            .unwrap_or(ceiling);
        if target < initial.iteration() || target > ceiling {
            return Err(format!(
                "member {id} target {target} outside {}..={ceiling}",
                initial.iteration()
            )
            .into());
        }
        targets.push(target);
        projections.push(schema.create_empty_state(initial));
    }
    let mut execution = SimulationExecution {
        identities,
        targets,
        projections,
        complete: vec![false; count],
        running_simulation,
        recording_plan,
    };
    execution.refresh(true, 0)?;
    Ok(execution)
}

impl<Model: Simulation> SimulationExecution<Model> {
    #[cfg(test)]
    pub(super) fn model(&mut self) -> &mut Model::Running {
        &mut self.running_simulation
    }

    fn refresh(&mut self, initial: bool, limit: u64) -> UnitResult {
        let model = &self.running_simulation;
        if model.member_count() != self.identities.len() {
            return Err("simulation membership changed".into());
        }
        let mut requests = Vec::new();
        for (index, state) in self.projections.iter_mut().enumerate() {
            let member = self.identities[index].as_ref();
            if model
                .member_identity(index)
                .unwrap_or(if self.identities.len() == 1 {
                    member
                } else {
                    ""
                })
                != member
            {
                return Err("simulation member identity changed".into());
            }
            let time = model.member_time(index);
            let now = time.iteration();
            let previous = state.time();
            let target = self.targets[index];
            if model
                .member_target_iteration(index)
                .unwrap_or(self.recording_plan.target_iteration)
                != target
            {
                return Err(format!("simulation member {member} changed target").into());
            }
            let terminal = model.finished(index) || now == target;
            if self.complete[index] {
                if time != previous || !terminal {
                    return Err("completed member changed".into());
                }
                continue;
            }
            if now > target
                || now
                    .checked_sub(previous.iteration())
                    .is_none_or(|n| n > limit)
            {
                return Err("simulation crossed a sampling or advancement boundary".into());
            }
            let stationary = !initial && now == previous.iteration();
            if stationary {
                if time != previous {
                    return Err("coordinate changed without advancing iteration".into());
                }
                if !terminal {
                    continue;
                }
            }
            self.complete[index] = terminal;
            if !stationary {
                state.clear_all_payloads();
            }
            state.replace_time(time);
            for observable in self.recording_plan.due_observables(now, initial, terminal) {
                if stationary && state.contains_payload(observable)? {
                    continue;
                }
                requests.push(super::ObservationRequest {
                    index,
                    member,
                    time,
                    observable,
                })
            }
        }
        if requests.is_empty() {
            return Ok(());
        }
        let results = model.collect(&requests)?;
        if results.len() != requests.len() {
            return Err("incomplete simulation observation batch".into());
        }
        for (expected, response) in requests.iter().zip(results) {
            if expected != &response.request {
                return Err("mismatched observation identity".into());
            }
            self.projections[expected.index]
                .insert_measurement(expected.observable, response.value)?;
        }
        Ok(())
    }
}

impl<Model: Simulation> LiveSimulation for SimulationExecution<Model> {
    fn member_count(&self) -> usize {
        self.projections.len()
    }

    fn member(&self, index: usize) -> Option<MemberView<'_>> {
        Some(MemberView::new(
            self.identities.get(index)?,
            &self.projections[index],
            self.complete[index].then(|| {
                self.running_simulation
                    .completion_reason(index)
                    .map_or_else(
                        MemberCompletion::without_reason,
                        MemberCompletion::with_reason,
                    )
            }),
            Some(self.targets[index]),
        ))
    }

    fn step(&mut self) -> UnitResult {
        let limit = self
            .projections
            .iter()
            .enumerate()
            .filter(|(i, _)| !self.complete[*i])
            .fold(self.running_simulation.batch_limit(), |cap, (i, state)| {
                let now = state.time().iteration();
                cap.min(self.targets[i] - now)
                    .min(self.recording_plan.limit(now))
            });
        if limit == 0 {
            return Err("simulation batch limit must be positive".into());
        }
        self.running_simulation.advance_by(limit)?;
        self.refresh(false, limit)
    }
}
