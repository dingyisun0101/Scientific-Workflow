# Persistence API — Rust 0.22.1

Automatic member recordings, task input snapshots, receipts and verified reconstruction.

## Basic API

StoredStateSeriesReader and JsonPayloadDecoderRegistry read completed recordings; execution units never receive writer/session construction. Operational sizing is in runtime.json.persistence.

## Advanced API

StoredStateSeriesReader::from_artifacts reads an ArtifactSet. recording_directory() is Option<&Path>; remote streams have no local directory. Readers support recording v7/v8 and validate chunk checksums/order, schema, decoders and lifecycle. Runtime commits task-result v4 after destination verification.

Recording staging uses the existing queue capacity as both the framed-record
limit and aggregate in-memory staging budget. Every serializer write is checked
before vector growth. Small batches require no staging I/O. Larger batches spill
to one private, sequential, immediately unlinked file; replay holds at most one
bounded record. Staging payload capacity is at most its budget plus one bounded
record, independently of the number of due streams. Queue-owned bytes, stream
metadata and allocator overhead are separate. All due streams finish encoding
before any submission or accepted-iteration change. A serialization or size
failure drops the entire private batch, permitting a retry at the same time.
Canonical record bytes and lifecycle durability remain unchanged.

## Example

```rust,ignore
let reader = scientific_workflow::persistence::StoredStateSeriesReader::from_artifacts(artifacts, decoders)?;
```

## Not API

Observation meaning, arbitrary scientific evolution, configuration parsing and provider transport. Implementation children are private. Public and crate-private peer
contracts are exposed only through the owning root. See the repository's
[API map](https://github.com/dingyisun0101/Scientific-Workflow/blob/v0.22.1/docs/reference/rust-api.md)
and breaking migration for complete integration requirements.
