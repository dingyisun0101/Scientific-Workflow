use serde::de::DeserializeOwned;

use crate::{
    ComputeRequirement, InitializationContext, UnitResult,
    state::{StateSchemaProvider, StateTime},
};

/// A deferred model, constructed from one complete scientific parameter value.
///
/// `define` is effect-free: retain recipes and validate metadata, without filling
/// numerical storage, reading files or launching workers. `start` receives verified
/// input access, named seed streams and admitted resources through its context.
/// Implement this integration contract beside an independently usable model.
pub trait Simulation: Send + Sized + 'static {
    /// Strict, Config-decoded scientific parameters.
    type Parameters: DeserializeOwned + 'static;
    /// Independent live simulation returned by initialization.
    type Running: RunningSimulation;
    /// Resource ownership required by this model before initialization.
    const COMPUTE: ComputeRequirement;
    /// Scientific invariance under Workflow-managed pool resizing, when relevant.
    const THREAD_COUNT_INVARIANT: bool = false;

    /// Declares the stable names and metadata of available observables.
    fn observation_schema() -> StateSchemaProvider;
    /// Describes one reusable model without materializing numerical state.
    fn define(parameters: Self::Parameters) -> UnitResult<Self>;
    /// Starts one independent run under Workflow's admitted resource lifetime.
    fn start(self, initialization: &InitializationContext) -> UnitResult<Self::Running>;
}

/// The small scientific protocol consumed by Workflow's simulation adapter.
///
/// A model may expose richer typed observation and advancement methods directly.
/// This integration boundary resolves configured observation names outside all
/// numerical loops. Every observation must be an independent owned host result.
pub trait RunningSimulation: Send + 'static {
    /// Authoritative scientific coordinate after the last completed transition.
    fn time(&self) -> StateTime;
    /// Performs one bounded, complete scientific iteration and joins backend work.
    fn advance(&mut self) -> UnitResult;
    /// Evaluates one declared observable, including necessary backend reductions.
    fn observe(&self, observable: &str) -> UnitResult<super::Measurement>;
}
