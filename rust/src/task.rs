//! Generic application workloads behind one uniform runtime definition.
//!
//! Application authors implement the crate-root [`ExecutionUnit`] contract and
//! register the implementation with
//! `#[scientific_workflow::execution_unit("key")]`.
//! StudyPlan creates execution-unit tasks from registrations plus resolved constants and
//! creates program tasks directly from declarative executable paths. Python
//! declarations are lowered by Config to the same program boundary. All use
//! one private Task definition; adapters and execution ports remain crate-private.

mod catalog;
mod context;
pub use context::TaskContext;
mod definition;
pub mod dependencies;
mod execution;
mod resources;
pub use resources::{BackendEnvironment, BackendOptions, GpuAllocation};
pub use resources::{ComputeRequirement, CpuAllocation};
pub mod project;
/// Deferred model authoring with automatic Workflow execution and observation.
pub mod simulation;
mod unit;

#[cfg(test)]
#[path = "task/tests/task_workflow.rs"]
mod task_workflow_tests;

#[doc(hidden)]
pub use catalog::ExecutionUnitRegistration;
pub(crate) use catalog::{ExecutionUnitCatalog, ExecutionUnitCatalogError};
pub(crate) use definition::{ExecutionUnitTaskProvenance, Task, TaskKind};
pub(crate) use execution::{
    MemberInitialization, ProgramTaskInvocation, TaskDefinition, TaskExecutionHost,
};
/// Result returned by execution-unit construction and steps.
pub type UnitResult<T = ()> = Result<T, Box<dyn std::error::Error + Send + Sync + 'static>>;
pub(crate) type TaskResult<T = ()> = UnitResult<T>;
pub use unit::{ExecutionUnit, InitializationContext, MemberCompletion, MemberView, SeedError};
pub(crate) use unit::{SEED_DERIVATION_ALGORITHM, derive_program_seed};
