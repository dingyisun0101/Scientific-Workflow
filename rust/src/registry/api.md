# Registry API — Rust 0.20.0

Rebuildable derived discovery index.

## Basic API

query(&StorageLocation) lists RunRecord summaries. rebuild(location,workspace) reconstructs from authoritative manifests.

## Advanced API

Outcome, capture completeness and sealed state are distinct. A recorded running outcome does not prove live reachability; use the socket for that.

## Example

```rust,ignore
let records = scientific_workflow::registry::query(&location)?;
```

## Not API

Authority over retained bytes, scientific receipts or process liveness. Implementation children are private. Public and crate-private peer
contracts are exposed only through the owning root. See the repository's
[API map](https://github.com/dingyisun0101/Scientific-Workflow/blob/v0.20.0/docs/reference/rust-api.md)
and breaking migration for complete integration requirements.
