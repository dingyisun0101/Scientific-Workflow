//! Unified ownership of task admission and task-private compute pools.

mod admission;
mod compute;

use serde_json::Value;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use crate::config::ComputeMode;
use crate::task::TaskResult;

use admission::{ResourceBudget, ResourceLease};
use compute::{ComputeCoordinator, ComputeError, ComputeLease};

/// One process-wide resource authority shared by every scheduler.
#[derive(Clone)]
pub(super) struct ResourceCoordinator {
    backend_options: crate::task::BackendOptions,
    working: Arc<Mutex<BTreeMap<(u64, u64), WorkingTask>>>,
    reported: Arc<Mutex<ReportedAllocations>>,
    total_threads: usize,
    admission: ResourceBudget,
    compute: ComputeCoordinator,
}

struct WorkingTask {
    identity: Box<str>,
    external_threads: Option<usize>,
}
#[derive(Default)]
struct ReportedAllocations {
    at: Option<Instant>,
    values: Vec<(u64, Box<str>, usize)>,
}

/// The complete resource request made before a task becomes working.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum TaskResourceRequirement {
    AutoInProcess,
    /// Whole-budget numerical execution owned by the unit's backend.
    BackendManaged,
    /// Fixed-capacity CPU-only native execution, without a Workflow pool.
    BackendManagedNativeCpu {
        threads: usize,
    },
    IsolatedInProcess {
        threads: usize,
    },
    External {
        threads: usize,
    },
}

/// One lifetime lease coupling task admission with any task-private compute pool.
pub(super) struct TaskResourceLease {
    coordinator: ResourceCoordinator,
    requirement: TaskResourceRequirement,
    compute: Option<ComputeLease>,
    // Declared after `compute` so admission is released only after the pool
    // unregisters during field destruction.
    _admission: Arc<AdmittedTask>,
}

impl ResourceCoordinator {
    pub(super) fn new(total_threads: usize, mode: ComputeMode) -> Self {
        Self {
            backend_options: crate::task::BackendOptions::Cpu,
            working: Arc::default(),
            reported: Arc::default(),
            total_threads,
            admission: ResourceBudget::new(total_threads),
            compute: ComputeCoordinator::new(total_threads, mode),
        }
    }

    /// Sets the operational envelope without importing a numerical runtime.
    pub(super) fn with_backend_options(mut self, options: crate::task::BackendOptions) -> Self {
        self.backend_options = options;
        self
    }

    pub(super) fn try_acquire(
        &self,
        requirement: TaskResourceRequirement,
    ) -> Option<TaskResourceLease> {
        if matches!(requirement, TaskResourceRequirement::BackendManagedNativeCpu { threads } if threads == 0 || threads > self.total_threads)
        {
            return None;
        }
        let admission_requirement = match requirement {
            TaskResourceRequirement::AutoInProcess => admission::ResourceRequirement::AutoInProcess,
            TaskResourceRequirement::BackendManaged => {
                admission::ResourceRequirement::IsolatedInProcess {
                    threads: self.total_threads,
                }
            }
            TaskResourceRequirement::BackendManagedNativeCpu { threads } => {
                admission::ResourceRequirement::IsolatedInProcess { threads }
            }
            TaskResourceRequirement::IsolatedInProcess { threads } => {
                admission::ResourceRequirement::IsolatedInProcess { threads }
            }
            TaskResourceRequirement::External { threads } => {
                admission::ResourceRequirement::External { threads }
            }
        };
        self.admission
            .try_acquire(admission_requirement)
            .map(|admission| TaskResourceLease {
                coordinator: self.clone(),
                requirement,
                compute: None,
                _admission: Arc::new(AdmittedTask {
                    key: OnceLock::new(),
                    working: self.working.clone(),
                    _lease: admission,
                }),
            })
    }

    pub(super) fn publish_allocations(
        &self,
        presentation: &super::presentation::RuntimePresentation,
        force: bool,
    ) -> Result<(), super::RuntimeError> {
        let mut reported = self
            .reported
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if !force
            && reported
                .at
                .is_some_and(|at| at.elapsed() < Duration::from_millis(50))
        {
            return Ok(());
        }
        let working = self
            .working
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let compute = self.compute.allocations();
        let values = working
            .iter()
            .map(|(key, task)| {
                (
                    key.0,
                    task.identity.clone(),
                    task.external_threads
                        .unwrap_or_else(|| compute.get(key).copied().unwrap_or(0)),
                )
            })
            .collect::<Vec<_>>();
        drop(working);
        if reported.at.is_none() || values != reported.values {
            presentation.publish(super::RuntimeEvent::ThreadAllocations {
                allocations: &values,
                budget: self.total_threads,
            })?;
            reported.values = values;
        }
        reported.at = Some(Instant::now());
        Ok(())
    }
}

impl TaskResourceLease {
    pub(super) fn activate(
        &mut self,
        replicate: u64,
        output_ordinal: u64,
        identity: &str,
    ) -> Result<(), ComputeError> {
        self._admission
            .key
            .set((replicate, output_ordinal))
            .expect("a task activates its admission exactly once");
        self.coordinator
            .working
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .insert(
                (replicate, output_ordinal),
                WorkingTask {
                    identity: identity.into(),
                    external_threads: match self.requirement {
                        TaskResourceRequirement::External { threads } => Some(threads),
                        TaskResourceRequirement::BackendManaged => {
                            Some(self.coordinator.total_threads)
                        }
                        TaskResourceRequirement::BackendManagedNativeCpu { threads } => {
                            Some(threads)
                        }
                        _ => None,
                    },
                },
            );
        let fixed_threads = match self.requirement {
            TaskResourceRequirement::AutoInProcess => None,
            TaskResourceRequirement::IsolatedInProcess { threads } => Some(threads),
            TaskResourceRequirement::External { .. }
            | TaskResourceRequirement::BackendManaged
            | TaskResourceRequirement::BackendManagedNativeCpu { .. } => {
                return Ok(());
            }
        };
        self.compute = Some(self.coordinator.compute.register(
            replicate,
            output_ordinal,
            fixed_threads,
        )?);
        Ok(())
    }

    pub(super) fn publish_allocations(
        &self,
        presentation: &super::presentation::RuntimePresentation,
    ) -> Result<(), super::RuntimeError> {
        self.coordinator.publish_allocations(presentation, true)
    }

    pub(super) const fn threads(&self) -> usize {
        match self.requirement {
            TaskResourceRequirement::AutoInProcess | TaskResourceRequirement::BackendManaged => {
                self.coordinator.total_threads
            }
            TaskResourceRequirement::IsolatedInProcess { threads }
            | TaskResourceRequirement::External { threads }
            | TaskResourceRequirement::BackendManagedNativeCpu { threads } => threads,
        }
    }

    pub(super) fn run(&self, operation: &mut (dyn FnMut() -> TaskResult + Send)) -> TaskResult {
        if matches!(
            self.requirement,
            TaskResourceRequirement::BackendManaged
                | TaskResourceRequirement::BackendManagedNativeCpu { .. }
        ) {
            return operation();
        }
        self.compute
            .as_ref()
            .expect("execution-unit task activated its compute allocation")
            .run(operation)
    }

    /// Retains real admission for resident objects that outlive the task host.
    pub(super) fn cpu_allocation(&self) -> Option<crate::task::CpuAllocation> {
        matches!(
            self.requirement,
            TaskResourceRequirement::BackendManaged
                | TaskResourceRequirement::BackendManagedNativeCpu { .. }
        )
        .then(|| crate::task::CpuAllocation::new(self.threads(), self._admission.clone()))
    }

    /// Coupled admission protects the entire visible accelerator envelope initially.
    pub(super) fn gpu_allocation(&self) -> Option<crate::task::GpuAllocation> {
        (self.requirement == TaskResourceRequirement::BackendManaged
            && matches!(
                self.coordinator.backend_options,
                crate::task::BackendOptions::Mixed { .. }
            ))
        .then(|| {
            crate::task::GpuAllocation::new(
                self.coordinator.backend_options.clone(),
                self._admission.clone(),
            )
        })
    }

    pub(super) fn compute_provenance(&self) -> Option<Value> {
        if let TaskResourceRequirement::BackendManagedNativeCpu { threads } = self.requirement {
            return Some(
                serde_json::json!({"ownership":"backend", "resource":"backend_managed_native_cpu", "capacity":threads, "execution":{"mode":"cpu"}, "gpu_scope":null}),
            );
        }
        if self.requirement == TaskResourceRequirement::BackendManaged {
            Some(
                serde_json::json!({"ownership": "backend", "resource": "backend_managed", "capacity": self.coordinator.total_threads, "execution": self.coordinator.backend_options, "gpu_scope": self.gpu_allocation().map(|_| "process_visible")}),
            )
        } else {
            self.compute.as_ref().map(ComputeLease::provenance)
        }
    }
}

/// Couples truthful allocation reporting and admission to the final resource owner.
struct AdmittedTask {
    /// Assigned once when an admitted task becomes working.
    key: OnceLock<(u64, u64)>,
    /// Reports the reservation even if resident values outlive their task host.
    working: Arc<Mutex<BTreeMap<(u64, u64), WorkingTask>>>,
    /// Released only after the final backend token and host lease disappear.
    _lease: ResourceLease,
}

impl Drop for AdmittedTask {
    fn drop(&mut self) {
        if let Some(key) = self.key.get() {
            self.working
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .remove(key);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runtime::{PresentationFailure, RuntimeEvent, RuntimeObserver};

    #[test]
    fn native_backend_grants_share_fixed_capacity_and_retain_admission() {
        let coordinator = ResourceCoordinator::new(4, ComputeMode::Auto).with_backend_options(
            crate::task::BackendOptions::Mixed {
                gpu_device: None,
                gpu_memory_limit_bytes: None,
                require_gpu: true,
            },
        );
        assert!(
            coordinator
                .try_acquire(TaskResourceRequirement::BackendManagedNativeCpu { threads: 0 })
                .is_none()
        );
        assert!(
            coordinator
                .try_acquire(TaskResourceRequirement::BackendManagedNativeCpu { threads: 5 })
                .is_none()
        );
        let mut first = coordinator
            .try_acquire(TaskResourceRequirement::BackendManagedNativeCpu { threads: 2 })
            .unwrap();
        let mut second = coordinator
            .try_acquire(TaskResourceRequirement::BackendManagedNativeCpu { threads: 2 })
            .unwrap();
        first.activate(0, 0, "first native").unwrap();
        second.activate(1, 0, "second native").unwrap();
        assert!(coordinator.compute.allocations().is_empty());
        assert!(first.gpu_allocation().is_none());
        let caller = std::thread::current().id();
        first
            .run(&mut || {
                assert_eq!(std::thread::current().id(), caller);
                Ok(())
            })
            .unwrap();
        let token = first.cpu_allocation().unwrap();
        assert_eq!(token.capacity(), 2);
        assert_eq!(first.compute_provenance().unwrap()["capacity"], 2);
        assert_eq!(
            first.compute_provenance().unwrap()["execution"]["mode"],
            "cpu"
        );
        drop(first);
        assert_eq!(coordinator.working.lock().unwrap().len(), 2);
        assert!(
            coordinator
                .try_acquire(TaskResourceRequirement::BackendManagedNativeCpu { threads: 1 })
                .is_none()
        );
        drop(token);
        assert_eq!(coordinator.working.lock().unwrap().len(), 1);
        assert!(
            coordinator
                .try_acquire(TaskResourceRequirement::BackendManagedNativeCpu { threads: 2 })
                .is_some()
        );
        drop(second);
        assert!(coordinator.working.lock().unwrap().is_empty());
    }

    #[cfg(feature = "staged-suite")]
    #[test]
    fn retained_staged_plan_blocks_readmission_until_last_clone() {
        use crate::staged::{
            Context,
            compute::{Counter, Executor},
        };
        let coordinator = ResourceCoordinator::new(4, ComputeMode::Auto);
        let request = TaskResourceRequirement::BackendManagedNativeCpu { threads: 4 };
        let lease = coordinator.try_acquire(request).unwrap();
        let init = crate::InitializationContext::new(None, 0, "a", "a")
            .with_cpu_allocation(lease.cpu_allocation());
        let ctx = Context::new(&init).unwrap();
        let mut x = ctx.manifest().field(Counter, [1]).unwrap();
        let step = ctx
            .manifest()
            .ordered(&mut x, |mut state| {
                state.update("increment", |x, y| {
                    y[0] = x[0] + 1;
                    Ok(())
                })
            })
            .unwrap();
        let plan = ctx
            .prepare(&ctx.manifest().program().transition(step))
            .unwrap();
        let escaped = plan.plan().clone();
        drop((lease, init, ctx, plan));
        assert!(coordinator.try_acquire(request).is_none());
        drop(escaped);
        let next = coordinator.try_acquire(request).unwrap();
        assert!(coordinator.try_acquire(request).is_none());
        drop(next);
    }

    #[test]
    fn mixed_admission_survives_until_the_final_gpu_owner() {
        let options = crate::task::BackendOptions::Mixed {
            gpu_device: Some("test-device-identity".into()),
            gpu_memory_limit_bytes: std::num::NonZeroUsize::new(1024),
            require_gpu: true,
        };
        let coordinator =
            ResourceCoordinator::new(4, ComputeMode::Auto).with_backend_options(options.clone());
        let lease = coordinator
            .try_acquire(TaskResourceRequirement::BackendManaged)
            .unwrap();
        let cpu = lease.cpu_allocation().unwrap();
        let gpu = lease.gpu_allocation().unwrap();
        assert_eq!(gpu.options(), &options);
        assert_eq!(
            lease.compute_provenance().unwrap()["gpu_scope"],
            "process_visible"
        );
        drop((lease, cpu));
        assert!(
            coordinator
                .try_acquire(TaskResourceRequirement::AutoInProcess)
                .is_none()
        );
        drop(gpu);
        assert!(
            coordinator
                .try_acquire(TaskResourceRequirement::AutoInProcess)
                .is_some()
        );
        let cpu_only = ResourceCoordinator::new(4, ComputeMode::Auto);
        assert!(
            cpu_only
                .try_acquire(TaskResourceRequirement::BackendManaged)
                .unwrap()
                .gpu_allocation()
                .is_none()
        );
    }

    #[test]
    fn backend_cpu_reserves_the_whole_budget_without_a_rayon_pool() {
        let coordinator = ResourceCoordinator::new(4, ComputeMode::Auto);
        let mut lease = coordinator
            .try_acquire(TaskResourceRequirement::BackendManaged)
            .unwrap();
        lease.activate(0, 0, "backend").unwrap();
        assert!(coordinator.compute.allocations().is_empty());
        lease
            .run(&mut || {
                assert!(rayon::current_thread_index().is_none());
                Ok(())
            })
            .unwrap();
        let allocation = lease.cpu_allocation().unwrap();
        assert_eq!(allocation.capacity(), 4);
        for request in [
            TaskResourceRequirement::AutoInProcess,
            TaskResourceRequirement::IsolatedInProcess { threads: 1 },
            TaskResourceRequirement::External { threads: 1 },
            TaskResourceRequirement::BackendManaged,
        ] {
            assert!(coordinator.try_acquire(request).is_none());
        }
        drop(lease);
        assert_eq!(coordinator.working.lock().unwrap().len(), 1);
        assert!(
            coordinator
                .try_acquire(TaskResourceRequirement::AutoInProcess)
                .is_none()
        );
        drop(allocation);
        assert!(coordinator.working.lock().unwrap().is_empty());
        assert!(
            coordinator
                .try_acquire(TaskResourceRequirement::AutoInProcess)
                .is_some()
        );
    }

    #[test]
    fn backend_failure_and_unwind_release_admission_after_the_last_owner() {
        let coordinator = ResourceCoordinator::new(2, ComputeMode::Auto);
        let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let mut lease = coordinator
                .try_acquire(TaskResourceRequirement::BackendManaged)
                .unwrap();
            lease.activate(0, 0, "failure").unwrap();
            assert!(lease.run(&mut || Err("backend failed".into())).is_err());
            panic!("unit panicked");
        }));
        assert!(outcome.is_err());
        assert!(
            coordinator
                .try_acquire(TaskResourceRequirement::BackendManaged)
                .is_some()
        );
    }

    #[test]
    fn allocation_reports_follow_rebalancing_and_external_release_across_replicates() {
        type Reports = Arc<Mutex<Vec<Vec<usize>>>>;
        struct Observer(Reports);
        impl RuntimeObserver for Observer {
            fn publish(&self, event: RuntimeEvent<'_>) -> Result<(), PresentationFailure> {
                if let RuntimeEvent::ThreadAllocations {
                    allocations,
                    budget,
                } = event
                {
                    let values: Vec<_> = allocations.iter().map(|item| item.2).collect();
                    assert!(values.iter().sum::<usize>() <= budget);
                    self.0.lock().unwrap().push(values);
                }
                Ok(())
            }
            fn cancellation_requested(&self) -> Result<bool, PresentationFailure> {
                Ok(false)
            }
            fn finish(&self) -> Result<(), PresentationFailure> {
                Ok(())
            }
        }
        let reports = Reports::default();
        let presentation =
            super::super::presentation::RuntimePresentation::new(Observer(reports.clone()));
        let coordinator = ResourceCoordinator::new(4, ComputeMode::Auto);
        coordinator
            .publish_allocations(&presentation, true)
            .unwrap();
        let mut first = coordinator
            .try_acquire(TaskResourceRequirement::AutoInProcess)
            .unwrap();
        first.activate(0, 0, "first").unwrap();
        first.publish_allocations(&presentation).unwrap();
        let mut second = coordinator
            .try_acquire(TaskResourceRequirement::AutoInProcess)
            .unwrap();
        second.activate(1, 0, "second").unwrap();
        second.publish_allocations(&presentation).unwrap();
        drop(first);
        second.publish_allocations(&presentation).unwrap();
        drop(second);
        let mut external = coordinator
            .try_acquire(TaskResourceRequirement::External { threads: 3 })
            .unwrap();
        external.activate(0, 1, "external").unwrap();
        external.publish_allocations(&presentation).unwrap();
        drop(external);
        coordinator
            .publish_allocations(&presentation, true)
            .unwrap();
        assert_eq!(
            *reports.lock().unwrap(),
            vec![vec![], vec![4], vec![2, 2], vec![4], vec![3], vec![]]
        );
    }
}
