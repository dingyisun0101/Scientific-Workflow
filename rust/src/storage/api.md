# Storage API — Rust 0.20.1

Private transport, verified content publication and destination coordination.

## Basic API

Public consumers use artifact SDK and StorageLocation; adapters implement a private Backend port.

## Advanced API

Filesystem, writable HTTPS Object API v1 and native Drive share exact readback verification. Immutable content deduplicates by SHA-256. Pins/heartbeats and GC fencing protect publication. Secrets are external profiles.

## Example

```rust,ignore
let archive = scientific_workflow::open_run(&location, &run_id)?;
```

## Not API

Scientific roles/retention decisions, model initialization or independent Python transports. Implementation children are private. Public and crate-private peer
contracts are exposed only through the owning root. See the repository's
[API map](https://github.com/dingyisun0101/Scientific-Workflow/blob/v0.20.1/docs/reference/rust-api.md)
and breaking migration for complete integration requirements.
