# Engine API — Rust 0.22.0

Private independent process bootstrap, journal, socket server, campaign bridge and reproduction coordinator.

## Basic API

Root start returns RunHandle after readiness. run handles model-runner command integration and explicit interface.

## Advanced API

The journal coalesces bounded latest-value progress/allocation telemetry on one
background worker. Lifecycle events, local control acknowledgements and final
authoritative publication retain durability barriers. Full snapshots and all
serialization/storage operations stay outside shared status/producer-queue locks.
Replay retains contiguous committed sequences; superseded telemetry has no sequence.
Remote-health gates and explicit resume remain in force. All live controller
traffic uses the public protocol feature.

## Example

```rust,ignore
let client = handle.client()?;
let status = client.status()?;
```

## Not API

Scientific algorithms, dashboard rendering or public child-module imports. Implementation children are private. Public and crate-private peer
contracts are exposed only through the owning root. See the repository's
[API map](https://github.com/dingyisun0101/Scientific-Workflow/blob/v0.22.0/docs/reference/rust-api.md)
and breaking migration for complete integration requirements.
