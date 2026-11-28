# scientific-workflow 0.17.0

Linux scientific execution library with immutable StudyPlan compilation, linked
ExecutionUnit registration, captured independent engines, versioned socket control,
verified artifact storage, task recovery, serial campaigns, and guarded sealing.

```rust,no_run
use std::path::Path;
fn main() -> Result<(), scientific_workflow::WorkflowError> {
    scientific_workflow::run(Path::new("/absolute/study"))
}
```

Author required wf_configs/study.json (schema 2), runtime.json and parameters.json.
Start returns readiness unless --wait is supplied; the headless/dashboard interface
is explicit. Runtime, transport, and writer construction are private.

See the repository [guide](https://github.com/dingyisun0101/Scientific-Workflow/blob/main/docs/README.md),
[breaking migration](https://github.com/dingyisun0101/Scientific-Workflow/blob/main/docs/migration.md),
and [API map](https://github.com/dingyisun0101/Scientific-Workflow/blob/main/docs/reference/rust-api.md).
