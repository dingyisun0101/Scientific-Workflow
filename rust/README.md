# scientific-workflow 0.22.0

Linux scientific execution library with immutable StudyPlan compilation, linked
calculation and simulation registration, captured independent engines, versioned socket control,
verified artifact storage, task recovery, serial campaigns, and guarded sealing.

```rust,no_run
use std::path::Path;
fn main() -> Result<(), scientific_workflow::WorkflowError> {
    scientific_workflow::run(Path::new("/absolute/study"))
}
```

Author required wf_configs/study.json (schema 3), runtime.json and parameters.json.
Start returns readiness unless --wait is supplied; the headless/dashboard interface
is explicit. Runtime, transport, and writer construction are private.

See the repository [guide](https://github.com/dingyisun0101/Scientific-Workflow/blob/v0.22.0/docs/README.md),
[breaking migration](https://github.com/dingyisun0101/Scientific-Workflow/blob/v0.22.0/docs/migration.md),
and [API map](https://github.com/dingyisun0101/Scientific-Workflow/blob/v0.22.0/docs/reference/rust-api.md).

## Cargo features

Defaults enable `runtime`, `native` and `macros`. Add `staged-suite` for staged
models. Use `default-features = false` and `features = ["staged-suite", "macros"]`
for a staged-only runner. Disable defaults and select `client` for
the socket SDK or `protocol` for wire types. `dashboard` builds an engine-free
viewer when defaults are disabled. `cli` builds the controller; `full` includes
all Rust tools. `python` enables the native companion bridge from this same crate.

```toml
scientific-workflow = { version = "0.22.0", default-features = false, features = ["client"] }
```

```sh
cargo install scientific-workflow --version 0.22.0 --features cli,dashboard --bins --locked
```

Progress persistence is coalesced off the model-stepping thread; lifecycle facts
and final authoritative publication remain durable. See
[package migration](https://github.com/dingyisun0101/Scientific-Workflow/blob/v0.22.0/docs/migration.md).

Deferred models can implement
`simulation::Simulation` and register with `#[simulation("model-name")]`.
Workflow supplies the task bridge and requests only observations due under the
task's `run_until` and `record` declarations. Numerical models and their backends
remain independent of the engine. See [simulation authoring](src/task/simulation/api.md).

## Study precision

Set `"precision": "f32"` or `"precision": "f64"` at the root of
`wf_configs/study.json`. The default is `f64`. The staged adapter supplies
the selected representation through `Executor::manifest()`. Use
`specialize!` once as the simulation is prepared. Placement and memory
limits cannot change the choice. Native code can read
`InitializationContext::precision()`. Verify that the algorithm supports
the selected width before running it. The native-only oscillator requires
binary64. The staged oscillator supports both widths.
