# Workflow 0.18 package and journal migration

Rust 0.18.1 contains the runtime, wire protocol, socket client, controller,
dashboard and native Python bridge in the `scientific-workflow` package. Only
`scientific-workflow-macros` remains a separate implementation crate, as required
for Rust procedural attributes. The attribute syntax remains unchanged.

The study/campaign schemas, recording formats, NPY formats, task receipts and
socket wire generation remain unchanged from 0.17. Existing configuration does
not need relabeling. This release changes Cargo dependencies and Rust client
imports, and removes synchronous per-progress persistence from model stepping.

Use patch 0.18.1 or newer. It also preserves frozen Python search entries nested
inside the standard library, covering global-prefix installations as well as
venvs. The [patch qualification](patch-0.18.1-validation.md) records the regression
found by the original release CI; no authored layout change is needed for the fix.

## Cargo selection in the published 0.18 release

For the current development checkout use the [schema 3 feature matrix](workload-architecture.md).

| Consumer | Dependency features | Public import or binary |
| --- | --- | --- |
| Model-linked runner | defaults (`runtime`, `macros`) | `scientific_workflow::run`, `prelude`, `execution_unit` |
| Runtime without attribute registration | defaults disabled, `runtime` | Execution/artifact/configuration APIs |
| Socket wire types only | defaults disabled, `protocol` | `scientific_workflow::protocol` |
| Lightweight controller SDK | defaults disabled, `client` | `scientific_workflow::client::RunClient` or root `RunClient` |
| Terminal viewer only | defaults disabled, `dashboard` | `workflow-dashboard` binary |
| Controller | `cli` | `workflow` binary |
| Complete Rust tooling | `full` | Runtime, registration, controller and dashboard |
| Native Python companion build | `python` | Internal PyO3 module; Maturin also selects `pyo3/extension-module` |

Scientific applications normally use:

```toml
[dependencies]
scientific-workflow = "0.18.1"
```

A client that does not need the engine uses:

```toml
[dependencies]
scientific-workflow = { version = "0.18.1", default-features = false, features = ["client"] }
```

`--force` replaces binaries installed under the former CLI/dashboard package names.
Do not remove their registry archives to resolve an installed-binary name conflict.

Client/protocol builds exclude the engine, Rayon, HTTP/storage adapters, attribute
macros and Python. Dashboard-only builds additionally include Crossterm. Features
are additive; explicitly disable defaults for a lightweight client or viewer.

Remove direct dependencies on `scientific-workflow-client` and
`scientific-workflow-protocol`. Replace their Rust imports with
`scientific_workflow::client` and `scientific_workflow::protocol`. Do not keep the
old family packages alongside the new crate to satisfy stale lockfile entries.
Update library layers together so public Workflow types come from one 0.18
instance. Then update the lockfile, inspect `cargo tree`, and rebuild the linked
scientific runner; updating an independently installed controller cannot replace
an engine already captured in an existing run.

```sh
cargo install scientific-workflow --version 0.18.1 --features cli,dashboard --bins --locked --force
# Viewer-only installation:
cargo install scientific-workflow --version 0.18.1 --no-default-features --features dashboard --bin workflow-dashboard --locked
# Source checkout, including registered examples:
cargo build --workspace --features scientific-workflow/full --locked
```

## Python

Python 0.7.2 keeps the 0.7 public API and builds its extension through this same
Cargo package. There is no `python/native` Rust crate. Install the coordinated
companion and rebuild native/editable installations after a Rust change. In a
source checkout, run Maturin from `python/` so it reads that directory's pyproject
and selects the `python` feature and extension-module linkage. The scientific
NumPy dependencies and bounded artifact materialization contracts are unchanged.

## Journal and existing runs

Progress, program-stage progress and thread allocations are latest-value telemetry,
coalesced by one background worker at a 250 ms healthy-storage cadence. The pending
queue is bounded by 512 entries and 2 MiB of payload/key bytes plus map overhead.
Superseded/oversized telemetry has no replay sequence. Lifecycle events and logs
remain reliable, controls acknowledge local durability, and successful completion
still requires authoritative persistence. Full snapshots and disk/provider writes
are outside the shared status and producer-queue locks.

Stop an old slow campaign cooperatively before relaunching. Preserve committed
outputs and receipts; reuse only those that satisfy the ordinary compatibility
checks. Active unfinished tasks restart unless the scientific application provides
its separate checkpoint-continuation API. Capture the rebuilt 0.18 runner in the
new run. Every campaign member runner must be rebuilt and recaptured, as well
as its parent controller; an old captured member retains its old journal.
Do not modify a captured old binary or relabel its version/receipts.

See [qualification](patch-0.18.1-validation.md), the [socket contract](../protocol/socket.md),
and the [old-crate retirement plan](crate-retirement-plan.md).
