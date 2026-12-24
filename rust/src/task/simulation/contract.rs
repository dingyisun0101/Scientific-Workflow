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
    const COMPUTE: ComputeRequirement = ComputeRequirement::BackendManagedNativeCpu;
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
pub trait RunningSimulation: 'static {
    /// Authoritative scientific coordinate after the last completed transition.
    fn time(&self) -> StateTime;
    /// Performs one bounded, complete scientific iteration and joins backend work.
    fn advance(&mut self) -> UnitResult;
    /// Maximum number of numerical steps before returning to Workflow.
    fn batch_limit(&self) -> u64 {
        1
    }
    /// Respect the next sample and stop boundary. Returning earlier is allowed.
    fn advance_by(&mut self, _limit: u64) -> UnitResult {
        self.advance()
    }
    /// Ensemble size, fixed at initialization.
    fn member_count(&self) -> usize {
        1
    }
    /// Stable ensemble key. Single models inherit their registration key.
    fn member_identity(&self, _index: usize) -> Option<&str> {
        None
    }
    /// Per-member coordinate for ensembles with different stopping points.
    fn member_time(&self, _index: usize) -> StateTime {
        self.time()
    }
    /// Absolute horizon for this member, fixed at initialization. The study
    /// target is the upper bound and the default when this returns `None`.
    fn member_target_iteration(&self, _index: usize) -> Option<u64> {
        None
    }
    /// Structured terminal evidence, borrowed only for a completed member.
    /// Returning a reason does not by itself declare scientific completion.
    fn completion_reason(
        &self,
        _index: usize,
    ) -> Option<&serde_json::Map<String, serde_json::Value>> {
        None
    }
    /// Scientific completion may precede the study target.
    fn finished(&self, _index: usize) -> bool {
        false
    }
    /// Collect requested measurements in order. Override to share numerical work.
    fn collect<'a>(&self, requests: &[ObservationRequest<'a>]) -> UnitResult<Vec<Observed<'a>>> {
        requests
            .iter()
            .map(|request| {
                Ok(request.measured(self.observe_member(request.index, request.observable)?))
            })
            .collect()
    }
    /// Member-specific observation. Single models implement observe.
    fn observe_member(&self, _index: usize, observable: &str) -> UnitResult<super::Measurement> {
        self.observe(observable)
    }
    /// Evaluates one declared observable, including necessary backend reductions.
    fn observe(&self, observable: &str) -> UnitResult<super::Measurement>;
}

/// Requested measurement at one confirmed boundary.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ObservationRequest<'a> {
    /// Stable member slot.
    pub index: usize,
    /// Member's scientific identity.
    pub member: &'a str,
    /// Confirmed coordinate.
    pub time: StateTime,
    /// Name bound in the observation schema.
    pub observable: &'a str,
}
impl<'a> ObservationRequest<'a> {
    /// Attach a value while retaining the request identity.
    pub fn measured(self, value: super::Measurement) -> Observed<'a> {
        Observed {
            request: self,
            value,
        }
    }
}

/// An owned response associated with its requested boundary.
pub struct Observed<'a> {
    pub(super) request: ObservationRequest<'a>,
    pub(super) value: super::Measurement,
}
