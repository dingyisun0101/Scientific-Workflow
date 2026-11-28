# Development setup

Use Linux, Rust 1.97+, and Python 3.14+. From the repository root:

```sh
python3.14 -m venv /tmp/workflow-env
/tmp/workflow-env/bin/python -m pip install maturin build numpy threadpoolctl
cargo build --workspace --locked
VIRTUAL_ENV=/tmp/workflow-env /tmp/workflow-env/bin/maturin develop --manifest-path python/native/Cargo.toml --locked
```

If a Conda environment is active, remove CONDA_PREFIX from the maturin command's
environment so it targets the intended venv. Re-run maturin develop after changing
native code; cargo build alone does not refresh the copied Python extension.
Put the venv's bin directory on PATH for system-managed Python task resolution.
Run [the qualification commands](tests.md). The public Cargo release order is macros/protocol, client, core, then
controller/dashboard. Path dependencies have version constraints for packaging.
The native Python bridge and examples use `publish = false`.

After qualification, use `cargo publish --workspace --dry-run --locked` to verify
all public packages, then `cargo publish --workspace --locked` for an authorized
release. Cargo stages workspace dependencies together and uploads in dependency
order. An uncommitted release requires an explicit `--allow-dirty`; inspect package
contents before using it. Publishing the Python companion to PyPI is a separate
release action. The latest qualified dependencies are recorded in
[upstream.md](../upstream.md).
