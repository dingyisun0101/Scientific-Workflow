# Workspace API — Rust 0.22.1

Private bounded local capture, queues, spools, materializations and process guards.

## Basic API

Configure runtime.workspace and use artifact materialization APIs for explicit local views.

## Advanced API

Capture reservations enforce byte budgets; native recording transfer backpressure permits outputs larger than local storage. Terminal committed cache copies become verified pointers. Arbitrary external writers must honor budgets and are periodically checked.

## Example

```rust,ignore
let lease = archive.materialize("inputs", std::path::Path::new("/cache"), 1_000_000)?;
```

## Not API

Authoritative scientific storage or user input mutation. Implementation children are private. Public and crate-private peer
contracts are exposed only through the owning root. See the repository's
[API map](https://github.com/dingyisun0101/Scientific-Workflow/blob/v0.22.1/docs/reference/rust-api.md)
and breaking migration for complete integration requirements.
