# Config API — Rust 0.22.0

Strict authored JSON parsing, immutable snapshots, expansion and environment resolution.

## Basic API

Required study schema 3 plus runtime.json and parameters.json. Operational policy is separate; task/phase-local controls remain with their declarations.

Declare `precision` at the study root. Allowed values are `f32` and `f64`, with `f64` as the default. The same width applies to all tasks and replicates.

## Advanced API

ConfigError is public. Config, snapshots, typed policy and resolution exports are crate-private. Applications author JSON and use root check/start for inspection/execution.

## Example

```rust,ignore
let report = scientific_workflow::check(std::path::Path::new("/study"))?;
```

## Not API

Scientific preflight, execution, output allocation and storage publication. Implementation children are private. Public and crate-private peer
contracts are exposed only through the owning root. See the repository's
[API map](https://github.com/dingyisun0101/Scientific-Workflow/blob/v0.22.0/docs/reference/rust-api.md)
and breaking migration for complete integration requirements.
