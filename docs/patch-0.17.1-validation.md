# Rust 0.17.1 qualification — 28 November 2026

This core patch pins the development-only PiP integration fixture to the published
4.2.0-alpha release and coordinates version metadata and documentation. Runtime
implementation, public APIs, recording formats, Python 0.7.0, and the support crate
versions are unchanged. The [0.17.0 qualification](upgrade-validation.md) records
the preceding generation release and its Python distribution checks.

PiP was published before updating the dependency. Its separately downloaded
registry archive matched the upload archive, tagged source commit
`9108e4af6d1eae5f574e8ef6dcd98f3716cc5f2e`, and README. SHA-256:
`2ce8ea11d32ddc4589012be714caaa9f03dc88f92db45297b2bc1dd32dc50508`.
The Workflow lockfile uses that exact registry checksum without a path override.

Checks used Linux, Rust 1.98.1, Python 3.14.4, NumPy 2.5.5, and threadpoolctl
3.8.0. The native companion was rebuilt from this checkout before Python tests.

| Check | Result |
| --- | --- |
| Rust workspace tests and doctests, all features | 177 passed; 2 coordinated NPY cases run separately |
| Coordinated NPY cases | 2 passed |
| Python reader/converter/context regression | 49 passed |
| Upgrade integration | 15 cases passed together; captured reproduction passed separately in 36 seconds |
| Local TLS object-service qualification | 4 passed; 78 seconds |
| Rust 1.97.0 minimum, all workspace targets/features | Passed |
| Formatting, Clippy with warnings denied, rustdoc with warnings denied | Passed |
| Six public Cargo packages | Workspace publication dry run passed; each archive built independently |
| Core/protocol/client package inventories | Safe paths, licenses, and registry-only dependency manifests verified |
| Core package contents | README matched source; PiP development dependency was exactly 4.2.0-alpha |
| Documentation links, API sections, strict example JSON, coordinated versions, and whitespace | Passed |

The first concurrent Rust run failed the existing scheduler test's assertion that
three child shells overlap within a 250 ms window. The admission-spacing checks
passed. The failed test passed in isolation, and the entire workspace passed with
`-- --test-threads=1` after compiler jobs finished. No timing assertion, tolerance,
or runtime implementation was changed to obtain that result.

The full integration run hit its 90-second command limit while reproducing the
563 MiB build environment. An initial minimal environment with an inherited
`PYTHONPATH` failed during declaration loading. The same unmodified reproduction
case passed using a standard pip-populated 13 MiB Python 3.14 venv with no inherited
`PYTHONPATH`. This split qualification covers all 16 integration cases; it does not
establish that a large build environment can be replayed within the test's limit.
The isolated reproduction command was:

```sh
python3.14 -m venv /tmp/workflow-comparison-env
env -u PYTHONPATH /tmp/workflow-comparison-env/bin/python - <<'PY'
from pathlib import Path
import sys, unittest
root = Path.cwd()
sys.path[:0] = [str(root / 'python/src'), str(root / 'scripts')]
import test_upgrade
suite = unittest.defaultTestLoader.loadTestsFromName(
    'UpgradeTests.test_explicit_full_reproduction_uses_captured_comparison_criteria',
    test_upgrade,
)
result = unittest.TextTestRunner(verbosity=2).run(suite)
raise SystemExit(not result.wasSuccessful())
PY
```

Integration fixtures use isolated temporary input, storage, and workspace roots.
Remote-provider qualification uses local TLS and Drive API emulators; it does not
establish live account access, production quotas, or network-filesystem durability.
The Python companion retains the existing verified
[0.7.0 distribution assets](https://github.com/dingyisun0101/Scientific-Workflow/releases/tag/v0.17.0).

See [tests.md](tests.md) for commands and [upstream.md](../upstream.md) for the
dependency inventory.
