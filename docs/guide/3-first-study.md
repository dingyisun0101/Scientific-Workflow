# 3. First study

This branch's preferred path for a new numerical model is deferred
[`Simulation` authoring](5-scientific-models.md#deferred-simulation-on-this-branch).
It separates numerical ownership from sampled observations and declares
`simulation`, `run_until`, and `record` in the study task. The source contract is
[here](../../rust/src/task/simulation/api.md). This is development-branch
capability; published Rust 0.18.1 consumers use the execution-unit example below.

The complete registered counter model is in
[examples/standalone_study](../../examples/standalone_study/src/main.rs). Its
[study](../../examples/standalone_study/wf_configs/study.json) selects that model
and a declared state schema. Its [runtime policy](../../examples/standalone_study/wf_configs/runtime.json)
selects headless execution and external storage/workspace locations.

```sh
cargo build -p workflow-standalone-study -p scientific-workflow --features scientific-workflow/cli --locked
./target/debug/workflow check examples/standalone_study --runner ./target/debug/workflow-standalone-study
./target/debug/workflow start examples/standalone_study --runner ./target/debug/workflow-standalone-study --wait
```

The first JSON line is a run handle. `--wait` makes the runner fail when execution
fails or is cancelled. Without it, successful launch only establishes readiness.
Inspect the destination using `workflow artifacts STORAGE_JSON RUN_ID`, where
`STORAGE_JSON` is the runtime file or a JSON file containing the storage object.

For the released API or an advanced coordinated ensemble, implement `ExecutionUnit`, register a stable key,
provide typed constants and a schema, and expose member state through `MemberView`.
Keep algorithms in the model. The [Rust crate example](../../rust/src/lib.rs)
shows the complete authoring contract; [chapter 5](5-scientific-models.md) explains it.
