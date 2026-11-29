# Workflow 0.18.1 qualification — 28 November 2026

This patch retains the unified Cargo features and asynchronous journal from 0.18.0.
It fixes frozen Python search paths for global-prefix installations. Python 0.7.2
is the coordinated native companion; public APIs and scientific formats are unchanged.

The original release CI passed Rust, Python and all 20 engine/storage integration
cases, then failed the complete scientific pipeline: its site-packages directory
was inside the standard library. Capture copied that directory but omitted the
corresponding search-path entry. Since frozen Python uses `-S`, it could not import
the companion. Venv-backed qualification did not cover this layout. Nested entries
are now explicitly rebased to their frozen location without copying files twice.
The prerequisite error also reports the correct stable companion range, 0.7.

The new complete regression builds a disposable prefix with nested site-packages,
runs the registered four-phase pipeline, verifies exact iterations 0–5 and values
7–12, checks authored input immutability, seals nine raw keys and verifies the
processed summary after removing both workspace and selected interpreter. It runs
in CI and complements the existing venv NPY regressions.

Rebuild the linked runner and recapture its environment in a new run. Existing
captures retain their original software and search-path declarations. Ordinary
receipt compatibility rules still govern reuse; do not edit captured environments.

## Qualification

| Check | Result |
| --- | --- |
| Workspace Rust tests and doctests | 182 passed |
| Venv NPY handoff and reuse | Both separately enabled cases passed; 184 Rust tests/doctests total |
| Journal contention and durability | All five passed; 16,000 callbacks from 16 producers with blocked remote I/O completed in 0.172 seconds and retained 120 contiguous events |
| Cargo features | All nine selections and lightweight normal dependency graphs passed |
| Clippy / rustdoc / Rust minimum | Warnings denied; Rust 1.97.0 checked all targets/features |
| Portable Python wheel | All 49 tests passed |
| Independent Python source-archive wheel | All 49 tests passed |
| Engine/campaign/recovery/reproduction/seal integration | All 16 passed together in 228.989 seconds |
| TLS object-service fault integration | All four passed in 54.912 seconds |
| Complete nested-package regression | Exact six observations, unchanged input, nine raw keys sealed, processed readback after workspace/interpreter removal |
| Standalone Cargo package | Clean-source all-feature publication dry run passed |
| Distribution metadata, documentation and formatting | Passed |

The [compact record](patch-0.18.1-validation.json) retains counts and environment
details. The [source CI run](https://github.com/dingyisun0101/Scientific-Workflow/actions/runs/46217826290) passed every stage, including the new complete prefix-layout regression and final installed-wheel checks. This evidence uses local
TLS and native Drive API emulators, not live provider accounts; it does not measure
the user's scientific campaign throughput or mounted-network durability. No
downstream scientific checkout or active campaign was changed.

## Publication

[Rust 0.18.1](https://crates.io/crates/scientific-workflow/0.18.1) is published from
clean release commit `7c4e9204c564b2c4695026a8f0d89253dd8effcd`. It adds only
qualification documentation and agent guidance to the CI-tested source. The
registry checksum and independently downloaded archive match the prepared bytes;
the registry's normal dependencies include no retired Workflow packages.
The [v0.18.1 release](https://github.com/dingyisun0101/Scientific-Workflow/releases/tag/v0.18.1)
contains the exact Rust archive, Python 0.7.2 portable wheel/source archive,
release manifest and checksums. All downloaded archives and the manifest passed
checksum verification; the tag points at that release commit. The final Python
archive bytes passed their installed-wheel and independent-source-build suites.
PyPI upload remains pending its publishing credential.
The macro helper remains 0.2.2. No old package is yanked or deleted; the
[retirement plan](crate-retirement-plan.md) remains a separate proposed operation.
Exact release archives and compact evidence remain in
`target/release-prepared/0.18.1/`; generated build and test data were removed after
publication. Earlier release archives remain preserved.
