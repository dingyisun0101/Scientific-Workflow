# Scientific Workflow

Scientific Workflow runs configuration-driven scientific studies with linked Rust
models, external programs, Python analysis, verified recordings, and reproducible
retention. Rust 0.22.0 and Python 0.8.0 use **study schema 3** and version 4
task receipts. Read the [migration guide](docs/migration.md) before upgrading.
One `scientific-workflow` package now contains the runtime, protocol, client, CLI,
dashboard and native Python bridge. Cargo features select capabilities; the
procedural macro remains a separate implementation crate.

For self-contained experiments, [render a project](docs/guide/10-running-and-monitoring.md#linked-projects)
with a named profile. Inspect per-study counts, run through the linked binary
and export verified results with the same CLI. The [physics examples](https://github.com/dingyisun0101/numerical-methods-for-physics)
show the full path from a model to a report.

Author three files beneath an input-only study folder:

```text
study/wf_configs/
├── study.json       science, task graph, schemas, seeds, artifact roles
├── runtime.json     interface, compute, storage, bounded local workspace
└── parameters.json  constants and sweeps
```

This checkout implements **study schema 3**. Register a `Calculation` for a
result or a `Simulation` for an evolving model. Native support is enabled by
default. Add the Cargo feature `staged-suite` for staged programs. The
[oscillator example](examples/oscillator/README.md) runs the same study with
either adapter or both together. See [workload architecture](docs/workload-architecture.md)
for the Cargo feature matrix and [migration](docs/migration.md) for the breaking changes.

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

## Study precision

Set `"precision": "f32"` or `"precision": "f64"` at the root of
`wf_configs/study.json`. The default is `f64`. The staged adapter supplies
the selected representation through `Executor::manifest()`. Use
`specialize!` once as the simulation is prepared. Placement and memory
limits cannot change the choice. Native code can read
`InitializationContext::precision()`. Verify that the algorithm supports
the selected width before running it. The native-only oscillator requires
binary64. The staged oscillator supports both widths.
