# Engine API — Rust 0.17.1

Private independent process bootstrap, journal, socket server, campaign bridge and reproduction coordinator.

## Basic API

Root start returns RunHandle after readiness. run handles model-runner command integration and explicit interface.

## Advanced API

The journal stores ordered durable events/status independently of viewers, bounds replay and local event retention, and applies remote-health gates. All live controller traffic uses protocol frames.

## Example

```rust,ignore
let client = handle.client()?;
let status = client.status()?;
```

## Not API

Scientific algorithms, dashboard rendering or public child-module imports. Implementation children are private. Public and crate-private peer
contracts are exposed only through the owning root. See the repository's
[API map](https://github.com/dingyisun0101/Scientific-Workflow/blob/main/docs/reference/rust-api.md)
and breaking migration for complete integration requirements.
