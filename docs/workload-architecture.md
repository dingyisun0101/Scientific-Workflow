# Scientific workloads · schema 3

This contract describes the Rust 0.21 and Python 0.8 upgrade. The [decision record](workload-refactor.md)
explains the choices. [Qualification](tests.md) distinguishes earlier results
from checks run on this implementation.

## Dependency direction

Applications register a calculation or simulation with one linked catalog.
Each form supports single members and ensembles. The generic task driver owns
boundaries, cancellation, input identity, validation and publication. Only an
adapter knows how its numerical state is represented. A native model can own
ordinary Rust data or use the state-backed simulation interface. The staged
adapter keeps each live run on its task thread. Its managed path binds a
program and typed observations. Custom coordination uses the same admitted
context for multiple plans. No scientific law belongs in Workflow.

| Cargo selection | Capability |
| --- | --- |
| Defaults | Runtime, native models and registration macros |
| Defaults with `staged-suite` | Native and staged models in one binary |
| Defaults off, `staged-suite,macros` | Staged models without the native adapter |
| Defaults off, `runtime` | Generic engine without numerical adapters |
| Defaults off, `client`, `protocol` or `dashboard` individually | Lightweight consumers |

Only the staged adapter depends directly on staged-compute. Its resource
guards require version 0.5.1. Use `staged::compute` for the linked types.
Keep math and physics dependencies in the application. For deferred operations
use [staged-math 0.6.0 and staged-physics 0.4.0](downstream-readiness.md).
Use a single compute version across the whole runner so that executor types match.

```toml
[dependencies]
scientific-workflow = { version = "0.22.1", features = ["staged-suite"] }
```

## Authoring and migration

Set `workflow_schema` to 3. Keep the three input documents, existing workload
keys, phase and member identities, parameter ordinals and seed purposes stable.
Use `#[simulation("key")]` and the `simulation` selector for evolving workloads.
Migrate hand-written state-backed units to the native state simulation contract.
A state-backed simulation owns its schema and observation plan. A deferred
simulation supplies a schema, a pure definition, initialization and a live model.
Declare its absolute target and streams in the study task.

```json
{"simulation":"oscillator","run_until":{"iteration":1000},"record":{"energy":{"every_iterations":10}}}
```

Use `#[calculation("key")]` for a result without a trajectory. Its task is
`{"calculation":"key"}`. The same key selects the parameters section. A linked
implementation establishes the adapter. Reject conflicting selectors, duplicate
registrations, mismatched forms and old study generations before execution.
Leave external program and Python tasks in their existing graph.

A single argument selects native registration. Use `#[simulation("key", staged)]`
or `#[calculation("key", staged)]` for a task-local staged model. See the
[three-build oscillator](../examples/oscillator/README.md) and
[staged API](../rust/src/staged/api.md). Both adapters use the same
`Simulation`, `RunningSimulation` and `Calculation` contracts. Native
`StateSimulation` supplies a state-backed alternative for existing ensembles.
Use `PlannedTaskKind::Calculation` or `PlannedTaskKind::Simulation` to inspect
the adapter and placement before execution.

## Execution and measurements

On each successful call an active member advances its coordinate, reports
increased completed work or finishes. Membership is stable. Completed members
stay frozen. Initialization may complete immediately. Respect the earliest of
the next sample, model stop and bounded return to Workflow. A batch-capable
model must check earlier scientific stops internally. The driver checks for
cancellation at boundaries. A failed call never generates a successful sample.

In Workflow 0.22.1 a deferred model may declare an absolute
`member_target_iteration(index)` within the study ceiling. The target stays
fixed after initialization. The earliest live member target also limits a
batch. A model can still stop early through `finished(index)` and expose
structured `completion_reason(index)` metadata at its terminal boundary.
The recording retains this evidence for initial, early and target completion.
Defaults preserve the study target and omit a reason.

Select due outputs once per member at the actual boundary, include terminal
samples and deduplicate overlaps. Default collection calls an individual
observable. An override may share reductions and transfers across the request.
Validate the response before handing it to bounded persistence. No host state
mirror is required. Models retain authority over their scientific state.
Checkpoint continuation requires an explicitly selected, compatible captured
input and fresh admission. Reuse requires a verified completed task receipt.

## Resources and evidence

The study grants capacity once per workload. All plan clones, ensemble members
and numerical observations share it. The last live owner releases it after work
finishes. Only owned, transferable data crosses worker boundaries. Serialized
checkpoint bytes are independent of admission.

A task may specify `"placement":"auto"`, `"placement":{"prefer":"gpu"}`
or `"placement":{"require":"mixed"}`. The three classes are `cpu`, `gpu`
and `mixed`. Deferred and calculation models default to the fixed CPU grant.
Staged workloads use backend-managed admission. Select `BackendManaged` for
GPU eligibility and supply the initialized provider through `Context::with_gpu`.

The global policy bounds eligibility. An automatic request allows any eligible
choice. A preferred placement records an unmet preference and reason. A required
placement fails when incompatible. CPU, GPU and mixed are distinct choices.
Preserve numerical constraints. Report the requested policy, granted resources,
initialized devices, selected provider and placement, and confirmed work
separately. Unknown counters stay unknown. A failed device batch invalidates
its run. Retain the last confirmed count for diagnostics. Reusing a receipt
preserves its original evidence.

## Results and qualification

Follow the [result contract](../protocol/workload-results.md) in Rust and Python.
Use dependency selectors to constrain sources before decoding. Prefer a typed
latest value or streamed series to materializing a whole trajectory.
Exercise all [reference cases](workload-refactor.md#12-of-12--acceptance-and-verification)
and independent feature selections. Check failure and cancellation, including
reservation lifetime and invalid input. Report focused checks separately from
cross-repository integration and measured performance.

## Study precision

Set `"precision": "f32"` or `"precision": "f64"` at the root of
`wf_configs/study.json`. The default is `f64`. The staged adapter supplies
the selected representation through `Executor::manifest()`. Use
`specialize!` once as the simulation is prepared. Placement and memory
limits cannot change the choice. Native code can read
`InitializationContext::precision()`. Verify that the algorithm supports
the selected width before running it. The native-only oscillator requires
binary64. The staged oscillator supports both widths.
