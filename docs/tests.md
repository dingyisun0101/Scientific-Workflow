# Qualification

See [the 0.17.1 patch record](patch-0.17.1-validation.md) and
[the generation upgrade record](upgrade-validation.md) for observed results
and the limits of provider qualification.

Use Linux, Rust 1.97+ and Python 3.14+ with a freshly built native companion and
numpy/threadpoolctl installed. Socket/provider/PTY tests need local networking and
process creation; restricted sandboxes may require approved execution outside them.
Every integration fixture uses isolated temporary input/storage/workspace roots.
The full-reproduction case captures the selected interpreter's search paths.
Use a small standard Python environment and avoid inherited `PYTHONPATH`; a large
build environment can exceed its command timeout. The patch record includes the
isolated qualification command.

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
cargo test --workspace --all-features --locked
cargo test -p scientific-workflow --lib --locked -- --ignored
RUSTDOCFLAGS='-D warnings' cargo doc --workspace --all-features --no-deps --locked
python -m unittest discover -s python/tests -v
python scripts/test_upgrade.py
python scripts/test_storage.py
python scripts/check_docs.py
python -m build python
```

Build/install the native extension again after Rust changes. Run the ignored NPY
handoff tests with the selected Python environment on PATH. Validate the installed
wheel separately from editable imports, and inspect core/protocol/client package
contents with cargo package --list before any release. Verify all six public
packages together with `cargo publish --workspace --dry-run --locked` (and
`--allow-dirty` only for an inspected uncommitted release). This stages new local
crate dependencies and builds each package independently before any upload.
Check the declared Rust minimum with
`cargo +1.97.0 check --workspace --all-targets --all-features --locked`.
The exact latest dependencies used for this release are in
[upstream.md](../upstream.md).

Rust tests cover scientific state/observation regressions, task registration,
parameter/dependency compilation, queues, recording integrity, concurrency,
cooperative control, sibling reuse, deterministic seed scopes and protocol frames.
The native Drive emulator covers OAuth exchange/cache, stable IDs, staged key
publication, 8 MiB resumable upload, lost acknowledgement/offset recovery,
read/list/delete and collision rejection. It does not establish live account access.

Upgrade integration tests cover effect-free check/old-layout rejection, captured
execution/input immutability, detached lifecycle, socket controls, serial campaigns,
registry reconstruction, failed-sibling/run-locator reuse, retained artifacts,
corrupt processed rejection, shared content/consumer exclusion and captured full
scientific reproduction. TLS object-service tests cover capability rejection,
transfer faults/backpressure, sustained outage/explicit resume, interrupted seal retry, native remote readback and outputs larger than the
local workspace. PTY checks verify independent UI detach and terminal restoration.

Qualify live provider credentials/quotas and mounted-network durability in the
deployment environment. CI does not need private accounts. Historical ETA fitting,
remote web dashboards and distributed execution are outside this generation.
