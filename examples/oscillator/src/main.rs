//! One study for native, staged, and mixed builds.
use scientific_workflow::{prelude::*, state::StateSchemaProvider};
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Initial {
    position: f64,
}

#[cfg_attr(feature = "native", calculation("initial"))]
#[cfg_attr(not(feature = "native"), calculation("initial", staged))]
impl Calculation for Initial {
    type Parameters = Self;
    type Output = [f64; 2];
    fn define(parameters: Self) -> UnitResult<Self> {
        Ok(parameters)
    }
    fn calculate(&mut self, ctx: &InitializationContext) -> UnitResult<Self::Output> {
        let sign = if ctx.shared_seed("direction")? % 2 == 0 {
            1.0
        } else {
            -1.0
        };
        Ok([sign * self.position, 0.0])
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Oscillator {
    dt: f64,
}

struct Sample {
    position: f64,
    energy: f64,
}

#[cfg(feature = "staged-suite")]
scientific_workflow::staged::compute::real_module! {
    mod motion {
        use super::super::Sample;
        use scientific_workflow::{UnitResult, staged::compute};
        compute::model! {
            parameters Dynamics { dt: Real }
            state Phase { position: Real, velocity: Real }
        }
        include!("algorithm.rs");

        pub(crate) fn prepare(fields: Fields, [x, v]: [f64; 2], dt: f64)
            -> UnitResult<compute::Simulation<Sample>>
        {
            let dt = dt as Real;
            if !(0.0 < dt && dt < 2.0) {
                return Err("dt outside resolved range".into());
            }
            let initial = Phase { position: x as Real, velocity: v as Real };
            if !initial.position.is_finite() || !initial.velocity.is_finite() {
                return Err("initial state outside resolved range".into());
            }
            Ok(Dynamics { dt }.initialize(initial).evolve("oscillator", step)
                .manifest(fields, |s, _| sample(s))?)
        }
    }
}

#[cfg_attr(feature = "staged-suite", simulation("oscillator", staged))]
#[cfg_attr(not(feature = "staged-suite"), simulation("oscillator"))]
impl Simulation for Oscillator {
    type Parameters = Self;
    #[cfg(feature = "staged-suite")]
    type Running = scientific_workflow::staged::ManagedRun;
    #[cfg(not(feature = "staged-suite"))]
    type Running = Native;
    fn define(parameters: Self) -> UnitResult<Self> {
        if !(0.0 < parameters.dt && parameters.dt < 2.0) {
            return Err("expected 0 < dt < 2".into());
        }
        Ok(parameters)
    }
    fn observation_schema() -> StateSchemaProvider {
        StateSchemaProvider::new(
            "oscillator.v1",
            br#"{"fields":[{"name":"position"},{"name":"energy"}]}"#,
        )
    }
    fn start(self, ctx: &InitializationContext) -> UnitResult<Self::Running> {
        let state = ctx
            .dependencies()
            .calculations()
            .one()?
            .result::<[f64; 2]>()?;
        #[cfg(not(feature = "staged-suite"))]
        {
            if ctx.precision() != scientific_workflow::Precision::Double {
                return Err("build with staged-suite for f32".into());
            }
            let [position, velocity] = state;
            Ok(Native {
                state: Phase { position, velocity },
                dynamics: Dynamics { dt: self.dt },
                iteration: 0,
            })
        }
        #[cfg(feature = "staged-suite")]
        {
            use scientific_workflow::staged::{
                Context,
                compute::{Executor, specialize},
            };
            let context = Context::new(ctx)?;
            let simulation = specialize!(context.manifest(), motion, |fields, model| {
                model::prepare(fields, state, self.dt)?
            });
            Ok(context
                .start_named(simulation)?
                .bind("position", |s| s.position)?
                .bind("energy", |s| s.energy)?
                .into_run()
                .batch(64.try_into()?))
        }
    }
}

#[cfg(not(feature = "staged-suite"))]
#[derive(Clone, Copy)]
struct Phase {
    position: f64,
    velocity: f64,
}
#[cfg(not(feature = "staged-suite"))]
struct Dynamics {
    dt: f64,
}
#[cfg(not(feature = "staged-suite"))]
include!("algorithm.rs");

#[cfg(not(feature = "staged-suite"))]
struct Native {
    state: Phase,
    dynamics: Dynamics,
    iteration: u64,
}

#[cfg(not(feature = "staged-suite"))]
impl RunningSimulation for Native {
    fn time(&self) -> StateTime {
        StateTime::from_iteration(self.iteration)
    }
    fn advance(&mut self) -> UnitResult {
        self.state = step(self.state, &self.dynamics);
        self.iteration += 1;
        Ok(())
    }
    fn observe(&self, name: &str) -> UnitResult<simulation::Measurement> {
        let value = sample(self.state);
        Ok(simulation::Measurement::new(match name {
            "position" => value.position,
            "energy" => value.energy,
            _ => return Err("unknown measurement".into()),
        }))
    }
}

fn main() -> Result<(), WorkflowError> {
    run(std::path::Path::new(env!("CARGO_MANIFEST_DIR")))
}
