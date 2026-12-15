//! StudyPlan composition and preflight failures.

use std::path::{Path, PathBuf};

use thiserror::Error;

use crate::config::ConfigError;
use crate::state::StateError;
use crate::task::ExecutionUnitCatalogError;

/// A failure while compiling complete declared intent into an immutable study.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum StudyError {
    /// Config could not load or validate project declarations.
    #[error("failed to load project declarations")]
    Config(#[from] ConfigError),

    /// State rejected one centrally parsed named state-schema document.
    #[error("failed to validate state schema `{state}` from `{path}`")]
    State {
        /// Semantic state key declared by the study manifest.
        state: String,
        /// Canonical source document path retained by Config.
        path: PathBuf,
        /// Original State semantic-validation failure.
        #[source]
        source: StateError,
    },

    /// State rejected a static schema document supplied by a linked provider.
    #[error("failed to validate standard state-schema provider `{provider}`")]
    ProvidedState {
        /// Stable provider identity declared by the receiving execution unit.
        provider: String,
        /// Original State semantic-validation failure.
        #[source]
        source: StateError,
    },

    /// One standard provider declaration is invalid or conflicts with another.
    #[error("invalid standard state-schema provider `{provider}`: {reason}")]
    InvalidStateSchemaProvider {
        /// Rejected stable provider identity.
        provider: String,
        /// Stable explanation of the rejected declaration.
        reason: String,
    },

    /// Compiled execution-unit registrations are invalid or ambiguous.
    #[error("invalid compiled execution-unit registration: {reason}")]
    InvalidExecutionUnitRegistration {
        /// Stable explanation of the invalid or duplicate registration.
        reason: String,
    },

    /// A manifest task references no compiled execution unit.
    #[error("phase `{phase}` references unregistered execution unit `{execution_unit}`")]
    UnknownExecutionUnit {
        /// Phase containing the unresolved reference.
        phase: String,
        /// Stable execution-unit key requested by the manifest.
        execution_unit: String,
    },

    /// Automatic allocation selected an execution unit that does not permit
    /// thread-count changes between steps.
    #[error(
        "execution unit `{execution_unit}` in phase `{phase}` does not declare thread-count-invariant execution required by automatic compute allocation"
    )]
    AutoComputeRequiresInvariantUnit {
        /// Phase containing the incompatible unit.
        phase: String,
        /// Registered execution-unit key.
        execution_unit: String,
    },

    /// Backend-managed CPU work cannot be restricted to a partial process CPU set.
    #[error(
        "execution unit `{execution_unit}` in phase `{phase}` requires all {required} process CPU slots; study budget is {budget} and task request is {requested}"
    )]
    ExclusiveCpuBudget {
        /// Phase containing the incompatible invocation.
        phase: String,
        /// Registered execution-unit key.
        execution_unit: String,
        /// Process-visible CPU capacity.
        required: usize,
        /// Configured study-wide CPU budget.
        budget: usize,
        /// Effective task CPU request.
        requested: usize,
    },

    /// A native backend requested more fixed CPU capacity than can be admitted.
    #[error(
        "native CPU execution unit `{execution_unit}` in phase `{phase}` requests {requested} slots; study budget is {budget} and visible capacity is {visible}"
    )]
    NativeCpuBudget {
        /// Owning phase.
        phase: String,
        /// Registered unit key.
        execution_unit: String,
        /// Fixed task-local request, including its caller.
        requested: usize,
        /// Configured study budget.
        budget: usize,
        /// Process-visible CPU capacity.
        visible: usize,
    },

    /// Workflow-managed automatic pools cannot retain a fixed task request.
    #[error(
        "execution unit `{execution_unit}` in phase `{phase}` uses automatic Workflow pool allocation, which does not accept a fixed task thread count"
    )]
    AutoComputeFixedThreads {
        /// Owning phase.
        phase: String,
        /// Registered unit key.
        execution_unit: String,
    },

    /// A task omitted its state and its execution unit supplies no standard provider.
    #[error(
        "execution unit `{execution_unit}` in phase `{phase}` requires an explicit project state because it has no standard state-schema provider"
    )]
    MissingStateSchema {
        /// Phase containing the unresolved invocation.
        phase: String,
        /// Registered execution-unit key with no schema source.
        execution_unit: String,
    },

    /// Typed constants or observation-plan binding failed during execution-unit preflight.
    #[error(
        "execution unit `{execution_unit}` failed preflight for resolved parameters {ordinal} in phase `{phase}`"
    )]
    ExecutionUnitPreflight {
        /// Phase containing the rejected invocation.
        phase: String,
        /// Stable compiled execution-unit key.
        execution_unit: String,
        /// Deterministic parameter expansion ordinal.
        ordinal: u64,
        /// Original config, observation, or execution-unit declaration error.
        #[source]
        source: Box<dyn std::error::Error + Send + Sync + 'static>,
    },

    /// The total expanded task count cannot be represented by stable ordinals.
    #[error("the study contains more expanded task invocations than can be identified")]
    TaskIdentityOverflow,
}

impl From<ExecutionUnitCatalogError> for StudyError {
    fn from(source: ExecutionUnitCatalogError) -> Self {
        Self::InvalidExecutionUnitRegistration {
            reason: source.to_string(),
        }
    }
}

impl StudyError {
    pub(crate) fn state_schema(state: &str, path: &Path, source: StateError) -> Self {
        Self::State {
            state: state.to_owned(),
            path: path.to_path_buf(),
            source,
        }
    }

    pub(crate) fn execution_unit_preflight(
        phase: &str,
        execution_unit: &str,
        ordinal: u64,
        source: Box<dyn std::error::Error + Send + Sync + 'static>,
    ) -> Self {
        Self::ExecutionUnitPreflight {
            phase: phase.to_owned(),
            execution_unit: execution_unit.to_owned(),
            ordinal,
            source,
        }
    }
}
