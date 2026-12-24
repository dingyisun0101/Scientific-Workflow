# Provenance API — Rust 0.20.0

Frozen reproduction closure capture and integrity reporting.

## Basic API

verify_reproduction(&RunArchive) verifies retained captured inputs, software, environment and data.

## Advanced API

ReproductionReport is public. Capture/rebinding/recovery implementation is private. Capture precedes execution; credentials remain external profile references.
Frozen Python explicitly retains rebased search paths, including site-packages
and extension directories nested below its standard library. Copying their files
alone does not make them importable when automatic site initialization is disabled.

## Example

```rust,ignore
let evidence = scientific_workflow::provenance::verify_reproduction(&archive)?;
```

## Not API

Inventing scientific comparison criteria or arbitrary environment/credential dumps. Implementation children are private. Public and crate-private peer
contracts are exposed only through the owning root. See the repository's
[API map](https://github.com/dingyisun0101/Scientific-Workflow/blob/v0.20.0/docs/reference/rust-api.md)
and breaking migration for complete integration requirements.
