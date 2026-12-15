# Scientific Workflow

Scientific Workflow runs configuration-driven scientific studies with linked Rust
models, external programs, Python analysis, verified recordings, and reproducible
retention. Current releases are Rust 0.18.1 and Python 0.7.2. The Rust 0.17 /
Python 0.7 generation is **fully breaking**.
Read [package migration](docs/migration-0.18.md) and
[configuration migration](docs/migration.md) before upgrading an existing application.
One `scientific-workflow` package now contains the runtime, protocol, client, CLI,
dashboard and native Python bridge. Cargo features select capabilities; the
procedural macro remains a separate implementation crate.

Author three files beneath an input-only study folder:

```text
study/wf_configs/
├── study.json       science, task graph, schemas, seeds, artifact roles
├── runtime.json     interface, compute, storage, bounded local workspace
└── parameters.json  constants and sweeps
```

A model-linked application calls `scientific_workflow::run(&Path)`. On this
development branch, prefer deferred `#[simulation]` models with study-owned
`run_until` and `record` declarations; start with the
[model authoring guide](docs/guide/5-scientific-models.md).
The published 0.18.1 release uses registered `ExecutionUnit` implementations;
those remain the advanced path for ensembles and custom coordination. Workflow owns scheduling,
recording, capture, recovery, and storage. Physics in Parallel remains a numerical
library consumed by application models.

```sh
cargo build --workspace --features scientific-workflow/full --locked
workflow check /absolute/study --runner /absolute/model-runner
workflow start /absolute/study --runner /absolute/model-runner
workflow-dashboard /socket/from/returned/handle
workflow wait /socket/from/returned/handle
```

Start returns a UTC run identity and socket after engine readiness. The detached
engine survives terminal or dashboard closure. `--wait` waits for the actual
outcome. Explicit `interface: "headless"` needs no terminal; `"dashboard"` opens a
separate visualizer when launched through the application runner. The dashboard
can be launched and closed independently. All live status and controls use the
versioned socket; every run also commits durable status and event history.

Storage can be a local filesystem, a mounted network filesystem, a writable HTTPS
object service, or native Google Drive. Artifact handles share verified streaming
and bounded local materialization across Rust and Python. Authored folders remain
unchanged. A destination manifest preserves their tree and reproduction closure;
large data can stream without a complete local copy.

Campaigns execute complete studies strictly in series. Each study owns its compute
budget. Compatible successful tasks are reusable individually, including siblings
of a failed task. Sealing verifies captured reproduction inputs and declared
processed products, then journals raw-data removal. Optional scientific replay
uses the captured comparison program and explicit study-owned criteria.

- [Start here](docs/README.md) · [Configuration](docs/guide/4-project-configuration.md)
- [Architecture and module tree](docs/target-architecture.md)
- [Storage](docs/reference/storage.md) · [Socket protocol](protocol/socket.md)
- [Recovery](docs/guide/11-reusing-results.md) · [Sealing](docs/reference/sealing.md)
- [Tests](docs/tests.md) · [Application agent instructions](docs/AGENTS.md)

Supported execution platform: Linux. Rust MSRV: 1.97. Python: 3.14+, with a native
Rust artifact bridge. NumPy conversion additionally needs the `npy` extra.
