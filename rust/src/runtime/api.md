# Runtime API — Rust 0.22.0

For the schema 3 upgrade, follow the [workload architecture and migration contract](../../../docs/workload-architecture.md).

Private active execution, scheduling, cooperative control, process ownership and task commits.

## Basic API

No public execution API. Applications use root run/start/check and RunHandle. RuntimeError is reexported at the crate root.

Study precision participates in scientific reuse and is recorded in workload provenance. Explicit binary64 and the omitted default are equivalent.

## Advanced API

Crate-private execute_at consumes StudyPlan and a journal observer. StudyExecutor is the lower-domain port for strictly serial campaign execution. Task receipts commit independently after verified output publication. Backend-managed
exclusive CPU units bypass private Rayon pools. Their opaque admission tokens
retain reservations and allocation reporting through the final resident owner;
capacity is distinct from backend worker-thread count.

## Example

```rust,ignore
let handle = scientific_workflow::start(std::path::Path::new("/study"))?;
let status = handle.wait()?;
```

## Not API

Parsing authored configuration, terminal rendering, backend transport and scientific algorithms. Implementation children are private. Public and crate-private peer
contracts are exposed only through the owning root. See the repository's
[API map](https://github.com/dingyisun0101/Scientific-Workflow/blob/v0.22.0/docs/reference/rust-api.md)
and breaking migration for complete integration requirements.
