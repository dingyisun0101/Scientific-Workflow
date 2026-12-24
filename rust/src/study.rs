//! Effect-free compilation of project declarations into executable scientific intent.
//!
//! Config remains the sole parser. StudyPlan composes its immutable output with
//! the retained central Config snapshot, compiled execution unit registrations,
//! already-resolved program/Python tasks, state semantics, deterministic
//! identities, phase organization, inferred operational plans, and complete
//! preflight. Runtime consumes a finished [`StudyPlan`] and never
//! reinterprets project JSON.

mod compilation;
mod error;
mod plan;

#[cfg(all(test, feature = "native", feature = "macros"))]
#[path = "study/tests/study_workflow.rs"]
mod study_workflow_tests;

pub use error::StudyError;
pub use plan::{
    PhasePlanSummary, PlanComputeMode, PlanFailurePolicy, PlanReplicateScheduling, PlanSummary,
    PlannedTaskKind, StudyPlan, TaskPlanSummary,
};
pub(crate) use plan::{StudyPhase, StudyTask};
