//! Admission facts and ownership without numerical backend dependencies.

use std::sync::Arc;

/// Selects who owns numerical parallelism during initialization and stepping.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum ComputeRequirement {
    /// Workflow installs each call in its admitted, task-private Rayon pool.
    #[default]
    WorkflowPool,
    /// The unit's backend owns numerical workers and accepts optional GPU admission.
    ///
    /// Workflow admits this unit exclusively across all replicates and invokes
    /// it directly, without installing a Rayon pool. Both the study budget and
    /// any isolated task request must equal the process-visible CPU capacity.
    /// Mixed runtime policy also supplies an exclusive accelerator envelope.
    /// The backend must join or synchronize its work before each call returns.
    BackendManaged,
    /// CPU-only native backend workers under a fixed task-local capacity.
    /// Calls run directly, with no Workflow Rayon pool or GPU grant. Native
    /// backend admission is retained through the final CPU allocation owner.
    /// Auto policy uses an explicit task request or one CPU; it never resizes
    /// this live allocation. JIT and device execution require `BackendManaged`.
    BackendManagedNativeCpu,
}

/// Immutable CPU admission retained for the lifetime of backend resources.
///
/// Workflow creates this token for an admitted backend-managed unit. Clone
/// it into the backend's resource owner so admission cannot end while resident
/// values survive. Dropping the last token releases the reservation after the
/// task's own lease has also ended. Capacity is a CPU budget, not a promise
/// about the number of operating-system worker threads a backend creates.
#[derive(Clone)]
pub struct CpuAllocation {
    capacity: usize,
    _lease: Arc<dyn Send + Sync>,
}

impl CpuAllocation {
    /// Couples accepted capacity to the runtime's actual admission guard.
    pub(crate) fn new(capacity: usize, lease: Arc<dyn Send + Sync>) -> Self {
        Self {
            capacity,
            _lease: lease,
        }
    }

    /// Returns the fixed admitted CPU capacity, including the calling thread.
    pub const fn capacity(&self) -> usize {
        self.capacity
    }
}
