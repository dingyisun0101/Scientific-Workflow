//! Generic application workloads behind one uniform runtime definition.
//!
//! Application authors implement the simulation or calculation contract and
//! register the implementation with
//! `#[scientific_workflow::simulation("key")]`.
//! StudyPlan creates execution-unit tasks from registrations plus resolved constants and
//! creates program tasks directly from declarative executable paths. Python
//! declarations are lowered by Config to the same program boundary. All use
//! one private Task definition; adapters and execution ports remain crate-private.

mod bounded;
pub use bounded::{Bounded, progress};
mod calculation;
mod catalog;
mod placement;
pub use calculation::{Calculation, CalculationStep};
pub use placement::{Device, Placement, Precision};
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

#[cfg(all(test, feature = "native", feature = "macros"))]
#[path = "task/tests/task_workflow.rs"]
mod task_workflow_tests;

#[doc(hidden)]
pub use catalog::WorkloadRegistration;
pub(crate) use catalog::{ExecutionUnitCatalog, ExecutionUnitCatalogError};
pub(crate) use definition::{ExecutionUnitTaskProvenance, Task, TaskKind};
#[doc(hidden)]
pub use execution::{Local, Pool};
pub(crate) use execution::{
    MemberInitialization, ProgramTaskInvocation, TaskDefinition, TaskExecutionHost,
};
/// Result returned by execution-unit construction and steps.
pub type UnitResult<T = ()> = Result<T, Box<dyn std::error::Error + Send + Sync + 'static>>;
pub(crate) type TaskResult<T = ()> = UnitResult<T>;
#[cfg(feature = "native")]
pub use unit::StateSimulation;
pub use unit::{InitializationContext, MemberCompletion, MemberView, SeedError};
pub(crate) use unit::{SEED_DERIVATION_ALGORITHM, derive_program_seed};
