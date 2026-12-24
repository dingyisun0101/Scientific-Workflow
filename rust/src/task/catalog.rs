//! Deterministic compiled execution-unit discovery and validation.

use std::collections::BTreeMap;

use thiserror::Error;

use crate::config::ResolvedExecutionUnitParameters;
use crate::observation::BoundObservationPlan;
use crate::state::{StateSchemaProvider, SystemStateSchema};

use super::definition::Task;
use super::execution::LiveSimulation;
use super::unit::StateSimulation;
use super::{ComputeRequirement, TaskResult};

/// One immutable association between a manifest execution-unit key and compiled Rust behavior.
#[derive(Clone, Copy)]
pub struct WorkloadRegistration {
    key: &'static str,
    binding: Binding,
    task_local: bool,
    thread_count_invariant: bool,
    compute: ComputeRequirement,
}

type MakeSimulation =
    fn(ResolvedExecutionUnitParameters, Box<str>, SystemStateSchema, BoundObservationPlan) -> Task;
#[derive(Clone, Copy)]
enum Binding {
    Simulation {
        make_task: MakeSimulation,
        preflight: fn(
            &ResolvedExecutionUnitParameters,
            &SystemStateSchema,
        ) -> TaskResult<BoundObservationPlan>,
        standard_state_schema: fn() -> Option<StateSchemaProvider>,
    },
    Calculation {
        make: fn(ResolvedExecutionUnitParameters) -> Task,
        validate: fn(&ResolvedExecutionUnitParameters) -> TaskResult,
    },
}

impl WorkloadRegistration {
    /// Registers a native state-backed simulation.
    pub const fn state<U: StateSimulation + Send>(key: &'static str, _: super::Pool) -> Self {
        Self {
            key,
            task_local: false,
            compute: U::COMPUTE,
            thread_count_invariant: U::THREAD_COUNT_INVARIANT,
            binding: Binding::Simulation {
                make_task: Task::for_execution_unit::<U>,
                preflight: preflight_execution_unit::<U>,
                standard_state_schema: U::standard_state_schema,
            },
        }
    }

    /// Registers a native deferred simulation.
    pub const fn simulation<M: crate::simulation::Simulation>(
        key: &'static str,
        _: super::Pool,
    ) -> Self
    where
        M::Running: Send,
    {
        Self::model::<M>(key, false, |p, state, schema, plan| {
            Task::for_simulation::<M, super::Pool>(p, state, schema, plan, |host, unit| {
                host.compute(&mut || unit.step())
            })
        })
    }

    /// Registers a task-local simulation.
    pub const fn local_simulation<M: crate::simulation::Simulation>(
        key: &'static str,
        _: super::Local,
    ) -> Self {
        Self::model::<M>(key, true, |p, state, schema, plan| {
            Task::for_simulation::<M, super::Local>(p, state, schema, plan, |_, unit| unit.step())
        })
    }

    const fn model<M: crate::simulation::Simulation>(
        key: &'static str,
        task_local: bool,
        make_task: MakeSimulation,
    ) -> Self {
        Self {
            key,
            task_local,
            compute: M::COMPUTE,
            thread_count_invariant: M::THREAD_COUNT_INVARIANT,
            binding: Binding::Simulation {
                make_task,
                preflight: crate::simulation::preflight_simulation::<M>,
                standard_state_schema: || Some(M::observation_schema()),
            },
        }
    }

    /// Registers a native calculation.
    pub const fn calculation<C: super::Calculation + Send>(
        key: &'static str,
        _: super::Pool,
    ) -> Self
    where
        C::Output: Send,
    {
        Self::solve::<C>(key, false, |p| {
            Task::for_calculation::<C>(p, super::calculation::CalculationDefinition::<C>::native)
        })
    }

    /// Registers a task-local calculation.
    pub const fn local_calculation<C: super::Calculation>(
        key: &'static str,
        _: super::Local,
    ) -> Self {
        Self::solve::<C>(key, true, |p| {
            Task::for_calculation::<C>(p, |p| {
                super::calculation::CalculationDefinition::new(
                    p,
                    |_, model: &mut C, context, id| model.poll(context, id),
                )
            })
        })
    }

    const fn solve<C: super::Calculation>(
        key: &'static str,
        task_local: bool,
        make: fn(ResolvedExecutionUnitParameters) -> Task,
    ) -> Self {
        Self {
            key,
            task_local,
            compute: C::COMPUTE,
            thread_count_invariant: C::THREAD_COUNT_INVARIANT,
            binding: Binding::Calculation {
                make,
                validate: |p| {
                    C::define(p.decode()?)?;
                    Ok(())
                },
            },
        }
    }

    fn adapter(self) -> &'static str {
        if self.task_local {
            "staged-suite"
        } else {
            "native"
        }
    }

    pub(crate) fn validate(
        self,
        parameters: &ResolvedExecutionUnitParameters,
    ) -> TaskResult<Option<Task>> {
        if self.task_local && self.compute == ComputeRequirement::WorkflowPool {
            return Err("task-local workloads require backend-managed compute".into());
        }
        if !self.task_local || self.compute != ComputeRequirement::BackendManaged {
            parameters.placement().check(crate::Device::Cpu)?;
        }
        match (self.binding, parameters.is_calculation()) {
            (Binding::Calculation { make, validate }, true) => {
                validate(parameters)?;
                Ok(Some(make(parameters.clone()).with_adapter(self.adapter())))
            }
            (Binding::Simulation { .. }, false) => Ok(None),
            _ => Err("registered workload form does not match study selector".into()),
        }
    }

    pub(crate) fn make_task(
        self,
        parameters: ResolvedExecutionUnitParameters,
        state: Box<str>,
        schema: SystemStateSchema,
        plan: BoundObservationPlan,
    ) -> Task {
        let Binding::Simulation { make_task, .. } = self.binding else {
            unreachable!("validated form")
        };
        make_task(parameters, state, schema, plan).with_adapter(self.adapter())
    }
    pub(crate) fn preflight(
        self,
        parameters: &ResolvedExecutionUnitParameters,
        schema: &SystemStateSchema,
    ) -> TaskResult<BoundObservationPlan> {
        let Binding::Simulation { preflight, .. } = self.binding else {
            return Err("calculation has no recording".into());
        };
        preflight(parameters, schema)
    }
    pub(crate) fn standard_state_schema(self) -> Option<StateSchemaProvider> {
        match self.binding {
            Binding::Simulation {
                standard_state_schema,
                ..
            } => standard_state_schema(),
            _ => None,
        }
    }
    /// Returns the admission contract selected by the unit type.
    pub(crate) const fn compute_requirement(self) -> ComputeRequirement {
        self.compute
    }

    pub(crate) const fn thread_count_invariant(self) -> bool {
        self.thread_count_invariant
    }
}

inventory::collect!(WorkloadRegistration);

/// An immutable, key-sorted collection of compiled execution-unit registrations.
#[derive(Clone)]
pub(crate) struct ExecutionUnitCatalog {
    registrations: BTreeMap<&'static str, WorkloadRegistration>,
}

impl ExecutionUnitCatalog {
    /// Discovers all linked simulation and calculation declarations, then validates and sorts it.
    pub(crate) fn discovered() -> Result<Self, ExecutionUnitCatalogError> {
        Self::from_registrations(inventory::iter::<WorkloadRegistration>.into_iter().copied())
    }

    /// Applies the discovery validation path to one registration iterator.
    pub(crate) fn from_registrations(
        registrations: impl IntoIterator<Item = WorkloadRegistration>,
    ) -> Result<Self, ExecutionUnitCatalogError> {
        let mut by_key = BTreeMap::new();
        for registration in registrations {
            validate_key(registration.key)?;
            if by_key.insert(registration.key, registration).is_some() {
                return Err(ExecutionUnitCatalogError::DuplicateKey {
                    key: registration.key.to_owned(),
                });
            }
        }
        Ok(Self {
            registrations: by_key,
        })
    }

    pub(crate) fn get(&self, key: &str) -> Option<WorkloadRegistration> {
        self.registrations.get(key).copied()
    }
}

impl std::fmt::Debug for ExecutionUnitCatalog {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("ExecutionUnitCatalog")
            .field("keys", &self.registrations.keys())
            .finish()
    }
}

/// A failure while validating compiled execution-unit declarations.
#[derive(Debug, Error)]
#[non_exhaustive]
pub(crate) enum ExecutionUnitCatalogError {
    /// A registration key is empty or contains surrounding whitespace.
    #[error(
        "execution-unit registration key `{key}` must be nonempty and contain no surrounding whitespace"
    )]
    InvalidKey {
        /// Rejected compiled key.
        key: String,
    },
    /// Two compiled execution units use the same stable key.
    #[error("execution-unit registration key `{key}` is declared more than once")]
    DuplicateKey {
        /// Repeated compiled key.
        key: String,
    },
}

fn validate_key(key: &str) -> Result<(), ExecutionUnitCatalogError> {
    if key.is_empty() || key.trim() != key {
        Err(ExecutionUnitCatalogError::InvalidKey {
            key: key.to_owned(),
        })
    } else {
        Ok(())
    }
}

fn preflight_execution_unit<U>(
    parameters: &ResolvedExecutionUnitParameters,
    schema: &SystemStateSchema,
) -> TaskResult<BoundObservationPlan>
where
    U: StateSimulation,
{
    if parameters.simulation_plan().is_some() {
        return Err("a simulation task requires a registered Simulation implementation".into());
    }
    let constants: U::Constants = parameters.decode()?;
    let plan = U::preflight(&constants, schema)?;
    Ok(BoundObservationPlan::bind(plan, schema)?)
}
