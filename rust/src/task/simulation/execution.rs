//! Generic bridge; applications never maintain a second numerical state owner.

use super::{RunningSimulation, Simulation, recording::RecordingPlan};
use crate::{
    ExecutionUnit, InitializationContext, MemberCompletion, MemberView, UnitResult,
    config::ResolvedExecutionUnitParameters,
    observation::BoundObservationPlan,
    state::{SystemState, SystemStateSchema},
};

/// Owns the live model and a disposable projection of observations due now.
pub(in crate::task) struct SimulationExecution<Model: Simulation> {
    simulation_identity: Box<str>,
    running_simulation: Model::Running,
    observation_state: SystemState,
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
    if running_simulation.time().iteration() > recording_plan.target_iteration {
        return Err("initial simulation iteration exceeds run_until.iteration".into());
    }
    let observation_state = schema.create_empty_state(running_simulation.time());
    let mut execution = SimulationExecution {
        simulation_identity: task_parameters.execution_unit().into(),
        running_simulation,
        observation_state,
        recording_plan,
    };
    execution.refresh_observations(true)?;
    Ok(execution)
}

impl<Model: Simulation> SimulationExecution<Model> {
    /// Replaces the ephemeral projection; unrequested full state is never copied.
    fn refresh_observations(&mut self, initial: bool) -> UnitResult {
        let simulation_time = self.running_simulation.time();
        let terminal = simulation_time.iteration() == self.recording_plan.target_iteration;
        self.observation_state.clear_all_payloads();
        self.observation_state.replace_time(simulation_time);
        for observable in
            self.recording_plan
                .due_observables(simulation_time.iteration(), initial, terminal)
        {
            let measurement = self.running_simulation.observe(observable)?;
            self.observation_state
                .insert_measurement(observable, measurement)?;
        }
        Ok(())
    }
}

impl<Model: Simulation> ExecutionUnit for SimulationExecution<Model> {
    type Constants = Model::Parameters;
    const COMPUTE: crate::ComputeRequirement = Model::COMPUTE;
    const THREAD_COUNT_INVARIANT: bool = Model::THREAD_COUNT_INVARIANT;

    fn standard_state_schema() -> Option<crate::state::StateSchemaProvider> {
        Some(Model::observation_schema())
    }

    fn initialize(
        _: Self::Constants,
        _: &SystemStateSchema,
        _: &InitializationContext,
    ) -> UnitResult<Self> {
        Err("simulation initialization requires its registered run declaration".into())
    }

    fn member_count(&self) -> usize {
        1
    }

    fn member(&self, index: usize) -> Option<MemberView<'_>> {
        (index == 0).then(|| {
            MemberView::new(
                &self.simulation_identity,
                &self.observation_state,
                (self.observation_state.time().iteration() == self.recording_plan.target_iteration)
                    .then_some(MemberCompletion::without_reason()),
                Some(self.recording_plan.target_iteration),
            )
        })
    }

    fn step(&mut self) -> UnitResult {
        let previous_iteration = self.running_simulation.time().iteration();
        self.running_simulation.advance()?;
        let next_iteration = self.running_simulation.time().iteration();
        if previous_iteration.checked_add(1) != Some(next_iteration)
            || next_iteration > self.recording_plan.target_iteration
        {
            return Err(
                "a simulation advance must complete exactly one iteration within run_until".into(),
            );
        }
        self.refresh_observations(false)
    }
}
