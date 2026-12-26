//! Staged numerical operations under one Workflow admission.
//! Build one Context per workload and share it across all coordinated runs.
mod context;
mod managed;
mod report;
pub use crate::simulation::{RunningSimulation, Simulation};
pub use crate::{Calculation, CalculationStep};
pub use context::{Context, Prepared};
pub use managed::{ManagedRun, NamedBindings};
pub use report::{ExecutionReport, PlanReport, RunReport};
pub use staged_compute as compute;
#[cfg(test)]
mod tests;

#[doc(hidden)]
pub const ADAPTER: crate::task::Local = crate::task::Local { _private: () };
