//! Ordinary execution-unit authoring imports.
//!
//! Inspection, embedding, and completed-recording APIs remain available from
//! their owning module roots.

pub use crate::observation::{ObservationError, ObservationPlan, ObservationStream};
pub use crate::state::{
    PayloadInsertError, StateError, StateSeries, StateSeriesError, StateSeriesPushError, StateTime,
    SystemState, SystemStateSchema,
};
pub use crate::{
    BackendEnvironment, BackendOptions, ComputeRequirement, CpuAllocation, ExecutionUnit,
    GpuAllocation, InitializationContext, MemberCompletion, MemberView, SeedError, UnitResult,
    WorkflowError, run,
};

#[cfg(feature = "macros")]
pub use crate::execution_unit;

// Simulation authors use a reusable adapter rather than implementing task machinery.
#[cfg(feature = "macros")]
pub use crate::simulation;
pub use crate::simulation::{RunningSimulation, Simulation};
