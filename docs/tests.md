# Qualification

For the schema 3 upgrade, follow the [workload architecture and migration contract](workload-architecture.md).

See [the 0.18.1 qualification](patch-0.18.1-validation.md),
[the original 0.18 qualification](release-0.18-validation.md),
[the 0.17.1 patch record](patch-0.17.1-validation.md) and
[the generation upgrade record](upgrade-validation.md) for observed results
and the limits of provider qualification.

## Member completion patch

Workflow 0.20.1 adds checks for unequal targets, a member complete at
initialization, early scientific stops, nested terminal metadata and
invalid or changing targets. Run the same pair with default features and
with `--features staged-suite`. The 0.20.0 hosted run timed out in the
full reproduction fixture after 90 seconds. Only that replay gets a 300 s
limit. The release CI omits debug sections in captured executables.
The [0.20.1 run](https://github.com/dingyisun0101/Scientific-Workflow/actions/runs/51664450385)
passed all steps. See [the registry consumer results](downstream-readiness.md#release-evidence).

## Precision at study preparation

For 0.22.1 the oscillator used named state and study projections. Native,
staged and mixed builds agreed exactly on initialization, seeds and all
14 measurements at binary64. Staged and mixed builds also agreed at binary32.
The staged runs reported 20 confirmed CPU steps. All-feature workspace tests,
Clippy, rustdoc, the feature matrix and documentation checks passed.

For 0.22.0, the linked mixed oscillator ran with identical inputs, seed and
initial state in two studies differing only in precision. Both completed 20 CPU
steps. The archived final positions were −0.8395143747329712 in binary32 and
−0.8395142717921001 in binary64. The recording reader verified precision on
the calculation and simulation, placement, iteration schedule and step count.
The Config tests reject unknown widths and the reuse tests distinguish binary32
from binary64. The staged adapter rejects a conflicting program before launch.

The 0.22.0 workspace passed all-feature tests and Clippy, the two opt-in NPY
tests, the feature matrix, rustdoc and link checks. The Python companion passed
50 tests, the upgrade suite passed 17 cases and the local storage emulator
passed four fault and readback cases. The nested site-packages pipeline
retained its processed output after removal of the isolated workspace and
interpreter. These tests did not use a live cloud account.

## Project launch and export

The 0.21.0 checks cover the template renderer, campaign member scopes,
cooperative progress, device probes and execution reporting. Run
`python scripts/check_features.py` and the workspace tests with features
`scientific-workflow/full,scientific-workflow/staged-suite`. After building
the workspace binaries, run `scripts/test_upgrade.py` with the installed
0.8.0 companion for the linked project and archive export regression.

## Workload upgrade

These results cover Workflow 0.20.0 and the staged-compute 0.3.1 resource
guard described in the [architecture](workload-architecture.md).
They apply to the [12 design decisions](workload-refactor.md).

| Check | Observed result |
| --- | --- |
| Feature selection | All 13 builds in `scripts/check_features.py` passed. Generic and native builds excluded staged-compute. Protocol, client and dashboard builds kept their lightweight dependency graphs. |
| Workflow Rust | 100 focused library tests passed with both adapters. Five relevant tests also passed with only the staged adapter. Eight public API tests and three doctests passed. |
| Python | 22 reader and utility tests passed against the rebuilt companion on Python 3.14. |
| Staged compute | Two resource guard tests passed without parallel support. Eight guard, placement and portability tests passed with parallel support. |
| Static checks | Formatting, workspace Clippy across all targets and features, rustdoc with warnings denied and documentation checks passed. |

The [oscillator](../examples/oscillator/README.md) completed preflight and local
execution in native, staged-only and mixed builds. The [Python comparison](../examples/oscillator/verify.py)
found identical seeds, initial state, eight position samples and six energy
samples. Both staged evolutions recorded 20 confirmed steps on one CPU worker.
The committed artifacts matched their recorded byte lengths and hashes.

Focused tests covered typed calculation handoff and reuse, stalled calculations,
failed publication, independent ensemble stops, grouped observations, empty
events and corrupt streams. A retained plan held its admission until the last
owner dropped. A detached checkpoint resumed under a fresh grant and rejected
an incompatible schema. A failed host batch retained 11 confirmed steps. A
mock device failure prevented observation and checkpointing of invalid state.

These cases exercise requirements drawn from downstream projects. The projects
themselves were neither migrated nor run. Full campaign and provider tests,
physical GPU runs, performance measurements and stress tests remain separate
qualification work.

The release builds use Rust 1.97 and registry dependencies. Python stages require
the 0.8 companion. The prerequisite check accepts stable 0.8 patch versions and
rejects 0.7, prereleases and local version suffixes.

## Full qualification procedure

Use Linux, Rust 1.97+ and Python 3.14+ with a freshly built native companion and
numpy/threadpoolctl installed. Socket/provider/PTY tests need local networking and
process creation; restricted sandboxes may require approved execution outside them.
Every integration fixture uses isolated temporary input/storage/workspace roots.
The full-reproduction case captures the selected interpreter's search paths.
Use a small standard Python environment and avoid inherited `PYTHONPATH`; a large
build environment can exceed its command timeout. The patch record includes the
isolated qualification command.
Finish Cargo builds before running independent-engine integration. Capture verifies
runner bytes; rebuilding a binary while a test captures it correctly rejects that
launch as an input change. Keep source-archive builds in a separate target directory.

```sh
export PYO3_PYTHON=/absolute/python3.14
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
cargo test --workspace --all-features --locked
cargo test -p scientific-workflow --lib --locked -- --ignored
RUSTDOCFLAGS='-D warnings' cargo doc --workspace --all-features --no-deps --locked
python -m unittest discover -s python/tests -v
python scripts/test_upgrade.py
python scripts/test_storage.py
python scripts/test_pipeline.py
python scripts/check_docs.py
python scripts/check_features.py
python -m build python
```

Build/install the native extension again after Rust changes. Run the ignored NPY
handoff tests with the selected Python environment on PATH. Validate the installed
wheel separately from editable imports, and inspect main/macro package
contents with cargo package --list before any release. Verify the maintained main package with `cargo publish -p scientific-workflow --dry-run --locked` (and
`--allow-dirty` only for an inspected uncommitted release). This verifies its independent package build before upload. The unchanged macro helper
is already published.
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

The feature matrix compiles no features, protocol, client, runtime, macros, CLI,
dashboard, full Rust tools and Python. It inspects normal dependency graphs to
prove client/protocol/dashboard builds exclude engine/storage/numerical/Python
dependencies. Journal regressions cover 83 task facts, 16 concurrent producers,
blocked remote I/O, responsive controls, bounded coalescing, local write retry,
contiguous replay and terminal durability. Record synthetic timing separately from
scientific campaign throughput.

The complete pipeline regression assembles an isolated Python prefix with
site-packages inside its standard library. It verifies these nested search paths
survive capture under `-S`, then checks exact numerical outputs, standard sealing,
unchanged authored inputs and processed readback after removing both workspace
and selected interpreter. This complements the ordinary venv-backed NPY cases.
