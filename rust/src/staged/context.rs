//! Translate Workflow's scoped grant into suite resources and policy.
use super::{
    ManagedRun,
    compute::{self, Bindings, ExecutionContext, Plan, Program, Projection, Selection},
};
use crate::{
    BackendEnvironment, BackendOptions, Device, InitializationContext, Placement, UnitResult,
};
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};

type Reports = Arc<Mutex<Vec<Value>>>;

/// Shared preparation environment. Cloning a plan retains its original grant.
#[derive(Clone)]
pub struct Context {
    gpu: Option<(String, [u64; 4])>,
    context: ExecutionContext,
    request: Placement,
    reports: Reports,
}

fn device(d: Device) -> compute::Device {
    match d {
        Device::Cpu => compute::Device::Cpu,
        Device::Gpu => compute::Device::Gpu,
        Device::Mixed => compute::Device::Mixed,
    }
}

impl Context {
    /// Build a host context. GPU preferences can fall back to host execution.
    pub fn new(ctx: &InitializationContext) -> UnitResult<Self> {
        Self::build(ctx, None)
    }

    /// Supply an initialized provider's actual device and cost projection.
    pub fn with_gpu(
        ctx: &InitializationContext,
        identity: &str,
        cost: Projection,
    ) -> UnitResult<Self> {
        Self::build(ctx, Some((identity, cost)))
    }

    fn build(ctx: &InitializationContext, gpu: Option<(&str, Projection)>) -> UnitResult<Self> {
        let key = gpu.map(|(id, c)| {
            (
                id.to_owned(),
                [c.cpu_ps, c.gpu_ps, c.cpu_fixed_ns, c.gpu_fixed_ns],
            )
        });
        let shared = ctx.shared_environment(|| {
            let cpu = ctx
                .cpu_allocation()
                .ok_or("staged execution requires backend-managed CPU admission")?;
            let grant = ctx.gpu_allocation();
            let mut context = ExecutionContext::declare()
                .with_resource_guard(Arc::new((cpu.clone(), grant.cloned())))
                .cpu_workers(cpu.capacity().try_into()?)?;
            let mut devices = vec!["cpu".to_owned()];
            match (grant.map(|g| g.options()), gpu) {
                (
                    Some(BackendOptions::Mixed {
                        gpu_device,
                        gpu_memory_limit_bytes,
                        ..
                    }),
                    Some((name, cost)),
                ) => {
                    if gpu_device
                        .as_deref()
                        .is_some_and(|required| required != name)
                    {
                        return Err("GPU identity differs from admission".into());
                    }
                    context = context.grant_gpu(cost);
                    if let Some(limit) = gpu_memory_limit_bytes {
                        context = context.memory_limit(limit.get())
                    }
                    devices.push(name.to_owned());
                }
                (_, Some(_)) => return Err("GPU provider supplied without GPU admission".into()),
                (
                    Some(BackendOptions::Mixed {
                        require_gpu: true, ..
                    }),
                    None,
                ) => return Err("runtime requires an initialized GPU".into()),
                (_, None) => {
                    ctx.placement().check(Device::Cpu)?;
                }
            }
            ctx.record_backend_environment(BackendEnvironment {
                implementation: "staged-compute 0.3.1".into(),
                devices,
                fallback: None,
            })?;
            let selection = match ctx.placement() {
                Placement::Auto => Selection::Automatic,
                Placement::Prefer(d) => Selection::Preferred(device(d)),
                Placement::Require(d) => Selection::Required(device(d)),
            };
            Ok(Self {
                gpu: key.clone(),
                context: context.select_device(selection),
                request: ctx.placement(),
                reports: ctx.evidence(),
            })
        })?;
        if shared.gpu != key {
            return Err(
                "workload already initialized a different staged provider or cost model".into(),
            );
        }
        Ok(shared)
    }

    /// Prepare and validate the complete recurring placement before execution.
    pub fn prepare(&self, program: &Program) -> UnitResult<Prepared> {
        let plan = program.prepare(&self.context)?;
        let mut cpu = false;
        let mut gpu = false;
        for instruction in plan.instructions() {
            cpu |= instruction.device() != compute::Device::Gpu;
            gpu |= instruction.device() != compute::Device::Cpu;
        }
        let actual = match (cpu, gpu) {
            (true, true) => Device::Mixed,
            (false, true) => Device::Gpu,
            (true, false) => Device::Cpu,
            _ => return Err("empty staged plan".into()),
        };
        let fallback = self.request.check(actual)?;
        let mut reports = self.reports.lock().unwrap_or_else(|e| e.into_inner());
        let index = reports.len();
        reports.push(json!({"plan":index,"placement":actual,"provider":plan.provider(),"workers":plan.cpu_workers(),
            "fallback":fallback,"reasons":plan.fallbacks().iter().map(|f|format!("{f:?}")).collect::<Vec<_>>(),
            "runs":[]}));
        Ok(Prepared {
            plan,
            index,
            reports: self.reports.clone(),
        })
    }

    /// Prepare and bind an ordinary managed model in one call.
    pub fn start<'a>(
        &self,
        program: &Program,
        inputs: impl Into<Bindings<'a>>,
    ) -> UnitResult<ManagedRun> {
        self.prepare(program)?.start(inputs)
    }
}

/// A checked plan shared by managed or custom runs.
pub struct Prepared {
    plan: Plan,
    index: usize,
    reports: Reports,
}
impl Prepared {
    /// Access the guarded plan for custom coordination and checkpoint schemas.
    pub fn plan(&self) -> &Plan {
        &self.plan
    }
    /// Instantiate a managed run and report confirmed work independently.
    pub fn start<'a>(&self, inputs: impl Into<Bindings<'a>>) -> UnitResult<ManagedRun> {
        let run = self.plan.instantiate(inputs)?;
        Ok(ManagedRun::new(run, self.reports.clone(), self.index))
    }
}
