# Development setup

Use Linux, Rust 1.97+ and Python 3.14+. From the repository root:

```sh
python3.14 -m venv /tmp/workflow-env
/tmp/workflow-env/bin/python -m pip install maturin build numpy threadpoolctl
export PYO3_PYTHON=/tmp/workflow-env/bin/python
cargo build --workspace --features scientific-workflow/full --locked
(cd python && env -u CONDA_PREFIX VIRTUAL_ENV=/tmp/workflow-env /tmp/workflow-env/bin/maturin develop --locked)
```

Run Maturin from `python/` so it reads that pyproject, including the module name
and `python`/`pyo3/extension-module` features. Rebuild after native Rust changes;
Cargo build alone does not refresh an editable extension. Put the selected venv
on PATH for system-managed Python tasks. Select Python 3.14+ explicitly when
running Cargo with the `python` feature; an ambient older interpreter is rejected.

Run [qualification](tests.md) and the [feature checks](../scripts/check_features.py).
The maintained public Cargo packages are `scientific-workflow` and its optional
macro implementation. Publish a changed macro helper first if needed, then core;
0.18 reuses the unchanged 0.2.2 helper. Examples are private. Inspect package
contents and run `cargo publish -p scientific-workflow --dry-run --locked` before
an authorized publication. Use `--allow-dirty` only for an inspected release.
Python wheel/source publication is coordinated separately. The
[retirement plan](crate-retirement-plan.md) governs the old package names.
