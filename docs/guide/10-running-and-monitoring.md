# 10. Running and monitoring

`workflow check INPUT --runner RUNNER` performs loading, scientific preflight,
dependency validation, and prerequisite inspection. It does not initialize models,
run scientific tasks, or allocate output. `workflow start INPUT --runner RUNNER`
captures inputs and software, starts an independent engine, and returns a JSON
handle after socket readiness. Add `--wait` when the caller needs the final outcome.

Set `runtime.json.interface` explicitly. Headless launches require no TTY.
Dashboard mode starts a separate visualizer through the model runner. The generic
CLI can always return a handle; attach `workflow-dashboard SOCKET` yourself.
`q` detaches, `p` pauses, `r` resumes, `c` cancels, and PageUp/PageDown navigate tasks.
Closing or killing the visualizer does not stop the engine.

```sh
workflow status SOCKET
workflow watch SOCKET
workflow pause SOCKET
workflow resume SOCKET
workflow cancel SOCKET
workflow wait SOCKET
```

The Rust and Python RunClient APIs use the same [framed protocol](../../protocol/socket.md).
Events have monotonic cursors and bounded replay pages. Snapshots retain a bounded
recent task summary; the durable event history contains all task transitions.
Progress includes allocations, active/wall time, current throughput, and live ETA.
Historical prediction is not implemented.

Every run persists status and lifecycle events without a viewer. Durable running
means last observed running, not currently alive. Reconnect to the socket to
establish live reachability. After engine loss, preserve its records and recover
compatible completed tasks into a new run.

Storage failures apply backpressure and then a safety pause. After health recovers,
explicit resume is required. A healthy disk gate alone does not clear a storage
gate, or vice versa. Cooperative model boundaries and Python control checkpoints
remain necessary for responsive scientific cancellation.
