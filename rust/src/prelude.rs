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
    BackendEnvironment, BackendOptions, Calculation, CalculationStep, ComputeRequirement,
    CpuAllocation, Device, GpuAllocation, InitializationContext, MemberCompletion, MemberView,
    Placement, Precision, SeedError, UnitResult, WorkflowError, run,
};

#[cfg(feature = "native")]
pub use crate::StateSimulation;
#[cfg(feature = "macros")]
pub use crate::calculation;

// Simulation authors use a reusable adapter rather than implementing task machinery.
#[cfg(feature = "macros")]
pub use crate::simulation;
pub use crate::simulation::{RunningSimulation, Simulation};
