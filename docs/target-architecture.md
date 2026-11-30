# Scientific Workflow architecture and module tree

Implemented fully breaking generation: Rust 0.18.1 / Python 0.7.2. A module owns a
domain, private submodules divide its implementation, and a source unit is a file.
Scientific ExecutionUnit is an application-owned model contract. One public
Cargo package owns the runtime, client, protocol, tools and Python bridge; Cargo
features select them. The procedural macro helper remains separate. See
[the feature matrix](migration-0.18.md).

```mermaid
flowchart TD
    CLI[workflow CLI] --> Core[Core public facade]
    CLI --> Client[RunClient]
    Dashboard[Independent dashboard] --> Client
    Client --> Protocol[Versioned protocol]
    Core --> Config[Config / StudyPlan / CampaignPlan]
    Core --> Engine[Detached engine / journal / socket]
    Engine --> Runtime[Private runtime]
    Runtime --> Task[Task host ports / scientific units]
    Runtime --> Persistence[Recording and receipt mechanics]
    Engine --> Seal[Seal / reproduction ports]
    Core --> Artifact[Artifact SDK]
    Artifact --> Storage[Private verified storage adapters]
    Storage --> FS[Filesystem / mounted network]
    Storage --> HTTPS[Writable HTTPS API]
    Storage --> Drive[Native Drive]
    Python[Python native bridge] --> Artifact
```

Public application APIs are reexported through owning module roots. Lower-domain
traits own peer/host ports: task owns TaskExecutionHost, runtime owns StudyExecutor,
seal owns ReproductionRunner, and workspace owns TransferObserver. Coordinators
implement these ports; lower code does not import engine types. Storage uses
artifact descriptor contracts, while the artifact access implementation composes
private storage transport; neither backend defines scientific retention policy.
Client/protocol features compile independently of runtime; dashboard has no storage credentials.
Python transport delegates to the same public Rust SDK.

The root facade exposes run/check/start, handles, artifact opening, reproduction
and sealing. StudyPlan and CampaignPlan are immutable validated intent. Engine,
runtime, storage and workspace remain private. State/observation preserve science;
persistence owns verified recording mechanics. Macros only register linked units.

All live status/events/logs/commands/acknowledgements/wait use the socket. Durable
records remain authoritative after engine exit. Campaigns are strictly serial,
per-study budgets bound internal parallelism, and task commits support partial
recovery. All campaign member closures are captured before any member starts. Capture precedes launch; retention verifies reproduction/processed
products and journals removal. See the API map, protocol/socket.md and migration.

Backend-managed numerical units declare `ExecutionUnit::COMPUTE =
ComputeRequirement::BackendManaged`. Study validates whole-process CPU capacity;
Runtime reserves it across replicates and bypasses task-private Rayon. An opaque
`CpuAllocation` keeps admission and allocation reporting alive through the last
backend owner. Workflow imports no CubeCL or staged types. Native workloads keep
their existing private-pool policy. Optional mixed admission reserves the visible accelerator envelope with the same lifetime; see [backend execution](backend-execution.md).

Actual implementation units in the maintained Cargo package:

```text
rust/src/
  artifact/access.rs
  artifact/api.md
  artifact/lease.rs
  artifact/reference.rs
  artifact.rs
  bin/workflow-dashboard.rs
  bin/workflow.rs
  campaign/api.md
  campaign.rs
  client/api.md
  client.rs
  composition.rs
  config/api.md
  config/campaign.rs
  config/document.rs
  config/environment.rs
  config/error.rs
  config/expansion.rs
  config/manifest.rs
  config/parameters.rs
  config/program.rs
  config/python.rs
  config/runtime.rs
  config/simulation.rs
  config/specification.rs
  config/store.rs
  config/tests/config_workflow.rs
  config/verification.rs
  config.rs
  engine/api.md
  engine/bootstrap.rs
  engine/campaign.rs
  engine/journal/progress.rs
  engine/journal/state.rs
  engine/journal/tests.rs
  engine/journal.rs
  engine/launch.rs
  engine/reproduction.rs
  engine/server.rs
  engine.rs
  error/api.md
  error.rs
  lib.rs
  observation/api.md
  observation/encoding.rs
  observation/error.rs
  observation/plan.rs
  observation/session.rs
  observation/stream.rs
  observation/tests/observation_workflow.rs
  observation.rs
  persistence/api.md
  persistence/fs.rs
  persistence/inputs.rs
  persistence/local/error.rs
  persistence/local/json_payload_decoder.rs
  persistence/local/jsonl_format.rs
  persistence/local/queued_state_writer.rs
  persistence/local/stored_state_series_reader.rs
  persistence/local.rs
  persistence/operational_time.rs
  persistence/plan.rs
  persistence/session.rs
  persistence/tests/persistence_resilience.rs
  persistence/tests/persistence_workflow.rs
  persistence/tests/python_reader_conformance.rs
  persistence.rs
  prelude/api.md
  prelude.rs
  protocol/api.md
  protocol.rs
  provenance/api.md
  provenance/capture.rs
  provenance/environment.rs
  provenance/recovery.rs
  provenance/software.rs
  provenance.rs
  python.rs
  registry/api.md
  registry.rs
  runtime/api.md
  runtime/campaign.rs
  runtime/control.rs
  runtime/disk.rs
  runtime/error.rs
  runtime/event.rs
  runtime/execution/mod.rs
  runtime/execution/phase.rs
  runtime/execution/task.rs
  runtime/output.rs
  runtime/presentation.rs
  runtime/program.rs
  runtime/resources/admission.rs
  runtime/resources/compute.rs
  runtime/resources.rs
  runtime/reuse/mod.rs
  runtime/reuse/receipt.rs
  runtime/summary.rs
  runtime/tests/reuse_npy_filters.rs
  runtime/tests/runtime_workflow.rs
  runtime.rs
  seal/api.md
  seal.rs
  state/api.md
  state/error.rs
  state/measurement.rs
  state/schema.rs
  state/series.rs
  state/state.rs
  state/time.rs
  state/value.rs
  state.rs
  storage/api.md
  storage/backend.rs
  storage/filesystem.rs
  storage/gdrive/tests.rs
  storage/gdrive.rs
  storage/https.rs
  storage/pins.rs
  storage/transfer.rs
  storage.rs
  study/api.md
  study/compilation.rs
  study/error.rs
  study/plan.rs
  study/tests/study_workflow.rs
  study.rs
  task/api.md
  task/catalog.rs
  task/context.rs
  task/definition.rs
  task/dependencies/api.md
  task/dependencies.rs
  task/execution.rs
  task/project.rs
  task/tests/task_workflow.rs
  task/resources.rs
  task/resources/allocation.rs
  task/simulation.rs
  task/simulation/contract.rs
  task/simulation/execution.rs
  task/simulation/recording.rs
  task/simulation/tests.rs
  task/simulation/api.md
  task/unit.rs
  task.rs
  test_support.rs
  unit-authoring.md
  workspace/api.md
  workspace/capture_budget.rs
  workspace/cleanup.rs
  workspace/process_guard.rs
  workspace.rs
macros/src/lib.rs                 optional procedural-macro implementation
python/src/scientific_workflow/    Python API and conversion package
```

`rust/src/protocol.rs` and `client.rs` provide the feature-selected socket SDK.
`rust/src/bin/` contains both tool entry points; `rust/src/python.rs` owns PyO3
bindings. No separate protocol/client/controller/dashboard/native-bridge Cargo
package remains. Normative data and wire documents remain under `protocol/`.

The journal owns one bounded background telemetry worker, serialized local writes
and authoritative publication. Model progress only replaces a queued latest value.
Full status snapshots, serialization and disk/provider operations occur outside
the shared status and producer-queue locks. Reliable lifecycle/control/terminal
barriers retain their durability contracts. See [the socket contract](../protocol/socket.md).

Tests live alongside subsystem implementations, in rust/tests, python/tests,
scripts/test_upgrade.py and scripts/test_storage.py. Documentation lives in docs,
module api.md guides, package readmes and normative protocol contracts.


The test-branch simulation facade is owned by Task and reexported at the root as
`simulation`. Model registration lowers to the same uniform execution driver;
Config owns strict run/record declarations, Observation owns bound cadence, and
Task's private adapter materializes only due named observations. Its host state
is an ephemeral observation projection. Numerical libraries and backends are not
Workflow dependencies. See `rust/src/task/simulation/api.md`.
