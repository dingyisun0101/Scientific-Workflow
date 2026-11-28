# attractor_2d

An application-owned Physics in Parallel model with automatic Workflow observations.

Build from the repository root and run the linked application:

```sh
cargo build -p attractor-2d --locked
./target/debug/workflow check examples/attractor_2d --runner ./target/debug/attractor-2d
./target/debug/workflow start examples/attractor_2d --runner ./target/debug/attractor-2d --wait
```

Install the Python companion with the npy extra for conversion/analysis. Study,
runtime, and parameters are separate under wf_configs/. Runtime defaults select
headless operation and external /tmp/workflow-examples locations. Copy the input
folder and adjust runtime locations/budget before deployment. Results are in the
authoritative storage inventory; input folders stay unchanged. Attach the separate
workflow-dashboard to the returned socket while the engine is alive.
