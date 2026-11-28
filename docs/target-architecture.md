# Scientific Workflow architecture and module tree

Implemented fully breaking generation: Rust 0.17.1 / Python 0.7.0. A module owns a
domain, private submodules divide its implementation, and a source unit is a file.
Scientific ExecutionUnit is a separate application-owned model contract. Small
client/protocol/UI packages currently keep their cohesive implementation in one
source unit; split those privately as they grow without adding public boundaries.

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
Client/protocol are independent of core; dashboard has no storage credentials.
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

Actual implementation units:

```text
rust/src/
    artifact/access.rs
    artifact/lease.rs
    artifact/reference.rs
  artifact.rs
  campaign.rs
  composition.rs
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
    config/specification.rs
    config/store.rs
      config/tests/config_workflow.rs
    config/verification.rs
  config.rs
    engine/bootstrap.rs
    engine/campaign.rs
    engine/journal.rs
    engine/launch.rs
    engine/reproduction.rs
    engine/server.rs
  engine.rs
  error.rs
  lib.rs
    observation/encoding.rs
    observation/error.rs
    observation/plan.rs
    observation/session.rs
    observation/stream.rs
      observation/tests/observation_workflow.rs
  observation.rs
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
  prelude.rs
    provenance/capture.rs
    provenance/environment.rs
    provenance/recovery.rs
    provenance/software.rs
  provenance.rs
  registry.rs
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
  seal.rs
    state/error.rs
    state/schema.rs
    state/series.rs
    state/state.rs
    state/time.rs
    state/value.rs
  state.rs
    storage/backend.rs
    storage/filesystem.rs
      storage/gdrive/tests.rs
    storage/gdrive.rs
    storage/https.rs
    storage/pins.rs
    storage/transfer.rs
  storage.rs
    study/compilation.rs
    study/error.rs
    study/plan.rs
      study/tests/study_workflow.rs
  study.rs
    task/catalog.rs
    task/context.rs
    task/definition.rs
    task/dependencies.rs
    task/execution.rs
    task/project.rs
      task/tests/task_workflow.rs
    task/unit.rs
  task.rs
  test_support.rs
    workspace/capture_budget.rs
    workspace/cleanup.rs
    workspace/process_guard.rs
  workspace.rs
protocol/src/
  lib.rs
client/src/
  lib.rs
cli/src/
  main.rs
dashboard/src/
  main.rs
python/native/src/
  lib.rs
python/src/scientific_workflow/
  __init__.py
  _control.py
  _json.py
  _snapshots.py
  artifacts.py
  client.py
  context.py
  dependencies.py
  errors.py
    npy/__init__.py
    npy/__main__.py
    npy/cli.py
    npy/format.py
    npy/planning.py
    npy/progress.py
    npy/workflow.py
    npy/writing.py
  reader.py
  reporting.py
  state.py
```

Tests live alongside subsystem implementations, in rust/tests, python/tests,
scripts/test_upgrade.py and scripts/test_storage.py. Documentation lives in docs,
module api.md guides, package readmes and normative protocol contracts. The source
tree replaces the earlier proposed filename inventory; ownership and dependency
contracts remain the reviewed design.
