//! Deferred scientific models registered directly with Workflow.
//!
//! Models own scientific time, numerical algorithms and named observations.
//! Workflow adapts their public protocol to admission, cancellation and recording.
//! This module has no numerical-backend dependency.

mod contract;
mod execution;
mod recording;

pub use crate::state::Measurement;
pub use contract::{ObservationRequest, Observed, RunningSimulation, Simulation};
pub(super) use execution::{SimulationExecution, initialize_simulation, preflight_simulation};

#[cfg(test)]
mod tests;
