# Architecture

[The module tree and ownership guide](target-architecture.md) is the current
architecture reference. [Rust API map](reference/rust-api.md) identifies public
surfaces; private implementation children remain inaccessible to applications.

The [workload refactor decision record](workload-refactor.md) records the settled design. The [workload architecture](workload-architecture.md)
specifies the schema 3 implementation.

The principal flows are:

1. Strict split configuration → immutable compiled plan → complete preflight.
2. Destination reservation → frozen closure capture → independent engine readiness.
3. Runtime facts → durable journal/status → socket clients and independent UI.
4. Verified task outputs → individual receipt → compatible task recovery.
5. Retained reproduction/processed inventory → preservation evidence → journaled
   raw removal → final seal receipt; optional captured scientific replay.

Storage publication, workspace buffering and artifact consumption share one Rust
implementation. NumPy decoding/analysis remain Python concerns; numerical models
remain application concerns. Campaigns only sequence complete studies.
