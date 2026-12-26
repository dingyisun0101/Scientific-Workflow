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
    gpu: Option<(String, Option<[u64; 4]>)>,
    threads: usize,
    mixed: bool,
    fallback: Option<String>,
    context: ExecutionContext,
    precision: crate::Precision,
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
        Self::build(ctx, None, None)
    }

    /// Supply an initialized provider's actual device and cost projection.
    pub fn with_gpu(
        ctx: &InitializationContext,
        identity: &str,
        cost: Projection,
    ) -> UnitResult<Self> {
        Self::build(ctx, Some((identity, Some(cost))), None)
    }

    /// Probe a device only after Workflow grants GPU eligibility. Use this
    /// with explicit placement when there is no measured cost profile.
    /// Initialization errors are recorded for preferred placement and fatal
    /// when initialization or numerical placement is required.
    pub fn discover<E: std::fmt::Display>(
        ctx: &InitializationContext,
        probe: impl FnOnce() -> Result<String, E>,
    ) -> UnitResult<Self> {
        let Some(grant) = ctx.gpu_allocation() else {
            return Self::new(ctx);
        };
        match probe() {
            Ok(id) if !id.trim().is_empty() => Self::build(ctx, Some((&id, None)), None),
            Ok(_) => Err("empty device identity".into()),
            Err(e)
                if matches!(
                    grant.options(),
                    BackendOptions::Mixed {
                        require_gpu: true,
                        ..
                    }
                ) =>
            {
                Err(e.to_string().into())
            }
            Err(e) => Self::build(ctx, None, Some(e.to_string())),
        }
    }

    fn build(
        ctx: &InitializationContext,
        gpu: Option<(&str, Option<Projection>)>,
        fallback: Option<String>,
    ) -> UnitResult<Self> {
        let key = gpu.map(|(id, c)| {
            (
                id.to_owned(),
                c.map(|v| [v.cpu_ps, v.gpu_ps, v.cpu_fixed_ns, v.gpu_fixed_ns]),
            )
        });
        let shared = ctx.shared_environment(|| {
            let cpu = ctx
                .cpu_allocation()
                .ok_or("staged execution requires backend-managed CPU admission")?;
            let grant = ctx.gpu_allocation();
            let mut context = ExecutionContext::declare()
                .with_precision(match ctx.precision() {
                    crate::Precision::Single => compute::Precision::Single,
                    crate::Precision::Double => compute::Precision::Double,
                })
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
                    context = match cost {
                        Some(c) => context.grant_gpu(c),
                        None => context.grant_unpriced_gpu(),
                    };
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
                implementation: "staged-compute 0.5.0".into(),
                devices,
                fallback: fallback.clone(),
            })?;
            let selection = match ctx.placement() {
                Placement::Auto => Selection::Automatic,
                Placement::Prefer(d) => Selection::Preferred(device(d)),
                Placement::Require(d) => Selection::Required(device(d)),
            };
            Ok(Self {
                gpu: key.clone(),
                threads: cpu.capacity(),
                mixed: grant.is_some(),
                fallback,
                context: context.select_device(selection),
                precision: ctx.precision(),
                request: ctx.placement(),
                reports: ctx.evidence(),
            })
        })?;
        if shared.precision != ctx.precision() {
            return Err("incompatible precision in shared staged environment".into());
        }
        if shared.gpu != key {
            return Err(
                "workload already initialized a different staged provider or cost model".into(),
            );
        }
        Ok(shared)
    }

    /// Snapshot the same per-plan and per-run evidence recorded by Workflow.
    /// Restored prefixes are excluded and independent runs are counted separately.
    pub fn report(&self) -> UnitResult<super::ExecutionReport> {
        let facts = self
            .reports
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        let plans = facts
            .into_iter()
            .map(serde_json::from_value)
            .collect::<Result<Vec<_>, _>>()?;
        super::ExecutionReport::summarize(
            self.precision,
            self.threads,
            self.mixed,
            self.request,
            self.gpu.as_ref().map(|g| g.0.clone()),
            self.fallback.clone(),
            plans,
        )
    }

    /// Prepare and validate the complete recurring placement before execution.
    pub fn prepare(&self, program: &Program) -> UnitResult<Prepared> {
        let plan = program.prepare(&self.context)?;
        let actual = match plan.placement().ok_or("empty staged plan")? {
            compute::Device::Cpu => Device::Cpu,
            compute::Device::Gpu => Device::Gpu,
            compute::Device::Mixed => Device::Mixed,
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

    /// Admit a named model and bind study measurements from its sample.
    /// The returned builder uses this context's grant and progress ledger.
    pub fn start_named<O: 'static>(
        &self,
        simulation: compute::Simulation<O>,
    ) -> UnitResult<super::NamedBindings<O>> {
        let run = self.start(&simulation.program, &simulation.inputs)?;
        Ok(super::NamedBindings::new(run, simulation))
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

impl compute::Executor for Context {
    fn manifest(&self) -> compute::Manifest {
        self.context.manifest()
    }
    fn start(
        &self,
        program: &Program,
        inputs: &compute::Inputs,
    ) -> UnitResult<Box<dyn compute::Evolution>> {
        Ok(Box::new(self.start(program, inputs)?))
    }
}
