//! Central parsing and resolution of declarative Workflow project parameters.
//!
//! Ordinary applications do not call this subsystem: they write a study
//! manifest, separate runtime policy, named state-schema documents, and one arbitrary `parameters.json`
//! beneath the required `wf_configs` project directory. Config parses them once
//! into one immutable namespaced graph. StudyPlan retains that graph, uses typed
//! reserved views for workflow procedure, and binds execution-unit, generic program, or
//! environment-managed Python tasks from it.

mod document;
mod error;
mod expansion;
mod manifest;
#[cfg(test)]
pub(crate) use document::read_json as read_config_json;
#[cfg(test)]
pub(crate) use manifest::{ParsedManifest, parse as parse_manifest};
mod parameters;
mod program;
mod python;
pub(crate) use python::capture_key as python_capture_key;
mod backend;
mod campaign;
mod environment;
mod runtime;
pub(crate) use backend::BackendExecution;
mod simulation;
mod specification;
pub(crate) use simulation::{Boundary, RecordingSchedule, RunUntil, SimulationPlan};
mod store;
mod verification;
pub(crate) use campaign::{CampaignDeclaration, load_campaign};
pub(crate) use environment::validate_environment_name;
pub(crate) use runtime::{InterfaceMode, ReuseSource, RuntimeSettings, StorageTarget};
pub(crate) use verification::{VerificationSpecification, load_verification};

#[cfg(test)]
#[path = "config/tests/config_workflow.rs"]
mod config_workflow_tests;

pub(crate) use document::StateSchemaDocument;
pub use error::ConfigError;
pub(crate) use manifest::{
    ComputeMode, FailurePolicy, PersistenceSpecification, ReplicatePolicy, ReplicateScheduling,
    ReproductionSpecification, StudyManifest,
};
pub(crate) use parameters::ResolvedExecutionUnitParameters;
pub(crate) use program::ResolvedProgramTask;
pub(crate) use specification::{PhaseSpecification, ProjectSpecification, ResolvedTask};
pub(crate) use store::{Config, ConfigSnapshot};
