//! Small staged contracts using real CPU runs and a deliberately failing provider.
use super::{Context, RunningSimulation, compute::*};
use crate::{CpuAllocation, InitializationContext, Placement, UnitResult};
use std::sync::Arc;

fn host(request: Placement) -> InitializationContext {
    InitializationContext::new(None, 0, "test", "counter")
        .with_cpu_allocation(Some(CpuAllocation::new(1, Arc::new(()))))
        .with_placement(request)
}

fn counter() -> Result<(Program, Field<u64>)> {
    let manifest = ExecutionContext::declare().manifest();
    let mut x = manifest.field(Counter, [1])?;
    let step = manifest.ordered(&mut x, |mut state| {
        state.update("increment", |old, next| {
            if old[0] == 11 {
                return Err(Error::Kernel("scientific stop"));
            }
            next[0] = old[0] + 1;
            Ok(())
        })
    })?;
    Ok((manifest.program().transition(step), x))
}
fn inputs(x: &Field<u64>) -> Result<Inputs> {
    let mut inputs = Inputs::new();
    inputs.bind(x, [0])?;
    Ok(inputs)
}

#[test]
fn failed_host_batch_has_eleven_confirmed_steps() -> UnitResult {
    let init = host(Placement::Prefer(crate::Device::Gpu));
    let context = Context::new(&init)?;
    let (program, x) = counter()?;
    let mut run = context.start(&program, inputs(&x)?)?;
    assert!(run.execute_steps(16).is_err());
    assert_eq!(run.time().iteration(), 11);
    assert!(run.run().is_valid());
    let stats = context.report()?;
    assert_eq!((stats.confirmed_steps, stats.gpu_steps), (11, 0));
    assert!(stats.fallback.is_some());
    let reports = init.evidence();
    let report = reports.lock().unwrap();
    assert_eq!(report[0]["runs"][0]["confirmed_steps"], 11);
    assert!(report[0]["fallback"].is_string());
    assert!(Context::new(&host(Placement::Require(crate::Device::Gpu))).is_err());
    Ok(())
}

#[test]
fn detached_resume_needs_compatible_schema_and_fresh_admission() -> UnitResult {
    let (program, x) = counter()?;
    let bytes = {
        let init = host(Placement::Auto);
        let plan = Context::new(&init)?.prepare(&program)?;
        let mut run = plan.start(inputs(&x)?)?;
        run.execute_steps(4)?;
        let mut schema = plan.plan().checkpoint_schema("counter", 1)?;
        schema.field("x", &x)?;
        schema.export(&run.run().checkpoint()?)?
    };
    let init = host(Placement::Auto);
    let fresh = Context::new(&init)?.prepare(&program)?;
    let mut wrong = fresh.plan().checkpoint_schema("other", 1)?;
    wrong.field("x", &x)?;
    assert!(wrong.import(&bytes).is_err());
    let mut schema = fresh.plan().checkpoint_schema("counter", 1)?;
    schema.field("x", &x)?;
    let mut run = fresh.start(inputs(&x)?)?.resume(&schema.import(&bytes)?)?;
    RunningSimulation::advance(&mut run)?;
    assert_eq!(run.time().iteration(), 5);
    assert_eq!(
        init.evidence().lock().unwrap()[0]["runs"][0]["confirmed_steps"],
        1
    );
    Ok(())
}

struct FailingDevice(Vec<u64>);
impl DeviceBlock for FailingDevice {
    fn advance(&mut self, _: u64) -> Result<()> {
        self.0.fill(99);
        Err(Error::Kernel("partial device write"))
    }
}
#[test]
fn invalid_resident_failure_cannot_be_observed_or_saved() -> UnitResult {
    let init = host(Placement::Require(crate::Device::Gpu)).with_gpu_allocation(Some(
        crate::GpuAllocation::new(
            crate::BackendOptions::Mixed {
                gpu_device: Some("test".into()),
                gpu_memory_limit_bytes: None,
                require_gpu: true,
            },
            Arc::new(()),
        ),
    ));
    let ctx = Context::with_gpu(
        &init,
        "test",
        Projection {
            cpu_ps: 100,
            gpu_ps: 1,
            cpu_fixed_ns: 0,
            gpu_fixed_ns: 0,
        },
    )?;
    let (program, x) = counter()?;
    let mut fields = program.manifest().device::<FailingDevice>("mock", 1, 8);
    let input = fields.state(&x, [1], |d| Ok(d.0.clone()))?;
    let program = program.with_device_block(
        fields,
        || Ok(()),
        move |_, data| Ok(FailingDevice(data.get(&input)?.to_vec())),
    )?;
    let mut run = ctx.start(&program, inputs(&x)?)?;
    assert!(run.execute_steps(10).is_err());
    assert!(!run.run().is_valid());
    assert!(run.run().checkpoint().is_err());
    assert!(run.run().observe(&x).is_err());
    assert!(RunningSimulation::advance(&mut run).is_err());
    let stats = ctx.report()?;
    assert!(!stats.plans[0].runs[0].valid);
    assert_eq!(stats.gpu_steps, 0);
    let reports = init.evidence();
    let report = reports.lock().unwrap();
    assert_eq!(report[0]["runs"][0]["confirmed_steps"], 0);
    assert_eq!(report[0]["runs"][0]["valid"], false);
    Ok(())
}

#[test]
fn custom_runs_share_environment_and_account_independently() -> UnitResult {
    let init = host(Placement::Auto);
    let (program, x) = counter()?;
    let ctx = Context::new(&init)?;
    let prepared = ctx.prepare(&program)?;
    let mut a = prepared.start(inputs(&x)?)?;
    let mut b = prepared.start(inputs(&x)?)?;
    a.execute_steps(1)?;
    b.execute_steps(2)?;
    let _unused = Context::new(&init)?.prepare(&program)?;
    assert_eq!(ctx.report()?.confirmed_steps, 3);
    let reports = init.evidence();
    let ledger = reports.lock().unwrap();
    assert_eq!(ledger[0]["runs"][0]["confirmed_steps"], 1);
    assert_eq!(ledger[0]["runs"][1]["confirmed_steps"], 2);
    assert!(ledger[1]["runs"].as_array().unwrap().is_empty());
    Ok(())
}

#[test]
fn discover_honors_admission_and_reports_failed_probes() -> UnitResult {
    let cpu = host(Placement::Auto);
    let ctx = Context::discover(&cpu, || -> Result<String> {
        panic!("CPU-only grant probed the GPU")
    })?;
    let (program, x) = counter()?;
    let mut run = super::compute::Executor::start(&ctx, &program, &inputs(&x)?)?;
    run.advance(2)?;
    assert_eq!(ctx.report()?.confirmed_steps, 2);
    for require_gpu in [false, true] {
        let init = host(Placement::Prefer(crate::Device::Gpu)).with_gpu_allocation(Some(
            crate::GpuAllocation::new(
                crate::BackendOptions::Mixed {
                    gpu_device: None,
                    gpu_memory_limit_bytes: None,
                    require_gpu,
                },
                Arc::new(()),
            ),
        ));
        let result = Context::discover(&init, || Err("missing driver"));
        if require_gpu {
            assert!(result.is_err())
        } else {
            assert_eq!(
                result?.report()?.fallback.as_deref(),
                Some("missing driver")
            );
        }
    }
    Ok(())
}

#[test]
fn precision_is_applied_to_the_whole_program() -> UnitResult {
    let init = host(Placement::Auto).with_precision(crate::Precision::Single);
    let ctx = Context::new(&init)?;
    assert_eq!(ctx.manifest().precision(), Precision::Single);
    assert_eq!(ctx.report()?.precision, crate::Precision::Single);
    let (incompatible, _) = counter()?;
    assert!(ctx.prepare(&incompatible).is_err());
    specialize!(ctx.manifest(), |fields, Real| {
        let mut x = fields.real([1])?;
        let mut data = Inputs::new();
        data.bind(&x, [16_777_216. as Real])?;
        let step = fields.ordered(&mut x, |mut w| {
            w.update("increment", |a, b| {
                b[0] = a[0] + 1.;
                Ok(())
            })
        })?;
        let mut run = ctx.start(&fields.program().transition(step), data)?;
        run.execute_steps(1)?;
        assert_eq!(run.run().observe(&x)?, [16_777_216.]);
        Ok(())
    })
}

#[test]
fn named_projection_uses_current_state_and_managed_progress() -> UnitResult {
    let init = host(Placement::Auto);
    let context = Context::new(&init)?;
    let model = specialize!(context.manifest(), |fields, Real| {
        state! { struct Position { x: Real } }
        Initial::new((), Position { x: 1. })
            .evolve("drift", |s, _| Position { x: s.x + 1. })
            .manifest(fields, |s, t| (s.x as u64, t))?
    });
    let mut run = context
        .start_named(model)?
        .bind("x", |(x, t)| {
            assert_eq!(x, t + 1);
            x
        })?
        .into_run();
    run.observe("x")?;
    run.execute_steps(3)?;
    run.observe("x")?;
    assert!(run.observe("missing").is_err());
    assert_eq!(context.report()?.confirmed_steps, 3);
    Ok(())
}
