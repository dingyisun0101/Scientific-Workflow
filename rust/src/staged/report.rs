//! Typed views of the reports shared by the adapter and durable task evidence.
use crate::{Device, Placement, UnitResult};
use serde::{Deserialize, Serialize};

/// One binding of a prepared plan.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RunReport {
    /// Absolute step at the beginning, including restored state.
    pub start: u64,
    /// Fully confirmed steps since the start of this binding.
    pub confirmed_steps: u64,
    /// Whether the current state can still be observed.
    pub valid: bool,
}
/// Placement and confirmed work for a single prepared plan.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlanReport {
    /// Zero-based ordinal within this grant.
    pub plan: usize,
    /// Selected placement of the recurring instructions.
    pub placement: Device,
    /// Selected implementation name.
    pub provider: String,
    /// Host worker count where applicable.
    pub workers: Option<usize>,
    /// Explanation for an unmet workload preference.
    pub fallback: Option<String>,
    /// Per-instruction placement diagnostics.
    pub reasons: Vec<String>,
    /// Independent instantiations in binding order.
    pub runs: Vec<RunReport>,
}
/// Evidence for a workload. A device identity establishes initialization only.
/// The step counts refer to managed numerical work, excluding native operations.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExecutionReport {
    /// Effective scientific precision for all bindings.
    pub precision: crate::Precision,
    /// Granted host capacity.
    pub threads: usize,
    /// Resource policy, Cpu or Mixed.
    pub mode: String,
    /// Requested task placement.
    pub preference: Placement,
    /// Initialized GPU, when available.
    pub device: Option<String>,
    /// Discovery or placement failure, if any.
    pub fallback: Option<String>,
    /// Common implementation, native if there are no plans, or multiple.
    pub provider: String,
    /// Union of the selected plan devices.
    pub placement: Device,
    /// Confirmed managed steps across bindings.
    pub confirmed_steps: u64,
    /// Confirmed steps with recurring device work, including mixed steps.
    pub gpu_steps: u64,
    /// Original evidence for diagnostics, including invalid runs.
    pub plans: Vec<PlanReport>,
}
impl ExecutionReport {
    pub(super) fn summarize(
        precision: crate::Precision,
        threads: usize,
        mixed: bool,
        preference: Placement,
        device: Option<String>,
        mut fallback: Option<String>,
        plans: Vec<PlanReport>,
    ) -> UnitResult<Self> {
        let mut confirmed_steps = 0u64;
        let mut gpu_steps = 0u64;
        let mut provider = plans.first().map_or("native", |p| p.provider.as_str());
        let mut placement = plans.first().map_or(Device::Cpu, |p| p.placement);
        for p in &plans {
            if p.provider != provider {
                provider = "multiple";
            }
            if p.placement != placement {
                placement = Device::Mixed;
            }
            if fallback.is_none() {
                fallback = p.fallback.clone().or_else(|| p.reasons.first().cloned());
            }
            for run in &p.runs {
                confirmed_steps = confirmed_steps
                    .checked_add(run.confirmed_steps)
                    .ok_or("step count overflow")?;
                if p.placement != Device::Cpu {
                    gpu_steps += run.confirmed_steps;
                }
            }
        }
        Ok(Self {
            precision,
            threads,
            mode: if mixed { "Mixed" } else { "Cpu" }.into(),
            preference,
            device,
            fallback,
            provider: provider.into(),
            placement,
            confirmed_steps,
            gpu_steps,
            plans,
        })
    }
}
