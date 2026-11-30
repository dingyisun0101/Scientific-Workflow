//! Strict scientific run and recording declarations, owned by Config.

use std::{collections::BTreeMap, num::NonZeroU64};

use serde::Deserialize;

/// An iteration target expressed in the simulation's scientific coordinates.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RunUntil {
    pub(crate) iteration: u64,
}

/// A validated-by-Config task declaration retained through execution.
#[derive(Clone, Debug)]
pub(crate) struct SimulationPlan {
    pub(crate) run_until: RunUntil,
    pub(crate) record: BTreeMap<String, RecordingSchedule>,
}

/// Exactly one supported sampling declaration for a named model observable.
#[derive(Clone, Debug, Deserialize)]
#[serde(untagged)]
pub(crate) enum RecordingSchedule {
    Every(IterationSchedule),
    Boundaries(BoundarySchedule),
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct IterationSchedule {
    pub(crate) every_iterations: NonZeroU64,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct BoundarySchedule {
    pub(crate) at: Vec<Boundary>,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Boundary {
    Initial,
    Final,
}
