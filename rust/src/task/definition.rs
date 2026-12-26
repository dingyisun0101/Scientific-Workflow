//! Opaque generic task definitions created from execution units or programs.

use std::fmt;
use std::path::Path;
use std::sync::Arc;

use crate::config::{ResolvedExecutionUnitParameters, ResolvedProgramTask};
use crate::observation::BoundObservationPlan;
use crate::state::SystemStateSchema;

use super::execution::{
    ProgramDefinition, SimulationDefinition, TaskDefinition, TaskExecutionHost,
};
use super::unit::StateSimulation;
use super::{ComputeRequirement, TaskResult};

/// A reusable type-erased workload definition.
///
/// `Task` deliberately carries no user-supplied identity, output path,
/// lifecycle callback, persistence session, or scheduler policy. StudyPlan derives
/// those concerns while the descriptor records only irreducible execution-unit/program
/// invocation intent.
#[derive(Clone)]
pub(crate) struct Task {
    definition: Arc<dyn TaskDefinition>,
    descriptor: TaskDescriptor,
    adapter: &'static str,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum TaskKind {
    ExecutionUnit,
    Program,
}

#[derive(Clone)]
enum TaskDescriptor {
    ExecutionUnit {
        parameters: ResolvedExecutionUnitParameters,
        state: Option<Box<str>>,
        compute: ComputeRequirement,
    },
    Program(ResolvedProgramTask),
}

/// Borrowed semantic provenance for one configured execution-unit invocation.
pub(crate) struct ExecutionUnitTaskProvenance<'a> {
    parameters: &'a ResolvedExecutionUnitParameters,
    state: Option<&'a str>,
    adapter: &'static str,
}

impl<'a> ExecutionUnitTaskProvenance<'a> {
    pub(crate) fn execution_unit(&self) -> &'a str {
        self.parameters.execution_unit()
    }

    pub(crate) fn placement(&self) -> crate::Placement {
        self.parameters.placement()
    }
    pub(crate) fn precision(&self) -> crate::Precision {
        self.parameters.precision()
    }

    pub(crate) fn adapter(&self) -> &'static str {
        self.adapter
    }

    pub(crate) fn state(&self) -> Option<&'a str> {
        self.state
    }

    pub(crate) fn parameter_ordinal(&self) -> u64 {
        self.parameters.ordinal()
    }

    pub(crate) fn parameter_source(&self) -> &'a Path {
        self.parameters.source_path()
    }

    pub(crate) fn constants(&self) -> &'a serde_json::Value {
        self.parameters.resolved_value()
    }
}

impl Task {
    pub(crate) fn for_execution_unit<U>(
        parameters: ResolvedExecutionUnitParameters,
        state: Box<str>,
        schema: SystemStateSchema,
        observation_plan: BoundObservationPlan,
    ) -> Self
    where
        U: StateSimulation + Send,
    {
        Self {
            definition: Arc::new(SimulationDefinition::<U>::new(
                parameters.clone(),
                schema,
                observation_plan,
            )),
            adapter: "native",
            descriptor: TaskDescriptor::ExecutionUnit {
                parameters,
                state: Some(state),
                compute: U::COMPUTE,
            },
        }
    }

    pub(super) fn for_simulation<
        Model: crate::simulation::Simulation,
        D: super::execution::Dispatch<crate::simulation::SimulationExecution<Model>>,
    >(
        parameters: ResolvedExecutionUnitParameters,
        state: Box<str>,
        schema: SystemStateSchema,
        observation_plan: BoundObservationPlan,
        advance: fn(
            &dyn TaskExecutionHost,
            &mut crate::simulation::SimulationExecution<Model>,
        ) -> TaskResult,
    ) -> Self {
        let definition =
            SimulationDefinition::<crate::simulation::SimulationExecution<Model>>::adapt::<D>(
                parameters.clone(),
                schema,
                observation_plan,
                advance,
                |parameters, schema, context| {
                    crate::simulation::initialize_simulation::<Model>(
                        parameters.decode()?,
                        schema,
                        context,
                        parameters,
                    )
                },
            );
        Self {
            definition: Arc::new(definition),
            adapter: "native",
            descriptor: TaskDescriptor::ExecutionUnit {
                parameters,
                state: Some(state),
                compute: Model::COMPUTE,
            },
        }
    }

    pub(super) fn for_calculation<C: super::Calculation>(
        parameters: ResolvedExecutionUnitParameters,
        make: fn(ResolvedExecutionUnitParameters) -> super::calculation::CalculationDefinition<C>,
    ) -> Self {
        Self {
            adapter: "native",
            definition: Arc::new(make(parameters.clone())),
            descriptor: TaskDescriptor::ExecutionUnit {
                parameters,
                state: None,
                compute: C::COMPUTE,
            },
        }
    }

    pub(super) fn with_adapter(mut self, adapter: &'static str) -> Self {
        self.adapter = adapter;
        self
    }

    pub(crate) fn for_program(program: ResolvedProgramTask) -> Self {
        Self {
            adapter: "program",
            definition: Arc::new(ProgramDefinition::new(program.clone())),
            descriptor: TaskDescriptor::Program(program),
        }
    }

    pub(crate) fn kind(&self) -> TaskKind {
        match self.descriptor {
            TaskDescriptor::ExecutionUnit { .. } => TaskKind::ExecutionUnit,
            TaskDescriptor::Program(_) => TaskKind::Program,
        }
    }

    /// Returns the unit-owned admission contract, if this is a linked unit.
    pub(crate) fn compute_requirement(&self) -> Option<ComputeRequirement> {
        match self.descriptor {
            TaskDescriptor::ExecutionUnit { compute, .. } => Some(compute),
            TaskDescriptor::Program(_) => None,
        }
    }

    pub(crate) fn kind_name(&self) -> &'static str {
        match &self.descriptor {
            TaskDescriptor::ExecutionUnit { parameters, .. } if parameters.is_calculation() => {
                "calculation"
            }
            TaskDescriptor::ExecutionUnit { .. } => "execution_unit",
            TaskDescriptor::Program(program) => program.kind_name(),
        }
    }

    pub(crate) fn execution_unit(&self) -> Option<&str> {
        match &self.descriptor {
            TaskDescriptor::ExecutionUnit { parameters, .. } => Some(parameters.execution_unit()),
            TaskDescriptor::Program(_) => None,
        }
    }

    pub(crate) fn execution_unit_provenance(&self) -> Option<ExecutionUnitTaskProvenance<'_>> {
        match &self.descriptor {
            TaskDescriptor::ExecutionUnit {
                parameters, state, ..
            } => Some(ExecutionUnitTaskProvenance {
                parameters,
                state: state.as_deref(),
                adapter: self.adapter,
            }),
            TaskDescriptor::Program(_) => None,
        }
    }

    pub(crate) fn program(&self) -> Option<&ResolvedProgramTask> {
        match &self.descriptor {
            TaskDescriptor::ExecutionUnit { .. } => None,
            TaskDescriptor::Program(program) => Some(program),
        }
    }

    pub(crate) fn program_path(&self) -> Option<&Path> {
        self.program().map(ResolvedProgramTask::program)
    }

    pub(crate) fn python_script(&self) -> Option<&Path> {
        self.program().and_then(ResolvedProgramTask::python_script)
    }

    pub(crate) fn program_seed_purpose(&self) -> Option<&str> {
        self.program().and_then(ResolvedProgramTask::seed_purpose)
    }

    pub(crate) fn program_threads(&self) -> Option<usize> {
        self.program().map(ResolvedProgramTask::threads)
    }

    pub(crate) fn is_npy(&self) -> bool {
        self.program().is_some_and(ResolvedProgramTask::is_npy)
    }

    pub(crate) fn timeout(&self) -> Option<std::time::Duration> {
        match &self.descriptor {
            TaskDescriptor::ExecutionUnit { parameters, .. } => parameters.timeout(),
            TaskDescriptor::Program(program) => program.timeout(),
        }
    }

    pub(crate) fn subject(&self) -> &str {
        match &self.descriptor {
            TaskDescriptor::ExecutionUnit { parameters, .. } => parameters.execution_unit(),
            TaskDescriptor::Program(program) => program.subject(),
        }
    }
}

impl TaskDefinition for Task {
    fn execute(&self, host: &mut dyn TaskExecutionHost) -> TaskResult {
        self.definition.execute(host)
    }
}

impl fmt::Debug for Task {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Task")
            .field("kind", &self.kind())
            .field("subject", &self.subject())
            .finish_non_exhaustive()
    }
}
