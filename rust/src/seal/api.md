# Seal API — Rust 0.22.0

Verified preservation, exclusive maintenance and recoverable raw retention.

## Basic API

preview(&RunArchive) returns exact verified SealPlan. Root seal_run applies it; seal_run_with_reproduction additionally replays captured science.

## Advanced API

SealReport and ReproductionEvidence preserve original outcome/history. ReproductionRunner is the lower-domain full-replay port. Active reader/materialization leases and shared publication pins prevent unsafe deletion; preservation precedes removal.

## Example

```rust,ignore
let plan = scientific_workflow::seal::preview(&archive)?;
```

## Not API

Silent raw deletion, inferred tolerances or automatic foreign-host lock stealing. Implementation children are private. Public and crate-private peer
contracts are exposed only through the owning root. See the repository's
[API map](https://github.com/dingyisun0101/Scientific-Workflow/blob/v0.22.0/docs/reference/rust-api.md)
and breaking migration for complete integration requirements.
