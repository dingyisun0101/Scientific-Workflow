# dependency_pipeline

A preparation → simulation → NPY → Python analysis graph with declared processed products.

Build from the repository root and run the linked application:

```sh
cargo build -p workflow-dependency-pipeline --locked
./target/debug/workflow check examples/dependency_pipeline --runner ./target/debug/workflow-dependency-pipeline
./target/debug/workflow start examples/dependency_pipeline --runner ./target/debug/workflow-dependency-pipeline --wait
```

Install the Python companion with the npy extra for conversion/analysis. Study,
runtime, and parameters are separate under wf_configs/. Runtime defaults select
headless operation and external /tmp/workflow-examples locations. Copy the input
folder and adjust runtime locations/budget before deployment. Results are in the
authoritative storage inventory; input folders stay unchanged. Attach the separate
workflow-dashboard to the returned socket while the engine is alive.
