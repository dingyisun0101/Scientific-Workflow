# Workload refactor decisions

**12 of 12 decisions settled.** Rust 0.20 and Python 0.8 implement these decisions.

The upgrade gives native and staged workloads a common authoring and operating
experience. Both adapters use shared Workflow infrastructure. Applications opt
into staged support through Cargo.

**Decision priorities.** Preserve scientific correctness, reproducibility and
resource limits. Among valid designs, prioritize author and operator ergonomics,
then performance. Resolve routine choices directly. Surface a tradeoff when the
alternatives have meaningful consequences for callers, execution or project scope.

This record tracks design decisions. The [current architecture](target-architecture.md)
and [Task contract](../rust/src/task/api.md) describe the running implementation.
The review baseline is Workflow `d2a09d4`. Descriptions of existing behavior
in the alternatives refer to that baseline. See [focused results](tests.md#workload-upgrade)
for the local implementation and remaining qualification limits.

## Release versions

Workflow 0.20.1 uses macros 0.3.0 and optional staged-compute 0.3.1.
The coordinated staged-math 0.4.1 and staged-physics 0.2.1 patches update
the exact dependency pins discussed in decision 11. The
[verified migration set](downstream-readiness.md) adds numerical operations
in staged-math 0.4.2 and staged-physics 0.2.2. The versions below
identify the original review baseline.

## Staged suite reference versions

The following release tags match the reviewed upstream `main` commits. Each
release preserves the Rust source of the preceding refactor revision. The
manifests now describe coordinated registry dependencies. Older downstream
adapters illustrate requirements and use earlier APIs.

| Release | Commit | Implication for Workflow |
| --- | --- | --- |
| [staged-compute 0.3.0](https://github.com/dingyisun0101/staged-compute/blob/v0.3.0/CHANGELOG.md) | `57f0dda` | The host executor is available by default. `parallel` adds worker support. Operation owners register resident implementations. The old compute features `cpu` and `cuda` are gone. |
| [staged-math 0.4.0](https://github.com/dingyisun0101/staged-math/blob/v0.4.0/Cargo.toml) | `38f34e8` | Native math works independently. Deferred execution selects compute 0.3.0. |
| [staged-physics 0.2.0](https://github.com/dingyisun0101/staged-physics/blob/v0.2.0/Cargo.toml) | `db5f509` | Physics selects math 0.4.0. State, chains, particles, parallel execution and CUDA have their own feature selections. |

**Thread ownership constraint for decision 6.** The review baseline required
[`RunningSimulation`](../rust/src/task/simulation/contract.rs) and
[`ExecutionUnit`](../rust/src/task/unit.rs) to implement `Send`. The
[task host](../rust/src/task/execution.rs) also accepts `Send` compute callbacks.
The released [`Run`](https://github.com/dingyisun0101/staged-compute/blob/v0.3.0/src/run.rs#L128-L139)
contains an optional boxed [`dyn Resident`](https://github.com/dingyisun0101/staged-compute/blob/v0.3.0/src/provider.rs#L272-L276)
without a `Send` bound. Under Rust's [trait object rules](https://doc.rust-lang.org/reference/types/trait-object.html#trait-objects),
even a host-only instance has this type constraint. A direct wrapper cannot
satisfy the original Workflow bounds. Decision 6 keeps the live run on its
owning thread. Decision 7 addresses resource lifetime through all remaining
plan and run owners. The [focused checks](tests.md#workload-upgrade) exercise
these contracts with the local compute changes.

## Review order

Each category has two decisions. The first index identifies the decision across
the review. The second gives its position within the category.

| Overall | Category | Within category | Decision | Status |
| --- | --- | --- | --- | --- |
| 1/12 | 1/6 · Execution contract | 1/2 | [What state must a workload expose?](#1-of-12--state-ownership) | Settled · B |
| 2/12 | 1/6 · Execution contract | 2/2 | [How do members advance, stop and report completion?](#2-of-12--progress-and-completion) | Settled · B |
| 3/12 | 2/6 · Authoring | 1/2 | [Which forms should authors use for calculations, simulations and ensembles?](#3-of-12--workload-forms) | Settled · B |
| 4/12 | 2/6 · Authoring | 2/2 | [How do Rust registration and study configuration select a workload?](#4-of-12--registration-and-study-selection) | Settled · A |
| 5/12 | 3/6 · Adapters | 1/2 | [Which Cargo features and dependency boundaries isolate staged support?](#5-of-12--cargo-features-and-adapter-boundaries) | Settled · B |
| 6/12 | 3/6 · Adapters | 2/2 | [Which preparation and execution steps can the staged adapter automate?](#6-of-12--staged-execution) | Settled · C |
| 7/12 | 4/6 · Resources | 1/2 | [Who grants capacity and retains it through the last numerical owner?](#7-of-12--resource-grants-and-lifetime) | Settled · B |
| 8/12 | 4/6 · Resources | 2/2 | [How do placement policy, fallback and actual execution appear in results?](#8-of-12--placement-and-execution-evidence) | Settled · B |
| 9/12 | 5/6 · Observations and data | 1/2 | [Who selects due streams and collects measurements at each boundary?](#9-of-12--observation-scheduling-and-collection) | Settled · B |
| 10/12 | 5/6 · Observations and data | 2/2 | [How do tasks consume verified results, resume checkpoints and reuse completed work?](#10-of-12--results-checkpoints-and-reuse) | Settled · B |
| 11/12 | 6/6 · Migration and verification | 1/2 | [Which public contracts, schemas and consumers change in this upgrade?](#11-of-12--migration-scope) | Settled · A |
| 12/12 | 6/6 · Migration and verification | 2/2 | [Which reference cases and checks establish acceptance?](#12-of-12--acceptance-and-verification) | Settled · Reference cases |

For each decision, record the choice, rationale, effects on other decisions
and an observable acceptance condition. Reopen a settled item if a later
decision invalidates its assumptions.

The agreed delivery order is documentation, code, then verification. Update the architecture, affected API contracts, authoring guides
and migration instructions first. Mark planned behavior explicitly until
implementation and verification establish it. Refactor code against those
contracts and record actual verification separately.

## 1 of 12 · State ownership

**Category 1/6 · Execution contract · Decision 1/2 · Settled**

Should every member expose a stable Workflow `SystemState` to the generic driver?

### Current behavior

The [execution driver](../rust/src/task/execution.rs) checks member identity,
state address, schema identity, progress and completion. The
[simulation bridge](../rust/src/task/simulation/execution.rs) constructs a
temporary projection of due measurements to satisfy this interface. The
projection is separate from the live numerical state.

### Cases that constrain the choice

| Reference case | What the design must accommodate |
| --- | --- |
| OmniFluid pilot · `0cb9583` · `examples/workflow_pilot/src/model.rs` | The model retains a live numerical run. Preparation completes at iteration zero. Evolution exposes specific observations and a separate checkpoint. |
| DSES Simulator · `d445ced` · `src/workflow/execution.rs` | Several members share a numerical context. Each exposes a stable state, its own completion reason and its own final recording. |
| Numerical Methods for Physics · `4749be8` · `runner/src/studies.rs` | Nine calculations wrap a complete solve in one advance and produce a diagnostic result. |
| Fandong · `4c5fab0` · `dispatcher/studies/ising_mapping/src/lib.rs` | The mapping audit records sparse updates and grouped diagnostics on a different schedule from full state. |

### Alternatives

| Choice | Benefit | Cost |
| --- | --- | --- |
| A · Require `SystemState` for every member | Preserves the current driver and its address checks. | Workloads with independent state must continue constructing a Workflow projection. |
| B · Require member metadata and access to declared outputs | Lets each model choose its state representation. Existing state-backed models can supply their fields directly. | The generic driver needs explicit validation of member identity, progress, completion and measurement schemas. |
| C · Give each adapter its own execution driver | Lets adapters specialize their entire lifecycle. | Duplicates cancellation, member validation, recording and failure handling. |

**Settled choice B.** The model owns its scientific state. `SystemState` remains
an optional facility. The generic driver requires no particular storage
representation or address. A live member reports its stable identity,
scientific coordinate when applicable, progress and completion. The driver can
request declared outputs at a completed boundary.

**Rationale.** DSES can continue exposing state-backed fields while resident
models and solvers can supply typed results directly. Both use one set of
lifecycle and output checks. A state-backed implementation can validate its address and
schema locally. The shared driver must still reject changed identities,
regressing coordinates, advancement after completion and incompatible outputs.

**Acceptance condition.** A state-backed ensemble and a resident
simulation use the same driver. The ensemble preserves independent member
results. The resident simulation can advance through an unsampled boundary
without constructing a Workflow state or extracting a recording payload.
Failed advances publish no successful observation.

**Still open.** This choice leaves the Rust trait signatures, workload forms,
observation batching and persistent formats to their respective decisions.

## 2 of 12 · Progress and completion

**Category 1/6 · Execution contract · Decision 2/2 · Settled**

What must a workload report when it returns control to Workflow?

The [current driver](../rust/src/task/execution.rs) requires at least one member
to increase its iteration on each successful step. The [simulation bridge](../rust/src/task/simulation/execution.rs)
requires exactly one iteration per advance. This suits an oscillator. A complete
solve currently has to invent a step, and preparation may finish during initialization.

| Choice | Benefit | Cost |
| --- | --- | --- |
| A · Require a scientific iteration on every advance | Simple progress and recording checks. | Calculations need artificial iterations. |
| B · Return control at bounded work boundaries and report member outcomes | Supports calculations, simulations and coordinated ensembles with one driver. | Each workload must describe meaningful progress and safe stopping points. |
| C · Let workloads run to completion and send callbacks | Gives applications full control of their execution loops. | Each loop must coordinate cancellation, recording and finalization with Workflow. |

**Settled choice B.** Workflow schedules the workload as a
unit. The workload coordinates its members, owns scientific stopping criteria
and reports each member's status at a consistent boundary.

**Rationale.** Separating scientific coordinates, computational progress and
completion lets a solver finish without a synthetic clock. Workflow retains
control of recording and cancellation while numerical libraries can batch work.

- A member may finish during initialization. A calculation can return a result
  without a scientific clock. A long solve can report completed units of work
  between bounded calls without creating scientific samples.
- A successful advance must move at least one active member forward or complete
  it. Other members may wait. Progress must be verifiable from a change in a
  declared coordinate, completed work count or completion status. A repeated
  status message alone cannot satisfy this rule.
- An iterative model must respect its declared step semantics, observation
  boundaries and stopping limits. A scientific stop can precede a configured
  upper bound. Preserve the actual final coordinate and reason.
- Completed members remain identifiable and frozen while others continue.
  Workflow finalizes each member once and checks cancellation between calls.
  Task success requires all members to complete and their outputs to commit.
  Failure or cancellation cannot produce a successful task receipt.

### Staged batches and failed advances

The [compute execution contract](https://github.com/dingyisun0101/staged-compute/blob/v0.3.0/docs/CONTRACT.md#execute-observe-and-restore)
allows a synchronous `execute_steps(n)`. The [spring chain example](https://github.com/dingyisun0101/staged-physics/blob/v0.2.0/examples/spring_chain.rs#L72-L74)
executes 64 steps between energy samples. The model defines the relationship
between numerical steps and scientific coordinates.

**Bounded advancement.** A call may cover multiple steps only up to the
next required observation, stop check or return of control to Workflow,
whichever comes first. If the model must check a stop condition each step,
use single steps unless the workload can enforce that condition inside the
batch and return the exact stopping boundary.

On error, report the last confirmed numerical count and whether the live state
is still usable. Keep these facts separate from the last durable observation
and the last verified checkpoint. A failed call cannot establish a successful
sample or task receipt. The [placement tests](https://github.com/dingyisun0101/staged-compute/blob/v0.3.0/tests/placement.rs)
illustrate both cases to cover in Workflow.

| Failure case | Evidence available to Workflow |
| --- | --- |
| Host batch requests 16 steps and fails after 11 | The run reports 11 completed steps and remains usable. Record the failure without treating step 16 as reached. |
| Resident block fails | The prior confirmed count remains available. The invalid run rejects observation, further execution and checkpoint creation until restored from a compatible checkpoint. |

### Acceptance cases

- OmniFluid preparation completes without an advance. A Numerical Methods
  solve returns a result without inventing iteration one.
- The DSES short and long members finish at iterations one and two with
  separate final records. Reject a call that leaves all members unchanged and
  any attempt to advance a completed member.
- At iteration 100, with a 64-step cap and the next required sample at 150,
  allow at most 50 steps. If the model stops at 127, report 127 and collect
  its final observations exactly once. Exercise both failure cases above.

The exact progress types, registration syntax and recording configuration
remain open for later decisions.

## 3 of 12 · Workload forms

**Category 2/6 · Authoring · Decision 1/2 · Settled**

How should model authors describe a complete calculation, an evolving
simulation and a group of coordinated members?

| Choice | Benefit | Cost |
| --- | --- | --- |
| A · Three peer forms, Calculation, Simulation and Ensemble | Authors can select a dedicated ensemble interface. | The ensemble interface must express both result-oriented and evolving members. |
| B · Two forms, Calculation and Simulation, each supporting an ensemble | Authors choose the scientific behavior and member coordination independently. | The design needs a clear coordination interface for multi-member workloads. |
| C · One general Workload interface | A single public contract covers custom coordination. | Authors of simple models must handle member bookkeeping and lifecycle details. |

**Settled choice B.** A calculation produces a result and
may report intermediate work. A simulation exposes evolving scientific
coordinates and observations. Either can run as a single member or as a
coordinated ensemble under one workload. Both native and staged adapters
must support these choices through the shared execution contract.

**Rationale.** Scientific behavior and coordination vary independently.
Single-member authors need no indexing or coordination code. Ensemble authors
can coordinate work while retaining the same progress and completion rules.

The ensemble coordinates the active members under one resource grant. Each
member retains its identity, observations and completion. A mathematical
collection internal to a model needs no Workflow members unless it exposes
separate scientific results. A parameter sweep expands independent cases
into tasks. A replicate repeats the study under its own replicate identity.

**Acceptance cases.** The oscillator exposes one simulation. A
quantum-well solve exposes one calculation. DSES coordinates ecosystems
within one simulation and preserves their distinct terminal records. Two
solvers that share a factorization could form a calculation ensemble if
they require coordinated execution and individually recorded results.

Decision 4 covers registration and study syntax. These names describe
authoring concepts and leave Rust trait names and configuration keys open.

## 4 of 12 · Registration and study selection

**Category 2/6 · Authoring · Decision 2/2 · Settled**

Should a study name the scientific form explicitly, infer it from the linked
runner, or also select a numerical adapter?

Today the [registration macros](../macros/src/lib.rs) submit linked models to
[one catalog](../rust/src/task/catalog.rs). [Config](../rust/src/config/manifest.rs)
parses distinct `simulation` and `execution_unit` selectors. The registration key
also identifies the parameter section and participates in [task-scoped seed
derivation](../rust/src/task/unit.rs).

| Choice | Example task selector | Consequence |
| --- | --- | --- |
| A · Explicit scientific form | `"simulation": "oscillator"` | A reader can identify the form from the study. Preflight must check it against the registration. |
| B · One selector | `"workload": "oscillator"` | Shorter schema. Form-specific checks depend on resolving the linked registration. |
| C · Explicit adapter selection | `"simulation": "oscillator", "adapter": "staged"` | A single runner can offer several implementations under one name. The study now depends on the runner's adapter choices. |

**Settled choice A.** Use one linked catalog with a unique
key for each registered model. Rust declares the form and implementation.
The study names the form and key. The model handles any member coordination.
The same key selects parameters in `parameters.json`.

**Rationale.** Study authors can see which tasks evolve and which return a
calculation result. An equivalent implementation can change adapters without
requiring the author to edit the scientific study.

| Agreed Rust attribute | Selector in a study task | Parameter section |
| --- | --- | --- |
| `#[calculation("quantum-wells")]` | `"calculation": "quantum-wells"` | `quantum-wells` |
| `#[simulation("oscillator")]` | `"simulation": "oscillator"` | `oscillator` |
| `#[simulation("simulator")]` | `"simulation": "simulator"` | `simulator` |

These fragments show selection only. Config rejects conflicting selectors.
The catalog rejects duplicate keys. Study preflight rejects unknown keys or
form mismatches before numerical initialization. Preserve the workload key
across equivalent runner builds and record the actual implementation in
provenance. If two implementations coexist in one runner, A requires distinct
keys. Comparisons that require shared randomness must account for the effect
of distinct keys on seed derivation.

**Acceptance cases.** A native runner and a staged runner implementing
the same model contract accept the same study and parameter section. A DSES
ensemble uses the simulation selector. A calculation needs no iteration target.
Selecting the oscillator as a calculation fails preflight. External programs
and Python tasks keep their existing selection mechanisms.

## 5 of 12 · Cargo features and adapter boundaries

**Category 3/6 · Adapters · Decision 1/2 · Settled**

Should the native adapter always accompany the runtime, or should each
adapter be independently selectable inside the existing package?

The [current manifest](../rust/Cargo.toml) enables `runtime` and `macros` by
default. The [feature checks](../scripts/check_features.py) already test
protocol, client and dashboard builds in isolation. Keep one public
`scientific-workflow` package and the procedural macro helper.

| Choice | Default experience | Tradeoff |
| --- | --- | --- |
| A · Bundle native support with `runtime` | Enable `staged-suite` to add staged models. | Fewer build combinations, but a staged build always includes the native adapter. |
| B · Independently select `native` and `staged-suite` | Native support is on by default. Enable `staged-suite` to add staged models. | Additional build checks demonstrate that the runtime and both adapters can stand alone. |

**Settled choice B.** Both adapter features enable the
generic runtime. Neither enables the other. Only the staged adapter imports
the optional `staged-compute` 0.3.0 dependency. Applications select mathematical
and physical libraries and device providers as needed. Enabling the adapter
alone requires no CUDA installation. Keep registration macros common to both.

**Rationale.** Independent builds expose accidental dependencies between the
adapters and the runtime. The default preserves a simple native setup, and
one additional Cargo feature enables mixed studies.

| Intended consumer | Cargo selection for the Workflow dependency |
| --- | --- |
| Native runner | Defaults (`runtime`, `native`, `macros`) |
| Native and staged runner | Defaults plus `staged-suite` |
| Staged runner without the native adapter | Defaults off, `staged-suite` and `macros` |
| Generic runtime | Defaults off, `runtime` |
| Protocol, client or dashboard only | Defaults off, select the corresponding feature |

**Acceptance cases.** Check each selection in isolation. Verify that
the runtime compiles without either adapter, both single-adapter runners
register calculations and simulations, and a combined runner accepts both
adapters in one study. Check normal dependency trees for accidental staged
dependencies in native and lightweight builds. Check module imports separately
so the generic layer stays independent when both adapters are enabled.

## 6 of 12 · Staged execution

**Category 3/6 · Adapters · Decision 2/2 · Settled**

How much of the staged numerical lifecycle should a model author implement?

| Choice | What the author supplies | Tradeoff |
| --- | --- | --- |
| A · Context only | All preparation, instantiation, advancement and observation code, using an admitted context. | Flexible, but every simple model repeats the same calls. |
| B · Managed program only | One staged program, input bindings, clock and output mappings. | Simple for regular models. Difficult to express coordinated runs and specialized stopping rules. |
| C · Managed program plus custom coordination | Use the managed implementation for ordinary programs or provide custom numerical operations under the same driver. | Covers both cases at the cost of testing two ways to supply numerical behavior. |

**Settled choice C.** Use one staged adapter. A managed
program is a reusable implementation of its numerical operations. A custom
model can implement those operations when it needs to coordinate several
runs or evaluate scientific conditions between steps. The model author chooses
in Rust. Both use the same registration and study selectors from decision 4.

**Rationale.** A single program can delegate routine calls to the adapter.
Models coordinating several runs retain control of their scientific operations.
Both share the same experiment lifecycle and failure handling.

| Responsibility | Managed program | Custom coordination |
| --- | --- | --- |
| Scientific definition, input meaning, stop criteria and observable semantics | Model | Model |
| Prepare and instantiate under the admitted context | Adapter calls the suite with model bindings | Model prepares and binds its runs under the same grant |
| Advance and collect requested outputs | Adapter uses the declared step and observation mappings | Model coordinates runs within the supplied bounds and returns typed results |
| Admission, cancellation checks, validation, recording and task receipts | Shared Workflow driver | Shared Workflow driver |

Keep preflight free of numerical execution. Construct live runs after admission
and keep them on their owning thread, including observation and destruction.
Pass only transferable inputs and results between threads. The suite owns
numerical planning and execution. Decision 7 addresses the lifetime of the
grant through the final resource owner.

**Acceptance cases.** A spring chain can supply a program, bindings
and energy measurement without writing a Workflow stepping loop. A DSES-style
ensemble can advance active ecosystems together and stop one independently.
Both paths must honor the bounds and failure semantics of decision 2, including
the prohibition on successful recording after a failed advance. Verify both
with a live run that cannot move between threads.

## 7 of 12 · Resource grants and lifetime

**Category 4/6 · Resources · Decision 1/2 · Settled**

When can Workflow reassign capacity used by a staged workload?

Workflow's [existing backend contract](backend-execution.md) keeps a reservation
active through the last numerical owner. The [runtime](../rust/src/runtime/resources.rs)
admits work against the study budget. The design question is how to preserve
that guarantee for managed and custom staged workloads.

In staged-compute 0.3.0 a [parallel plan](https://github.com/dingyisun0101/staged-compute/blob/v0.3.0/src/plan.rs#L215)
can retain the context's worker pool. An [in-memory checkpoint](https://github.com/dingyisun0101/staged-compute/blob/v0.3.0/src/run.rs#L272-L284)
and a [portable checkpoint schema](https://github.com/dingyisun0101/staged-compute/blob/v0.3.0/src/portable/schema.rs#L46)
can each retain a plan. Dropping the run alone therefore cannot prove that
all resources have been released. Detached serialized bytes carry no live plan.

| Choice | Enforcement | Tradeoff |
| --- | --- | --- |
| A · Confine all live resources to the task | The adapter keeps every resource owner inside a controlled scope and releases the grant once they are destroyed. | Simpler accounting. Custom code must never obtain a clonable resource owner that can escape the scope. |
| B · Share a reservation through resource owners | Every object retaining admitted resources also retains a handle to the same reservation. Release capacity after work finishes and the last owner drops. | Supports custom numerical ownership. An escaped handle can hold capacity and delay queued work. |

**Settled choice B.** Workflow admits one grant per active
workload against the study budget. Ensemble members, nested numerical calls
and observations share that grant. The adapter translates the grant and the
numerical backend enforces its limits. Sharing a handle adds no capacity.
An admitted backend uses its own workers without an additional Workflow pool.
Release the reservation only after outstanding work has finished and the last
owner of admitted resources has released its handle.

**Rationale.** Custom coordination can retain a plan or checkpoint after a run
ends. Keeping capacity charged through those owners prevents Workflow from
promising that same capacity to another workload prematurely.

Keep resource owners local to the task by default. Drop temporary caches and
finish outstanding work during success, failure and cancellation cleanup.
Keep outstanding reservations visible until release. Publish independent
measurements or checkpoint bytes for downstream use. Reopening saved data
for computation requires fresh admission.

**Integration constraint.** The released compute context exposes no equivalent
of the old external resource lease hook. A wrapper around the context alone
cannot track independent plan clones. Decision 11 authorizes a backend-neutral
lifetime hook in staged-compute for this purpose.

**Acceptance cases.** With four CPUs reserved from a four-CPU budget,
a queued four-CPU task waits while a retained plan still owns the pool, even
after the first run drops. Dropping the final owner enables admission exactly
once. Repeat through cancellation and failure. Retaining only exported bytes
must allow the next task to start.

## 8 of 12 · Placement and execution evidence

**Category 4/6 · Resources · Decision 2/2 · Settled**

When a GPU is available, how should authors express whether the numerical
work may, should or must run there?

The current [Workflow backend options](../rust/src/task/resources/backend.rs)
can require a usable GPU at initialization. That establishes availability.
The staged suite distinguishes [selection policies and placement classes](https://github.com/dingyisun0101/staged-compute/blob/v0.3.0/src/device.rs#L5-L24).
A mixed block performs recurring numerical work on both CPU and GPU. A grant
permitting both devices can also yield a CPU-only or GPU-only plan.

| Choice | Contract | Tradeoff |
| --- | --- | --- |
| A · Control availability only | Workflow grants devices and leaves placement requests entirely to application code. | Simple runtime settings. A study operator cannot require a particular placement through Workflow. |
| B · Separate permission from placement | Workflow bounds available resources and passes a scoped automatic, preferred or required placement request to the adapter. | Clear fallback rules across adapters. Each adapter must validate what it can enforce and report. |

**Settled choice B.** Keep the global resource policy in
`runtime.json` and scope narrower requests to the relevant workload. A request
must respect the grant and the model's scientific constraints. It cannot
change precision, algorithms or stochastic semantics to obtain a device.
The numerical backend chooses among eligible implementations. Automatic
placement is the default within the grant.

**Rationale.** A study can run CPU preparation and require GPU evolution.
Recording these choices separately lets readers distinguish the resources
available to each task from the work it actually performed.

| Request | Expected behavior |
| --- | --- |
| Automatic | Any eligible placement is valid. Choosing CPU when GPU is available can be an ordinary planner decision. |
| Preferred class | Honor the preference when possible. Record any unmet preference, its scope and reason. |
| Required class | Reject incompatible placement before executing the affected numerical work. An exact GPU requirement excludes a mixed plan. |

Separate the requested policy, granted resources and initialized devices,
selected [plan](https://github.com/dingyisun0101/staged-compute/blob/v0.3.0/src/plan.rs#L569-L622),
and confirmed work. Record provider, placement and selected worker count when
available. Associate completed work with its plan. Mark unavailable counters
as unknown. A prepared but unused plan establishes no executed steps.
An execution error follows decision 2. A preference does not authorize
silently replaying failed work on a different provider.

**Acceptance cases.** A CPU preparation task and a GPU-required
simulation coexist in one study. With no eligible GPU implementation, the
preferred case records a reason and can run on CPU, while the required case
fails before numerical advancement. A run completing at initialization
reports zero advances even if a GPU was initialized. A reused task retains
the original execution evidence and identifies reuse in the current run.

## 9 of 12 · Observation scheduling and collection

**Category 5/6 · Observations and data · Decision 1/2 · Settled**

How should Workflow request measurements when several streams or ensemble
members need observations at the same completed boundary?

The [simulation adapter](../rust/src/task/simulation/recording.rs) determines
which values to extract. The [observation session](../rust/src/observation/session.rs)
checks cadence and prior samples again when staging records. DSES also checks
when to evaluate ring statistics. These checks must agree when a member ends
between scheduled samples.

| Choice | Behavior | Tradeoff |
| --- | --- | --- |
| A · Individual requests | Workflow selects due streams and requests each distinct member and observable separately. | Simple authoring. Related observables may repeat intermediate work. |
| B · Grouped request with an individual default | Workflow selects once and sends all due member and observable pairs together. A default implementation evaluates each pair individually. | Simple models keep a single-value callback. Advanced models can share reads and reductions, with additional validation of the returned batch. |
| C · Model schedules collection | Each model evaluates its own cadence and submits records. | Flexible, but every model must preserve scheduling, final samples and deduplication. |

**Settled choice B.** The study specifies recording intent.
The model declares observables, their meanings and any mandatory scientific
sampling constraints. Workflow validates the plan before execution and uses
it both to bound advancement and to select streams at the actual boundary.
Scientific checks needed for evolution or stopping run even when no recording
is due.

**Rationale.** One scheduling decision keeps extraction and recording aligned
when a member stops early. Both adapters accept a grouped request. The default
evaluates individual values so simple models need only a single-value callback.
Models with shared data may evaluate the group together.

1. Select due streams independently for each member, including final samples
   on completion. Deduplicate overlapping initial, periodic and final triggers.
2. Collect each distinct requested value once per member and boundary. Include
   member identity and coordinate where applicable. Skip collection when
   nothing is due. Models may share intermediate work under the existing grant.
3. Validate the returned identities and types. Reuse a measurement across
   all requesting streams while preserving their separate records and order.
4. Stage each member's due records within existing memory and spill limits.
   A collection, validation or encoding failure must leave the affected
   batch unpublished and its sampling markers unchanged.

**Acceptance cases.** At iteration 12 of a 20-step OmniFluid run,
request statistics (every 3), particles (every 4) and topology (every 6)
together. Skip the checkpoint (every 10). A DSES member finishing off cadence gets
exactly one final ring sample while an active sibling keeps its own schedule.
An empty Fandong flip list is a valid observation. Preparation completing
at initialization records each selected stream once.

## 10 of 12 · Results, checkpoints and reuse

**Category 5/6 · Observations and data · Decision 2/2 · Settled**

How much of the work of reading a scientific result should Workflow handle?

The [dependency API](../rust/src/task/dependencies/api.md) already scopes
upstream results and checks selection cardinality. Applications typically
open a verified artifact set, register decoders and select a payload from a
recording. [Task reuse](guide/11-reusing-results.md) has separate checks for
the receipt, scientific inputs, software and committed outputs.

| Choice | Author experience | Tradeoff |
| --- | --- | --- |
| A · Compose existing readers | Authors choose a dependency, decoder and reader for each handoff. | Flexible, but repeats common decoding and validation across applications. |
| B · Typed reads over verified artifacts | Authors select a source, name an output and request a typed value, series or stream. | Reduces routine code and preserves custom readers. Some mismatches surface when opening the data. |
| C · Require typed declarations on every graph edge | Producers and consumers declare matching output and input contracts before launch. | Enables more preflight checks, with additional declarations for dynamic analyses and external programs. Actual data still requires verification. |

**Settled choice B.** Provide the same selection and reading
rules to native and staged workloads. Reuse the existing verification and
storage infrastructure. Preserve explicit phase, workload and member filters,
replicate and sweep scope, and single versus multiple selection. A request for
the latest value applies to one selected stream. Ambiguous sources must fail.
Support bounded streaming for large data. Verify the requested data before
publishing a dependent task's success. Keep verified artifact access for
specialized formats. Models validate scientific meaning and compatibility.

**Rationale.** An ordinary caller can ask for a value by name and type without
assembling a decoder registry or repeating a schema on every dependency edge.
Preserve the [latest-value reader's](../rust/src/persistence/local/stored_state_series_reader.rs)
ability to verify and decode the last chunk without loading earlier chunks.
This verifies the requested value only. A complete stream read must reach
verified end of stream. A partial read cannot establish full stream integrity.

| Operation | Authority and effect |
| --- | --- |
| Read a result | Workflow verifies the selected dependency and decodes the requested output. The consumer starts its own work. |
| Resume a checkpoint | The caller explicitly selects a checkpoint. Workflow verifies the input and admits fresh resources. The model and adapter validate compatibility and restore the scientific state, clock and random streams. |
| Reuse a completed task | Workflow verifies a compatible successful receipt and its outputs, then references the result without running that task again. |

An ordinary observation never implicitly resumes a model. An explicitly
requested incompatible checkpoint fails with a diagnostic. Preserve the
existing behavior for missing or incompatible reuse receipts. Active tasks
restart from the beginning and inactive prerequisites require valid results.

**Acceptance cases.** OmniFluid reads a single prepared state and
can explicitly continue from a compatible checkpoint. The Brownian study's
two analyses read the same replicate's recording. A large event series can
be consumed incrementally. Reject an ambiguous single selection, a corrupted
stream and an incompatible checkpoint. Reuse a verified successful sibling
when another task fails.

## 11 of 12 · Migration scope

**Category 6/6 · Migration and verification · Decision 1/2 · Settled**

**Workflow migration.** Make one coordinated breaking change to model authoring,
configuration and the result contracts affected by the new workload forms.
Update the Rust crate, macro helper, Python companion, affected protocol
documents, examples, test fixtures and migration guide together. Replace the
old execution-unit selector in new studies. Preserve existing scientific
keys, member identities and seed scopes during migration. Document any explicit
identity change and its consequences for replay.

The [recording](../protocol/recording-v7.md) and [NPY](../protocol/npy-v3.md)
formats require iteration coordinates. The [Rust](../rust/src/task/dependencies.rs)
and [Python](../python/src/scientific_workflow/dependencies.py) dependency readers
currently require a final iteration. A calculation result needs a typed value
without a fabricated time axis. Use a distinct result kind behind the same
verified input API. Preserve simulation formats where their guarantees still
hold. Version changed contracts explicitly and retain deliberate historical
recording and NPY reading as specified in [compatibility](../protocol/compatibility.md).
Keep old evidence intact and prevent incompatible receipts from authorizing reuse.

**Scope decision.** Decision 7 requires the grant to follow the last
owner of admitted resources. Both routes must pass the same lifetime tests.

| Route | Custom author experience | Implementation and distribution |
| --- | --- | --- |
| A · Add a neutral lifetime hook to staged-compute | Authors use ordinary suite plans, runs and checkpoints. Cloning a plan retains the grant automatically. | Change the upstream context and prepared resource owners. Coordinate dependency versions before release. |
| B · Confine changes to Workflow | Custom code uses Workflow handles for resource-bearing operations. Clones retain the grant through those handles. | Keep released compute 0.3.0. The adapter must prevent raw owners from escaping and may need additional interfaces for suite-specific operations. |

**Settled choice A.** The upstream hook holds an
opaque lifetime token without importing Workflow. Keep ownership bookkeeping
at resource creation, sharing and destruction, outside numerical element loops.
Keep standalone suite callers unaffected. Verify final release after worker
and device resources are quiescent, including cancellation and construction
failure. Wrapping a clonable raw context alone cannot enforce the guarantee.

[Math 0.4.0](https://github.com/dingyisun0101/staged-math/blob/v0.4.0/Cargo.toml)
pins compute 0.3.0. [Physics 0.2.0](https://github.com/dingyisun0101/staged-physics/blob/v0.2.0/Cargo.toml)
pins math 0.4.0. Use one compute source for local verification. A future release
must coordinate those pins so applications share the same Rust types. Local
refactoring does not include publication, yanking or changes to live campaigns.

## 12 of 12 · Acceptance and verification

**Category 6/6 · Migration and verification · Decision 2/2 · Settled**

**Choice.** Use minimal, executable reference cases in Workflow for the
refactor. Preserve the downstream repositories as independent consumers.
The examples should double as starting points for new authors. Their tests
should assert observable behavior and avoid relying on private implementation
details. The cases below define acceptance criteria. See the
[qualification record](tests.md#workload-upgrade) for observed results.

| Reference | Acceptance evidence |
| --- | --- |
| Native and staged oscillator | Equivalent registration, study and parameter files. Matching declared sample coordinates, terminal handling and deterministic seeds. |
| Numerical Methods solve | A calculation returns a typed result without a synthetic iteration. A reader retrieves it without constructing a trajectory. |
| OmniFluid preparation and evolution | One prepared input, overlapping observations, bounded advances and explicit compatible checkpoint restoration. Reject an incompatible checkpoint. |
| DSES ensemble | Shared grant and pairing stream, separate replacement seeds, independent stops and one final sample per member. |
| Fandong events | Preserve empty updates and distinct full-state cadence. Reject corrupt streams and ambiguous selections. |
| Failure and recovery | Distinguish a valid host boundary from invalid resident state. Reject partial publication. Reuse a successful sibling only after checking its receipt. |

Check isolated Cargo feature combinations, public authoring examples, Rust
and Python result contracts, negative cases, documentation and formatting.
Test that retained resource owners hold admission and detached data releases
it. Verify deterministic work counts, due requests and bounded reads directly.
Time measurements and real device behavior need separate evidence.

## Agreed scope

1. Update the authoritative architecture, contracts, feature matrix, protocol
   definitions, migration guide and acceptance plan before changing code.
2. Implement one driver for calculations and simulations with optional ensemble
   coordination. Keep native and staged support independently selectable.
   Apply the agreed upstream boundary from decision 11.
3. Deliver the shared admission, placement evidence, observation and verified
   result paths. Migrate in-repository examples and consumers, then report
   focused verification against the acceptance criteria.
4. Track full downstream integration, performance campaigns and stress tests
   separately from focused checks. Preserve all existing scientific data.
