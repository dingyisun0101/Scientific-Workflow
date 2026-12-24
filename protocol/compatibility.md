# Compatibility

For the schema 3 upgrade, follow the [workload architecture and migration contract](../docs/workload-architecture.md).

The machine-readable compatibility.json is authoritative for coordinated versions.
Rust 0.20 and Python 0.8 require study schema 3, campaign schema 1,
socket protocol 1, run manifest v1, task result v4 and task-input checksum anchors v1.
Program workspaces remain v2, recording readers support v7/v8, and NPY uses v3.
Rust writes the supported recording version selected by observation requirements.

This is a fully breaking configuration/application upgrade. Earlier task receipts
cannot establish new recovery. Historical scientific recording readers remain
supported deliberately; this does not enable old project-layout execution.
See ../docs/migration.md and the versioned recording/NPY contracts.
