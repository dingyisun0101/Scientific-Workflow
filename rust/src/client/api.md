# Client API — Rust 0.18.1

## Basic API

Enable `client` with defaults disabled. `scientific_workflow::client::RunClient`
connects to an engine socket and reads status/events or controls execution.
The root also reexports `RunClient`. This selection excludes runtime and storage.

## Advanced API

Each request reconnects, checks the response version/id and retains no ownership
of engine lifetime. Event cursors resume replay. Wait requires a terminal
authoritative outcome; a disconnected client does not imply success.

## Example

```rust,no_run
let client = scientific_workflow::client::RunClient::connect("/absolute/engine.sock")?;
let status = client.status()?;
# Ok::<(), std::io::Error>(())
```

## Not API

Model stepping, storage transport, journal persistence or dashboard rendering.
These are other features/domains of the same Cargo package.
