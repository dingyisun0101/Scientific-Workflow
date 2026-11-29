# scientific-workflow 0.7.1

Python 3.14+ companion for verified recordings, portable artifacts, captured task
context, socket clients, and NumPy conversion. The package builds its native
bridge from the main Rust crate's `python` feature with Maturin 1.16+; install `.[npy]` for NumPy 2.5.5+ and threadpoolctl 3.8+
conversion support. Version 0.7.1 is coordinated with Rust 0.18. Download the wheel
from the [v0.18.0 release assets](https://github.com/dingyisun0101/Scientific-Workflow/releases/tag/v0.18.0)
and install it as shown below. The Linux x86_64 wheel
uses Python 3.14's stable ABI and requires glibc 2.28+. Source installation needs
Rust 1.97+; from a repository checkout use `python -m pip install './python[npy]'`.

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
[the migration](https://github.com/dingyisun0101/Scientific-Workflow/blob/main/docs/migration.md)
and [Python API](src/scientific_workflow/api.md). Source-only imports do not replace
installing the native extension.

The tested Python 0.7.1 wheel and source archive are also available in the
[v0.18.0 release assets](https://github.com/dingyisun0101/Scientific-Workflow/releases/tag/v0.18.0),
with SHA256SUMS. While PyPI upload awaits its publishing credential, install the
downloaded wheel with `python -m pip install 'scientific_workflow-0.7.1-cp314-abi3-manylinux_2_28_x86_64.whl[npy]'`.

Python 0.7.1 preserves the 0.7 API. The former separate native Cargo package is
removed; source builds use the consolidated crate in `../rust`.
