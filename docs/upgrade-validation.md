# Upgrade qualification — 28 November 2026

Release qualification: Rust core 0.17.0, macros 0.2.2, and first releases of
protocol/client/controller/dashboard 0.1.0. Python 0.7.0 is the coordinated source
companion; PyPI publication is outside this release. The complete qualification
was rerun after the [latest dependency refresh](../upstream.md). Tests used Linux,
Rust 1.98.1 and Python 3.14.4. Rust 1.97.0 separately checked every workspace
target and feature, confirming the advertised minimum; CI pins it.

| Check | Result |
| --- | --- |
| Rust workspace, all features, tests and doctests | 177 passed; 2 coordinated NPY cases intentionally separate |
| Declared Rust minimum (1.97.0), all workspace targets/features | Passed |
| Coordinated NPY cases | 2 passed with the selected Python environment |
| Python reader/converter/context regression | 49 passed |
| Installed wheel built from the source distribution | Same 49 Python cases passed in a separate import location |
| Upgrade integration | 16 passed; 241 seconds |
| Portable comparison interpreter | Passed again in a separate minimal Python environment; no machine-specific test path |
| Local TLS object-service qualification | 4 passed; 82 seconds |
| Native Drive API emulator | Passed within the Rust suite |
| Captured scientific dependency pipeline | All 4 tasks completed; verified iterations 0–5 and values 7–12 |
| Formatting, Clippy with warnings denied, rustdoc with warnings denied | Passed |
| Documentation paths, API guide sections, strict example JSON and coordinated versions | Passed |
| Source distribution and release wheel | Built successfully; native binary excluded from source archive |
| All 6 public Cargo packages | Full workspace publish dry run passed; every archive built independently |
| Public package inventories | Inspected license files, safe paths and registry-only dependency manifests; --allow-dirty records this uncommitted release |
| Python source/wheel inventories | Native source and licenses present; no compiled binary in sdist; ABI extension and type marker present in wheel |
| Whitespace/diff checks | Passed |

Integration covers immutable inputs and captured code, explicit schema/layout
rejection, discoverable capture failure, detached engine/launcher/dashboard
lifetimes, terminal restoration, engine-loss grandchild cleanup, socket controls,
serial study budgets, timeout rejection both before recording initialization and
after recording begins, campaign-wide pre-execution capture, campaign/member sealing,
failed-sibling and chained run-locator recovery after workspace deletion, registry
rebuild, actual-content assertions, shared raw references, consumer/materialization
leases, processed corruption, captured successful reproduction and failed
scientific comparison preserving raw data.

The refreshed native bridge uses PyO3 0.30.1 and Python 3.14's stable ABI. Python
validation uses Maturin 1.16.0, NumPy 2.5.5 and threadpoolctl 3.8.0. Both editable
and source-built wheel imports passed the same 49 cases. Package/private source
bridge boundaries, version metadata and updated CI actions were checked together.

Remote tests cover capability rejection, retry/readback, data exceeding local
workspace capacity, sustained outage safety pause with explicit resumption, and
interrupted provider deletion followed by seal resumption. Drive tests exercise
OAuth refresh/cache, native generated IDs, staged publication, resumable chunks,
lost acknowledgement and offset query, read/list/delete and create collision.

Provider qualification used local API emulators, not a live Google account or
production HTTPS service. Native Google account permissions/quotas and mounted
network filesystem durability remain deployment-specific checks. Linux is the
qualified execution platform. Full replay currently uses the documented 8 GiB
software materialization bound and 300-second comparison timeout. Historical ETA
fitting and remote web dashboards remain future work.

Reproduce the checks using [tests.md](tests.md). Migrate applications using
[migration.md](migration.md); application agents follow [AGENTS.md](AGENTS.md).

## Publication status

All six public Rust crates were published to crates.io on 2026-11-28. The initial
authentication failure was resolved by refreshing the local Cargo credential;
the successful workspace publish verified each archive and uploaded in dependency
order. Public registry metadata and separately downloaded archives were checked:
all six SHA-256 checksums exactly matched the tested, prepared packages.

| Published crate | Version |
| --- | --- |
| [scientific-workflow-macros](https://crates.io/crates/scientific-workflow-macros/0.2.2) | 0.2.2 |
| [scientific-workflow-protocol](https://crates.io/crates/scientific-workflow-protocol/0.1.0) | 0.1.0 |
| [scientific-workflow-client](https://crates.io/crates/scientific-workflow-client/0.1.0) | 0.1.0 |
| [scientific-workflow](https://crates.io/crates/scientific-workflow/0.17.0) | 0.17.0 |
| [scientific-workflow-cli](https://crates.io/crates/scientific-workflow-cli/0.1.0) | 0.1.0 |
| [scientific-workflow-dashboard](https://crates.io/crates/scientific-workflow-dashboard/0.1.0) | 0.1.0 |

The source companion remains Python 0.7.0; no PyPI publication was requested.
The source and migration documentation are committed with the qualified 0.17
release as part of the downstream migration-readiness pass. The ignored
`target/release-prepared/0.17.0/` directory retains all six exact archives,
SHA256SUMS, a machine-readable release manifest and the successful publish log.
