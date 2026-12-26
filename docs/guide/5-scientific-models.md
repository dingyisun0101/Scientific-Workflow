# 5. Scientific models

## Select real precision for a study

Put `"precision": "f32"` or `"precision": "f64"` beside `workflow_schema`
in `wf_configs/study.json`. The default is binary64. All staged workloads
share the choice for a study. Keep integer counters and random event indices exact.
The staged executor supplies the resolved manifest at simulation preparation.
Changing precision requires new results, even when task parameters and seeds
are unchanged. See the [migration guide](../migration.md) for the model interface.

For the schema 3 upgrade, follow the [workload architecture and migration contract](../workload-architecture.md).

Choose a calculation for a value or a simulation for a trajectory. Either
contract can coordinate multiple members. Study keys stay the same when
switching numerical adapters. The [oscillator](../../examples/oscillator/src/main.rs)
shows both forms and adapters in one project.

## Calculations

Implement `Calculation` with a decoded `Parameters` type and a serializable
`Output`. Keep `define` free of numerical work. Implement `calculate` for a
single solve. For an iterative solve, implement `poll` to return increasing
`CalculationStep::Progress` counts or `CalculationStep::Complete(value)`.
An ensemble declares stable identities through `members`. Workflow polls
active members in order and retires each completed member exactly once.

## Deferred simulation

`Simulation::define` validates parameters and retains recipes without filling
numerical storage, reading files, or launching workers. `start` receives captured
inputs, named seeds, and admitted resources. The live model supplies time, one
complete scientific iteration, and independent named observations. It owns no
`SystemState` mirror, recording writer, or scheduler.

For a minimal scalar example:

```rust,no_run
use serde::Deserialize;
use scientific_workflow::{ComputeRequirement, InitializationContext, UnitResult};
use scientific_workflow::simulation::{Measurement, RunningSimulation, Simulation};
use scientific_workflow::state::{StateSchemaProvider, StateTime};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Parameters { initial_population: u64 }
struct Population(Parameters);
struct RunningPopulation { population: u64, iteration: u64 }

#[scientific_workflow::simulation("population")]
impl Simulation for Population {
    type Parameters = Parameters;
    type Running = RunningPopulation;
    const COMPUTE: ComputeRequirement = ComputeRequirement::WorkflowPool;
    const THREAD_COUNT_INVARIANT: bool = true;

    fn observation_schema() -> StateSchemaProvider {
        StateSchemaProvider::new("population.v1", br#"{"fields":[{"name":"population"}]}"#)
    }
    fn define(parameters: Parameters) -> UnitResult<Self> { Ok(Self(parameters)) }
    fn start(self, _: &InitializationContext) -> UnitResult<RunningPopulation> {
        Ok(RunningPopulation { population: self.0.initial_population, iteration: 0 })
    }
}
impl RunningSimulation for RunningPopulation {
    fn time(&self) -> StateTime { StateTime::from_iteration(self.iteration) }
    fn advance(&mut self) -> UnitResult {
        let population = self.population.checked_add(1).ok_or("population exceeds u64")?;
        let iteration = self.iteration.checked_add(1).ok_or("iteration exceeds u64")?;
        self.population = population;
        self.iteration = iteration;
        Ok(())
    }
    fn observe(&self, name: &str) -> UnitResult<Measurement> {
        match name {
            "population" => Ok(Measurement::new(self.population)),
            _ => Err(format!("unknown observable `{name}`").into()),
        }
    }
}
```

The study task supplies run and recording intent:

```json
{"simulation":"population","run_until":{"iteration":10000},
 "record":{"population":{"every_iterations":100}}}
```

Its `parameters.json` section is `{"population":{"initial_population":10}}`.
Global compute and storage policy stays in `runtime.json`. Workflow requests
only due observations, including the final boundary, and moves each `Measurement`
without cloning its numerical data. A real numerical application puts this
integration implementation beside its independently usable library, forwarding
`advance` and `observe` to that library's live run. Mathematical snapshot wrappers
must satisfy `Measurement`'s serialization/ownership contract; do not assume every
third-party observation type implements it.

Use `BackendManagedNativeCpu` when a CPU-only native backend enforces a fixed
task-local capacity and retains `InitializationContext::cpu_allocation()`. It
receives no Workflow Rayon pool or GPU token. Auto policy accepts an explicit
task thread request or fixes capacity at one; this grant never resizes. Use
`BackendManaged` for the existing whole-visible-set JIT/mixed-device envelope.
The [backend contract](../backend-execution.md) explains admission and lifetime.

## Advanced StateSimulation authoring

## Why Serde and `Deserialize` appear

[Serde](https://serde.rs/) is Rust's standard framework for converting data
between Rust values and formats such as JSON. The two directions are:

- **serialization**: a Rust value becomes JSON or another stored format; and
- **deserialization**: JSON or another input format becomes a Rust value.

There is no separate "deserde" operation. In an ordinary Workflow execution
unit, the part application code needs is deserialization: Workflow converts one
expanded object from `wf_configs/parameters.json` into the unit's Rust
`Constants` type.

```text
parameters.json                         Rust value

{                                       Constants {
  "initial_population": 10,      ->      initial_population: 10,
  "steps": 100                          steps: 100,
}                                       }
```

The derive attribute generates that conversion implementation:

```rust,ignore
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Constants {
    initial_population: u64,
    steps: u64,
}
```

`deny_unknown_fields` is strongly recommended. It turns a misspelled, obsolete,
or unused JSON property into a preflight error instead of silently ignoring it.
Serde is therefore a direct application dependency even though Workflow is the
code that initiates the conversion.

## What a Rust trait is

A Rust **trait** is a behavioral contract, similar to an interface in other
languages. It names associated types and methods that another type promises to
provide. Workflow defines the `StateSimulation` trait; an application implements
that trait for its scientific model so Workflow knows how to initialize,
inspect, and advance it.

```rust,ignore
impl StateSimulation for PopulationUnit {
    const THREAD_COUNT_INVARIANT: bool = true;

    type Constants = Constants;

    fn preflight(constants: &Constants, _schema: &SystemStateSchema) -> UnitResult<ObservationPlan> {
        constants.initial_population.checked_add(constants.steps)
            .ok_or("initial population plus steps exceeds u64")?;
        Ok(ObservationPlan::all_fields())
    }

    // initialize, member_count, member, and step fulfill the contract.
}
```

Two nearby pieces have different jobs:

- `impl StateSimulation for PopulationUnit` defines the behavior Workflow can
  call; and
- `#[scientific_workflow::simulation("population")]` registers that
  implementation under the stable `population` key used by JSON.

The matching path is:

```text
#[simulation("population")]
          |
          +-- study.json task: {"simulation":"population", ...}
          `-- parameters.json["population"] -> Constants through Serde
```

## Implement the lifecycle

| Method | What your model supplies | Practical check |
| --- | --- | --- |
| `preflight` | Optional validation and observation plan; defaults record all fields. | Reject invalid scientific constants before work starts. |
| `initialize` | Owned member state initialized from constants and the supplied schema. | Initialize each required payload with its intended Rust type. |
| `member_count` | Number of exposed members. | Keep member indexing and identities consistent. |
| `member` | Borrowed state, completion status, identity, and optional target. | Return `None` for invalid indices; do not clone state for display. |
| `step` | One scientific advance, including updating state time. | Return regularly so cooperative pause/cancellation can take effect. |

The chapter 3 model owns one `SystemState`. An ensemble owns several member
states and returns a separate `MemberView` for each. Workflow records and tracks
members independently while calling the unit's shared `step` method.

`THREAD_COUNT_INVARIANT = true` is a scientific promise that automatic changes
to a unit's compute allocation do not change its result. Declare it only if that
is true. Otherwise use isolated mode and fixed task resources. Workflow's private
Rayon pool supplies execution context; a sequential model remains sequential
unless its implementation performs parallel scientific work.

## Extend the population model

To add a growth parameter, change its Rust `Constants`, the matching
`parameters.json` section, and `step` together. Preserve `deny_unknown_fields`
so obsolete settings fail clearly. Do not add scheduling loops, output filenames,
or JSON parsing inside the model: those remain Workflow responsibilities.

For this advanced `StateSimulation` path, expose sampling cadence through JSON by adding a cadence field to `Constants`
and use it in `preflight` to construct an observation plan. Observation policy
is scientific model behavior. On the deferred Simulation path above, the strict
study-owned `record` declaration supplies that intent instead.

## Complete implementation and advanced APIs

### Define an execution unit

The execution unit directly owns its canonical `SystemState`. Its associated constants
type is the complete typed form of one expanded section selected from
`wf_configs/parameters.json` by the execution unit's registration key.
In the fixed-duration example below, `StateTime::iteration()` is the current
completed iteration, while `target_iteration` retains the configured stopping
target; it is not a second progress counter.

`StateSimulation` is a Rust trait: a behavioral contract that lists what Workflow
must be able to ask a scientific model to do. Writing
`impl StateSimulation for PopulationUnit` promises that `PopulationUnit` supplies
that lifecycle. The separate `#[simulation("population")]` attribute only
registers the implementation under the JSON key `population`; it does not
generate the model, state fields, or method bodies.

```rust,no_run
use serde::Deserialize;
use scientific_workflow::prelude::*;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Constants {
    initial_population: u64,
    steps: u64,
}

struct PopulationUnit {
    state: SystemState,
    target_iteration: u64,
}

#[scientific_workflow::simulation("population")]
impl StateSimulation for PopulationUnit {
    const THREAD_COUNT_INVARIANT: bool = true;

    type Constants = Constants;

    fn initialize(
        constants: Constants,
        schema: &SystemStateSchema,
        _context: &InitializationContext,
    ) -> UnitResult<Self> {
        let mut state = schema.create_empty_state(StateTime::from_iteration(0));
        state.initialize_payload("population", constants.initial_population)?;
        state.initialize_payload("cumulative_births", 0_u64)?;
        Ok(Self {
            state,
            target_iteration: constants.steps,
        })
    }

    fn member_count(&self) -> usize { 1 }

    fn member(&self, index: usize) -> Option<MemberView<'_>> {
        (index == 0).then(|| MemberView::new(
            "population",
            &self.state,
            (self.state.time().iteration() >= self.target_iteration)
                .then_some(MemberCompletion::without_reason()),
            Some(self.target_iteration),
        ))
    }

    fn step(&mut self) -> UnitResult {
        let next_time = self.state.time().checked_advance(None)?;
        let (population, births) = self.state
            .borrow_payloads::<(u64, u64)>(("population", "cumulative_births"))?;
        let next_population = population.checked_add(1).ok_or("population exceeds u64")?;
        let next_births = births.checked_add(1).ok_or("birth count exceeds u64")?;
        let (population, births) = self.state
            .borrow_payloads_mut::<(u64, u64)>(("population", "cumulative_births"))?;
        *population = next_population;
        *births = next_births;
        self.state.replace_time(next_time);
        Ok(())
    }
}
```

`StateSimulation::preflight` defaults to
`ObservationPlan::all_fields()`. Override it only
when domain validation or selected fields, named streams, cadence, or units
carry scientific meaning. The preflight function may inspect constants and
the selected schema but must be deterministic and side-effect-free.

The execution unit is an ordinary Rust owner: its single `MemberView` returns a direct
borrow of its `SystemState`, and coupled field access uses a typed tuple expansion. The
attribute does not define the execution unit or generate field access. Its stable key is
only the automatic bridge from `wf_configs/study.json` to compiled Rust behavior, so there
is no separate registry list in `main`.

For an ensemble, the registered implementor owns a stable collection of members:

```text
Task -> StateSimulation (ensemble; one coordinated lifecycle)
          +-- MemberView[0] -> SystemState A -> recording A
          `-- MemberView[1] -> SystemState B -> recording B
```

Its `member_count()` returns the collection length, `member(index)` reports each
member's independent completion and target, and `step()` owns all shared inputs,
synchronization, and internal parallelism. Workflow does not inspect or control
that parallelism. Member count/order/identity and state addresses remain stable;
completed members stay in the collection and are skipped internally rather than
removed or reordered.

Standalone executable and Python tasks require no Rust trait or wrapper.
Declare them in `wf_configs/study.json`; they receive the same captured central project
configuration and dependency results at runtime. A Python task declares its
environment locally inside its nested `python` object—there is no global
environment registry. Either external-task form may declare one optional
`seed: {"purpose":"..."}` request. Workflow derives a task-scoped value from
the study master seed, passes only that value as `WORKFLOW_TASK_SEED`, and
records the request in `program.json`.

### Standard state providers

Use a provider when one upstream crate—not each application project—owns the
canonical state layout. The upstream embeds its JSON and exports a typed
descriptor; it does not know the receiver, dispatcher, or project root:

```rust,ignore
use scientific_workflow::state::StateSchemaProvider;

pub const fn ecological_state_schema() -> StateSchemaProvider {
    StateSchemaProvider::new(
        "ecological-state-toolkit.ecological-state.v1",
        include_bytes!("../schemas/ecological_state.json"),
    )
}
```

The downstream execution unit is the receiver and delegates its optional trait
hook to that upstream API:

```rust,ignore
impl StateSimulation for GlvUnit {
    const THREAD_COUNT_INVARIANT: bool = true;

    type Constants = GlvConstants;

    fn standard_state_schema() -> Option<StateSchemaProvider> {
        Some(ecological_state_toolkit::state_schema::ecological_state_schema())
    }

    // preflight, initialize, member_count, member, and step follow.
}
```

Its project task can then be `{"simulation":"glv"}` with no `state` and no
`paths.states`. Study validates and caches the embedded document, passes the
resulting `SystemStateSchema` to `preflight` and `initialize`, and records
`ecological-state-toolkit.ecological-state.v1` as state provenance. If a
project does declare `{"simulation":"glv","state":"experiment"}`, that
explicit schema wins. Omission without either an explicit selection or a
provider fails before output.

For contracts covering lifetimes, failure behavior, and every supported method,
see [Task API](../../rust/src/task/api.md) and [Rust API overview](../reference/rust-api.md).

---

**Previous:** [4. Project configuration](4-project-configuration.md) · **Guide index:** [Documentation](../README.md)

**Next:** [6. State and recording](6-state-and-recording.md)
