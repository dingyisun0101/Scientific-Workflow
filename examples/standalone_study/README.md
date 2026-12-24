# standalone_study

A minimal registered counter StateSimulation with a project-owned state schema.

Build from the repository root and run the linked application:

```sh
cargo build -p workflow-standalone-study --locked
./target/debug/workflow check examples/standalone_study --runner ./target/debug/workflow-standalone-study
./target/debug/workflow start examples/standalone_study --runner ./target/debug/workflow-standalone-study --wait
```

Install the Python companion with the npy extra for conversion/analysis. Study,
runtime, and parameters are separate under wf_configs/. Runtime defaults select
headless operation and external /tmp/workflow-examples locations. Copy the input
folder and adjust runtime locations/budget before deployment. Results are in the
authoritative storage inventory; input folders stay unchanged. Attach the separate
workflow-dashboard to the returned socket while the engine is alive.
