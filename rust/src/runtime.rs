//! Execution of a completely validated immutable study.
//!
//! Runtime owns active mechanics only: output scopes, replicate and phase
//! scheduling, task admission, cooperative cancellation, and automatic
//! persistence lifecycle. It owns the lifecycle observer contract consumed by
//! the automatically composed UI.
//! It accepts only a completed StudyPlan and never opens project declarations or
//! binds execution unit keys itself.

mod campaign;
mod control;
pub(crate) use campaign::{StudyExecutor, execute_campaign};
mod disk;
mod error;
mod event;
mod execution;
mod output;
mod presentation;
mod program;
mod resources;
mod reuse;
mod summary;

#[cfg(all(test, feature = "native", feature = "macros"))]
#[path = "runtime/tests/runtime_workflow.rs"]
pub(crate) mod runtime_workflow_tests;

pub use error::RuntimeError;
pub(crate) use event::RuntimeEvent;
pub(crate) use execution::execute_at;
#[cfg(test)]
pub(crate) use execution::execute_with_observer;
#[cfg(test)]
pub(crate) use execution::execute_with_observer_options;
pub(crate) use presentation::{PresentationFailure, RuntimeObserver};
#[cfg(test)]
pub(crate) use summary::{RunSummary, TaskRunKind, TaskRunSummary};

pub(crate) use control::RunControl;

pub(crate) use program::check_prerequisites;

#[cfg(all(test, feature = "native", feature = "macros"))]
#[path = "runtime/tests/reuse_npy_filters.rs"]
mod reuse_npy_filter_tests;
