# scientific-workflow 0.8.0

Python 3.14+ companion for verified recordings, portable artifacts, captured task
context, socket clients, and NumPy conversion. The package builds its native
bridge from the main Rust crate's `python` feature with Maturin 1.16+; install `.[npy]` for NumPy 2.5.5+ and threadpoolctl 3.8+
conversion support. Use version 0.8 with Workflow 0.20 for study schema 3,
v4 task receipts and verified calculation results.

Install the wheel from the [v0.20.0 release](https://github.com/dingyisun0101/Scientific-Workflow/releases/tag/v0.20.0)
using `python3.14 -m pip install './downloaded-wheel.whl[npy]'` with its
actual filename. To build from the release checkout, use Rust 1.97+ and
`python3.14 -m pip install './python[npy]'`.

```python
from scientific_workflow import TaskContext, RunClient, open_run
context = TaskContext.from_env()  # within a Workflow-launched task
settings = context.parameters("analysis")
```

Use context.dependencies for typed prerequisites and context.input(name) for
captured named data. RecordingReader accepts a local directory or ArtifactSet.
open_run(storage, run_id) and Artifact.chunks() share Rust backend verification;
consume through EOF. Keep materialization leases alive through every local mmap
consumer and use an explicit byte limit. RunClient talks only to the engine socket.

Python `project` imports were removed in this breaking generation; use `context`
or TaskContext. Required study inputs now include runtime.json. See
[the migration](https://github.com/dingyisun0101/Scientific-Workflow/blob/v0.20.0/docs/migration.md)
and [Python API](src/scientific_workflow/api.md). Source-only imports do not replace
installing the native extension.
