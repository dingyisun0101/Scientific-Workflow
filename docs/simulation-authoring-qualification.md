# Simulation authoring qualification — 2026-11-30

The authorized ergonomic refactor adds deferred Simulation registration and strict
study-owned run/record declarations. Task owns the generic adapter, Config owns
parsing, Observation owns cadence/encoding, and State owns typed measurement
handoff. Numerical backends are not Workflow dependencies. The application keeps
an independently usable numerical model and implements only its integration
contract; no handwritten ExecutionUnit or authoritative host state mirror is
required for this path.

The arithmetic CPU consumer demonstrates `define`, `start`,
`advance_to_iteration`, and typed `observe`. Its Workflow declaration uses
`simulation`, `run_until`, and `record`; initial values and precision live in
parameters. Direct observations return typed results. Integration moves them into
Measurement without cloning their numerical allocation or constructing JSON trees.
A unit check verifies allocation identity and fixed type rejection after clearing.

Validation completed with Rust 1.97.0 and Python 3.14:

- Workspace all-feature Rust tests: 187 passed, two existing tests remain ignored.
- Python readers/converters/utilities: 49 passed against a freshly built 0.7.2
  native wheel from this source, installed only in a disposable environment.
- Independent-engine/campaign/capture/recovery suite: 16 passed.
- Local HTTPS API-emulator publication/retention/fault suite: four passed. No live
  cloud provider qualification is implied.
- Frozen pipeline with nested global-prefix Python layout: completed, six
  observations; processed readback succeeds after workspace/interpreter removal.
- Six real staged CPU integration cases: completion and independent tasks in both
  precisions, resource rejection, cancellation, failed-step recording, separate
  scalar/snapshot cadence, and effect-free rejection of invalid recording intent.
- All nine Cargo feature selections compile. Protocol/client/dashboard dependency
  graphs exclude runtime, storage, numerical, and registration dependencies.
- Strict all-feature/all-target Clippy, formatting, strict rustdoc, documentation
  links and configuration checks pass.

Original source/model algorithms, named seed derivation, socket protocol, durable
receipt policy, verified storage, campaign serialization and retention meaning
remain owned by their existing subsystems. The new adapter uses the uniform task
driver and completes one scientific iteration per bounded advance. Failed advances
publish no successful observation. Boundary-only recording currently accepts
exactly initial and final; observations do not imply checkpoint continuation.

The coordinated PiP test branch preserves raw verification logs (including the
initial sandbox socket failures and corrected lint diagnostics), source identities,
frozen-baseline verification and cleanup evidence in its
[ergonomics evidence](https://github.com/dingyisun0101/Physics-in-Parallel/tree/codex/scalar-preparation-test/crates/staged-compute/docs/ergonomics-2026-11-30).
No package is published by this qualification. See
[the public model contract](../rust/src/task/simulation/api.md).
