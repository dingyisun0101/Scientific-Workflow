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

## Linked projects

Use a [project template](../../rust/src/project/api.md) for self-contained
configurations. With a trusted campaign in `investigation` and a linked binary
at `./runner`, preview the same profile that you intend to run.

```sh
workflow list investigation
workflow check investigation --template --runner ./runner --profile quick
workflow run investigation --runner ./runner --profile quick --output runs
printf '{"backend":"filesystem","root":"%s/runs/store"}\n' "$PWD" > storage.json
workflow export storage.json "$RUN_ID" report > inventory.json
```

Set `RUN_ID` to the ID printed by the launch. Choose a new export directory.
The inventory lists active receipts, reuse and verified product descriptors.
Add `--study ID` to isolate a member and `--reuse-from RUN_ID` to reuse a
standalone run. An objective can include several complementary studies.
Use dependencies within a study for successive processing steps.

With `--gpu` the project prefers GPU placement for unplaced numerical tasks.
Use `--require-gpu` to require initialization and request strict placement
on those tasks. Authored placements still win. Inspect execution reports for
confirmed device work and fallback reasons.
