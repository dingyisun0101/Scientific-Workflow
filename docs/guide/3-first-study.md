# 3. First study

Start with the [same oscillator study on both adapters](../../examples/oscillator/README.md).
Its preparation returns a typed value. Its simulation records position and energy.
See [scientific models](5-scientific-models.md) for the authoring contracts.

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

For a native state-backed ensemble, implement `StateSimulation`, register a stable key,
provide typed constants and a schema, and expose member state through `MemberView`.
Keep algorithms in the model. The [Rust crate example](../../rust/src/lib.rs)
shows the complete authoring contract; [chapter 5](5-scientific-models.md) explains it.
