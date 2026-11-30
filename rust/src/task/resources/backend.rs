//! Operational backend policy and opaque admission, without numerical dependencies.
use serde::Serialize;
use std::{num::NonZeroUsize, sync::Arc};

/// Operational execution policy supplied through runtime.json, not scientific parameters.
#[derive(Clone, Debug, Default, Serialize, PartialEq, Eq)]
#[serde(tag = "mode", rename_all = "snake_case", deny_unknown_fields)]
pub enum BackendOptions {
    /// Admit CPU execution only.
    #[default]
    Cpu,
    /// Admit CPU plus an exclusive accelerator envelope for automatic placement.
    Mixed {
        /// Optional stable device identity interpreted by the numerical backend.
        gpu_device: Option<String>,
        /// Optional per-device staged payload budget; allocator overhead is excluded.
        gpu_memory_limit_bytes: Option<NonZeroUsize>,
        /// Fail initialization when no usable GPU exists, instead of CPU fallback.
        require_gpu: bool,
    },
}

/// Opaque exclusive accelerator envelope retained through resident device storage.
///
/// This first generation reserves the process-visible accelerator set within the
/// active study's resource authority, while numerical execution selects one GPU.
/// Coupled whole-CPU admission prevents competing Workflow tasks across replicates.
/// This is not OS isolation or a reservation against unrelated processes/engines.
#[derive(Clone)]
pub struct GpuAllocation {
    options: BackendOptions,
    _lease: Arc<dyn Send + Sync>,
}

impl GpuAllocation {
    pub(crate) fn new(options: BackendOptions, lease: Arc<dyn Send + Sync>) -> Self {
        Self {
            options,
            _lease: lease,
        }
    }
    /// Immutable device restrictions and memory budget accepted with this lease.
    pub const fn options(&self) -> &BackendOptions {
        &self.options
    }
}

/// Actual backend initialization facts reported once by the application adapter.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct BackendEnvironment {
    /// Numerical implementation and version used by the adapter.
    pub implementation: String,
    /// Actual initialized device identities; these are eligibility, not per-kernel placement.
    pub devices: Vec<String>,
    /// Preserved fallback explanation when requested GPU execution was unavailable.
    pub fallback: Option<String>,
}
