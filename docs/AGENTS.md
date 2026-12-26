# Instructions for application agents

For the schema 3 upgrade, follow the [workload architecture and migration contract](workload-architecture.md).

Read this file before creating, configuring, running, analyzing, or migrating a
Workflow application. Framework maintainers also read [../AGENTS.md](../AGENTS.md).
Current contracts are Rust 0.22.0 / Python 0.8.0; follow [migration.md](migration.md)
for the fully breaking upgrade.

## Scientific ownership

Identify the question, units, controls, independent variables, initialization,
replicates, observations, completion criteria, required products, and acceptance
tolerances. Preserve existing algorithms and scientific settings. Ask only for
missing scientific choices that cannot be inferred; never invent tolerances.
Prefer configuration changes and existing models/analysis before adding code.
Physics in Parallel owns numerical behavior; Workflow owns orchestration.

## Authoring

Use required study.json schema 3, runtime.json, and parameters.json under
wf_configs/. Science/graph/seeds/replicate count belong in study; global operations
in runtime; resolved values/sweeps in parameters. Task/phase-specific resources,
environments, concurrency, and timeout remain local to their declaration.
Unknown fields and duplicate keys are errors. Use strict typed constants.
Register a calculation with `#[calculation]` or a simulation with `#[simulation]`.
Use the second argument `staged` for a staged implementation and keep the
same study selector and parameter key. Use the root `run(&Path)` facade.
Do not construct schedulers, persistence writers, output ordinals, or dashboards.

## Execution and evidence

Treat input folders as input only. Configure external disjoint storage/workspace.
Declare external scientific inputs, software, and numerical environment so capture
precedes execution. Keep credentials in external profiles, never source configs.
Programs use TaskContext and captured snapshots, not unresolved authored JSON.
Preparation results belong in task artifacts/dependencies, never rewritten input.

Run effect-free check before start. Launch through the linked model runner;
custom registrations are not discovered dynamically by the generic CLI.
Start returns readiness. Use explicit wait to establish actual terminal outcome.
All live status, events, logs, and controls use RunClient/socket. Dashboards are
disposable clients. A durable running record is not proof the engine is alive.
Campaigns execute studies in series; parallelism/budgets stay within each study.

## Data, recovery, and retention

Prefer verified ArtifactSet readers and portable locators. Materialize only needed
subtrees with an explicit byte budget, retaining leases through every mmap/read.
Consume streams through EOF for full integrity verification. Do not build separate
HTTPS/Drive clients or parse CAS paths inside scientific adapters.
Use task-level committed receipts for reuse. Missing/incompatible active tasks
restart from the beginning; checkpoint continuation is a separate scientific API.
Use named seeds independent of scheduling/time. Explicit group streams share
randomness, while actual-content assertions establish shared prepared inputs.

Declare processed products and reproduction inputs. Preview and apply the standard
seal operation; never manually delete raw data or bypass leases. Request full
reproduction only with captured study-owned comparison code and explicit criteria.
Preserve original outcome and history independently of artifact availability.

## Validation and documentation

Validate small complete scientific cases, failure/recovery, remote readback, and
retention on disposable destinations. Report emulator versus live provider checks
accurately. Update configuration, examples, project agent instructions, migration,
and scientific reproduction criteria together. Never hide a migration behind old
field aliases or an old-layout fallback. Publication/push is a separate action
requiring the user's authorization.
Validate capture with the deployment's actual interpreter layout. A venv-only
check does not establish that a global-prefix Python installation is reproducible.

Use the macro helper selected by the same locked Workflow revision; do not mix
development model APIs with the published release. NPY conversion requires
NumPy 2.5.5+ and threadpoolctl 3.8+; source builds
use Maturin 1.16+. Install the coordinated Python 0.8 companion, including its native extension. Dependency qualification is recorded in
[../upstream.md](../upstream.md).

## Feature-selected package and progress

Use `scientific-workflow` for runtime, protocol, client and binaries. Disable
defaults for client/protocol/dashboard-only consumers; select `cli`/`dashboard`
for installed tools. The optional procedural macro implementation is the only
separate maintained Rust helper. Python builds its bridge from the same package.
Do not introduce new family packages. Progress is coalesced telemetry, not an
iteration-complete audit log; lifecycle records and scientific observations retain
their separate durability contracts. Include many-task/slow-storage contention
checks when changing progress. Follow [0.18 migration](migration-0.18.md) and the
[registry retirement plan](crate-retirement-plan.md); registry removal is a separate
action, not a way to fix local lockfiles.

CPU-only native backends that enforce task-local worker capacity declare
`COMPUTE = ComputeRequirement::BackendManagedNativeCpu`. Clone the supplied CPU
token into the backend owner, run within its fixed capacity, and synchronize each
call. Auto policy uses explicit task threads or one CPU; isolated policy requires
explicit task threads. Native studies must fit visible CPU capacity. No Workflow
Rayon pool or GPU token accompanies this requirement. Avoid global Rayon calls
from these units; nested parallel work must share the same admitted backend grant.

Whole-process backend-managed workloads declare `COMPUTE = ComputeRequirement::BackendManaged`.
The study and any isolated task budget must cover the whole process-visible CPU
set. Clone `InitializationContext::cpu_allocation()` into the backend resource
owner; synchronize work before returning from initialize/step. Workflow owns
admission, cancellation and recording, while the backend owns numerical workers.
No CubeCL or staged dependency belongs in Workflow's runtime or client contracts.

Use `#[simulation("model-name")]`
for a deferred numerical model. Implement the public Simulation/RunningSimulation
contracts beside the independent numerical API; see
[the contract](../rust/src/task/simulation/api.md). Put `simulation`, `run_until`,
and `record` in the study task, and scientific values in its parameters section.
Use model-owned observable names. Do not create an authoritative host state mirror
or initialize numerical state during effect-free model definition/preflight.
Advanced StateSimulation remains appropriate for ensembles and custom coordination.

## Study precision

Set `"precision": "f32"` or `"precision": "f64"` at the root of
`wf_configs/study.json`. The default is `f64`. The staged adapter supplies
the selected representation through `Executor::manifest()`. Use
`specialize!` once as the simulation is prepared. Placement and memory
limits cannot change the choice. Native code can read
`InitializationContext::precision()`. Verify that the algorithm supports
the selected width before running it. The native-only oscillator requires
binary64. The staged oscillator supports both widths.
