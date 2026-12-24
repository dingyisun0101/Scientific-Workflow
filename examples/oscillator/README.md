# One oscillator study, three builds

A preparation calculation chooses a deterministic initial direction. A
simulation reads the result, advances a harmonic oscillator with symplectic
Euler and records position every three steps and energy every four. Both
streams include iteration 20. The [source](src/main.rs) uses a single step
function for the native and staged implementations.

Use the [Workflow workspace](../../docs/workload-architecture.md) and run
these commands from the repository root. Each command starts a new local
study and waits for completion. Save its handle on standard output. The example uses /tmp/workflow-examples/oscillator
for results and workspace.

```sh
cargo run --locked -p workflow-oscillator -- --wait > /tmp/oscillator-native.json
cargo run --locked -p workflow-oscillator --no-default-features --features staged-suite -- --wait > /tmp/oscillator-staged.json
cargo run --locked -p workflow-oscillator --features staged-suite -- --wait > /tmp/oscillator-mixed.json
```

The first build uses native models. The second links only the staged adapter.
The third pairs native preparation with staged evolution. All three read
the same [study](wf_configs/study.json), [parameters](wf_configs/parameters.json)
and [resource policy](wf_configs/runtime.json). The staged model runs on
one CPU worker. No device provider is needed.

With the matching Python companion, compare the committed artifacts from the
three runs. The check reads both streams through EOF and verifies the initial
state, seed evidence, sample coordinates and values, and staged work counts.

```sh
python3.14 examples/oscillator/verify.py /tmp/oscillator-native.json /tmp/oscillator-staged.json /tmp/oscillator-mixed.json
```
