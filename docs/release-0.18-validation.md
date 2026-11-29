# Workflow 0.18 qualification — 28 November 2026

This historical 0.18.0 record is superseded by
[0.18.1 qualification](patch-0.18.1-validation.md). Subsequent CI passed the Rust,
Python and engine/storage integration suites, then exposed a frozen global-Python
search-path defect in the full pipeline. The local complete pipeline had used a
venv, whose packages live outside the base standard library. Preserve both the
original qualification evidence and this limitation; do not treat 0.18.0 as the
recommended patch.

This release consolidates runtime, protocol, client, controller, dashboard and the
Python bridge into one feature-selected `scientific-workflow` package. The optional
procedural macro implementation remains separate. Python 0.7.1 keeps its public API.
Study/recording/NPY/receipt/socket format generations remain unchanged.

The engine coalesces task/program progress and allocation telemetry in a bounded
queue serviced by one background worker. Full-state serialization and storage I/O
run outside the shared status and producer-queue locks. Lifecycle and terminal
publication barriers remain durable. Atomic JSON writes are buffered and flushed
before file sync and rename/directory sync.

The targeted regression planned 83 tasks and blocked the storage backend while
16 producers submitted 16,000 progress updates. Producers completed in approximately
0.146 seconds in the final recorded run without waiting for the blocked I/O; control acknowledgement remained
locally durable and status accessible. After release, 120 contiguous events retained
all lifecycle facts and final per-task progress. This is a synthetic journal check,
not a benchmark of the reported DSES scientific trajectories.

Additional checks cover bounded telemetry, latest-value preservation during retry,
local write failure without missing published replay sequences, and hiding terminal
outcomes until authoritative acknowledgement. A condition-lock regression also
checks that the final commit cursor cannot race between a waiter's predicate check
and parking, preventing a lost final wake.

## Qualification results

| Check | Result |
| --- | --- |
| Workspace Rust tests and doctests | 182 passed; two environment-dependent NPY cases run separately |
| NPY handoff and reuse regressions | Both passed with Python 3.14 / NumPy 2.5.5 / threadpoolctl 3.8.0 |
| Focused journal contention, retry and terminal barriers | All five passed; 16,000 callbacks coalesced to 120 contiguous events |
| Feature selections | All nine compiled: none, protocol, client, runtime, macros, CLI, dashboard, full, Python |
| Lightweight normal dependency graphs | Protocol/client/dashboard exclude runtime, storage, numerical, macro and Python dependencies |
| Clippy and rustdoc | Passed with warnings denied |
| Minimum Rust | Rust 1.97.0 checked all workspace targets and features |
| Detached engine/campaign/recovery/reproduction/seal integration | All 16 passed together against fixed binaries (222.358 seconds) |
| TLS object-service storage and fault integration | All four passed (52.743 seconds), including sustained outage/explicit resume and interrupted-seal recovery |
| Installed portable Python wheel | All 49 Python tests passed |
| Independently rebuilt source archive | Built its native wheel; all 49 Python tests passed |
| Python distribution metadata | Wheel and source archive passed Twine checks |
| Complete registered scientific pipeline | Expected iterations 0–5 and values 7–12; input unchanged; nine raw keys sealed; processed summary verified after workspace removal |
| Documentation, strict fixture JSON and formatting | Passed |

Python qualification uses the final installed native extension, not source-only
imports. The wheel targets Linux x86_64, Python 3.14's stable ABI and glibc 2.28+.
The source archive independently includes the consolidated Rust crate and macro
helper, and builds without the removed native/package directories.

These checks establish local correctness and the synthetic contention regression.
They do not establish throughput for the user's DSES campaign. Provider fault
checks use a local TLS object-service emulator and the native Drive API emulator;
no live Google Drive account, production HTTPS service or mounted-network
durability was qualified. No downstream scientific checkout or active campaign
was changed by this release.

The [compact validation record](release-0.18-validation.json) retains counts,
environment versions and preservation assertions. All build/check operations
finished before the final engine suites, so capture observed fixed runner bytes.
The selected scientific Python environment was isolated from release-build tools.
Earlier qualification runs established the same contracts; final results above
include the last condition-lock fix.

## Publication

[Rust 0.18.0](https://crates.io/crates/scientific-workflow/0.18.0) is published from
source commit `69585e58eaea239009f4781e587b164443c71b14`. The registry checksum
and an independently downloaded archive match the prepared Cargo bytes. The
[v0.18.0 GitHub release](https://github.com/dingyisun0101/Scientific-Workflow/releases/tag/v0.18.0)
points at that source commit and contains the exact Rust archive, Python 0.7.1
wheel/source assets, release manifest and checksums. Every uploaded archive and
the manifest passed an independent download/checksum verification. The final
Python archives also passed their installed-wheel and source-build test suites.
PyPI upload still requires its publishing credential; no PyPI publication is claimed here.
The unchanged macro helper 0.2.2 is reused. No old package was yanked or deleted;
see the [separate retirement plan](crate-retirement-plan.md).

Exact release assets and compact evidence are retained under
`target/release-prepared/0.18.0/`. Generated build output and disposable test
data were removed after publication. Previously retained release archives remain.
