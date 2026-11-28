# Persistence API — Rust 0.17.1

Automatic member recordings, task input snapshots, receipts and verified reconstruction.

## Basic API

StoredStateSeriesReader and JsonPayloadDecoderRegistry read completed recordings; execution units never receive writer/session construction. Operational sizing is in runtime.json.persistence.

## Advanced API

StoredStateSeriesReader::from_artifacts reads an ArtifactSet. recording_directory() is Option<&Path>; remote streams have no local directory. Readers support recording v7/v8 and validate chunk checksums/order, schema, decoders and lifecycle. Runtime commits task-result v3 after destination verification.

## Example

```rust,ignore
let reader = scientific_workflow::persistence::StoredStateSeriesReader::from_artifacts(artifacts, decoders)?;
```

## Not API

Observation meaning, arbitrary scientific evolution, configuration parsing and provider transport. Implementation children are private. Public and crate-private peer
contracts are exposed only through the owning root. See the repository's
[API map](https://github.com/dingyisun0101/Scientific-Workflow/blob/main/docs/reference/rust-api.md)
and breaking migration for complete integration requirements.
