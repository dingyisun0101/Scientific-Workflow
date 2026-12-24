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

fn step([x, v]: [f64; 2], dt: f64) -> [f64; 2] {
    let v = v - dt * x;
    [x + dt * v, v]
}

fn energy(state: &[f64]) -> f64 {
    0.5 * (state[0] * state[0] + state[1] * state[1])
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
            Ok(Native {
                state,
                dt: self.dt,
                iteration: 0,
            })
        }
        #[cfg(feature = "staged-suite")]
        {
            use scientific_workflow::staged::{
                Context,
                compute::{Field, Inputs, Measurement, Program, Transition},
            };
            let mut field = Field::<f64>::new([2])?;
            let update = Transition::ordered(&mut field, |mut target| {
                target.update("oscillator", move |old, next| {
                    next.copy_from_slice(&step([old[0], old[1]], self.dt));
                    Ok(())
                })
            })?;
            let position = Measurement::new("position", &field, |x| Ok(x[0]));
            let energy = Measurement::new("energy", &field, |x| Ok(energy(x)));
            let mut inputs = Inputs::new();
            inputs.bind(&field, state)?;
            Context::new(ctx)?
                .start(&Program::declare().transition(update), inputs)?
                .batch(64.try_into()?)
                .bind("position", position)?
                .bind("energy", energy)
        }
    }
}

#[cfg(not(feature = "staged-suite"))]
struct Native {
    state: [f64; 2],
    dt: f64,
    iteration: u64,
}

#[cfg(not(feature = "staged-suite"))]
impl RunningSimulation for Native {
    fn time(&self) -> StateTime {
        StateTime::from_iteration(self.iteration)
    }
    fn advance(&mut self) -> UnitResult {
        self.state = step(self.state, self.dt);
        self.iteration += 1;
        Ok(())
    }
    fn observe(&self, name: &str) -> UnitResult<simulation::Measurement> {
        Ok(simulation::Measurement::new(match name {
            "position" => self.state[0],
            "energy" => energy(&self.state),
            _ => return Err("unknown measurement".into()),
        }))
    }
}

fn main() -> Result<(), WorkflowError> {
    run(std::path::Path::new(env!("CARGO_MANIFEST_DIR")))
}
