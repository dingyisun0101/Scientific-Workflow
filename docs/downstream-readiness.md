# Starting a downstream migration

Use this release set for the [schema 3 migration](migration.md). The checks
below establish that a fresh application can use the published crates together.
Each model still needs its own scientific comparison during migration.

## Dependencies

| Package | Verified release | Selection |
| --- | --- | --- |
| [scientific-workflow](https://crates.io/crates/scientific-workflow/0.21.0) | 0.21.0 | Defaults for native. Add `staged-suite` for mixed runners. For staged-only use `default-features = false` with `staged-suite` and `macros`. |
| [scientific-workflow-macros](https://crates.io/crates/scientific-workflow-macros/0.3.0) | 0.3.0 | Selected by Workflow. |
| [staged-compute](https://crates.io/crates/staged-compute/0.4.0) | 0.4.0 | Use `scientific_workflow::staged::compute` in the adapter. Host execution is built in. |
| [staged-math](https://crates.io/crates/staged-math/0.5.0) | 0.5.0 | Select `fourier`, `linear-algebra` and `discrete` independently. Add `deferred` for field transforms or `parallel` for the worker pool and tensor support. |
| [staged-physics](https://crates.io/crates/staged-physics/0.3.0) | 0.3.0 | Select `chain`, `particles` or `discrete`. `parallel` enables chains and particles. `cuda` enables supported device implementations. |
| [Python companion](https://github.com/dingyisun0101/Scientific-Workflow/releases/tag/v0.20.0) | 0.8.0 | Use the verified release wheel or source archive and [installation steps](guide/2-installation.md). |

Pin application dependencies and commit the new lockfile. For example, a
mixed runner with discrete models and real spectra can start with

```toml
[dependencies]
scientific-workflow = { version = "=0.21.0", features = ["staged-suite"] }
staged-math = { version = "=0.5.0", features = ["discrete", "fourier"] }
staged-physics = { version = "=0.3.0", features = ["discrete"] }
```

Keep model libraries independent of the runner. Remove superseded Git pins and
local overrides for these packages, including example and build dependencies.
Verify one registry copy of each selected crate with `cargo tree --locked`.
Use `cargo tree --locked -i staged-compute` on staged builds. The default native
Workflow dependency alone brings in no staged crate. The old compute features
`cpu` and `cuda` have been removed. Register a device implementation with the
operation owner and check its actual placement and dispatch counts.

## First comparison in each repository

| Consumer | First change | Evidence to preserve |
| --- | --- | --- |
| [Numerical Methods for Physics](https://github.com/dingyisun0101/numerical-methods-for-physics) | Run one objective with `Project`. Pass the staged context into the model. Use the periodic chain and spectral program for device work. | Compare reported counts, numerical references, restart state and exported products on both CPU and CUDA builds. |
| DSES Simulator | Port one paired ensemble to ordered [categorical sweeps](https://github.com/dingyisun0101/staged-physics/blob/v0.3.0/docs/DISCRETE.md). Share pairing events and separate the replacement streams. | Check counts after every event, effective replacements, checkpoint replay, independent stop reasons and one final sample per member. |
| Fandong | Port a small graph with an isolated node and a threshold tie. Preserve edge order, the normalization rule and the strict comparison. | Compare Boolean state and influence per step, including a two-cycle. Preserve empty event updates and the independent full-state cadence. |
| OmniFluid | Coordinate the root crate and its pilot. Start with one preparation result and a short evolution on the admitted context. Keep [particle geometry and persistent connections](https://github.com/dingyisun0101/staged-physics/blob/v0.3.0/docs/PARTICLES.md) distinct. | Check overlapping observations, bounded steps, checkpoint continuation and rejection of incompatible state. Report actual execution placement. |

For a simulation with unequal member horizons, implement
`RunningSimulation::member_target_iteration` with a fixed absolute target
within the study limit. Use `finished` for an earlier scientific stop and
`completion_reason` for structured evidence. Confirm each member's terminal
record through the reader. Keep historical runs immutable and create fresh
v4 receipts. Run the linked check before starting a study and wait for its
terminal outcome. See [the reference cases](workload-refactor.md#12-of-12--acceptance-and-verification).

## Release evidence

For 0.21.0 the local feature checks include the staged adapter, full runtime
and independent lightweight builds. The command regression exercises a
read-only template, linked check and run, verified export and overwrite
rejection. The Python pipeline uses the released 0.8.0 wheel.

## Earlier evidence for 0.20.1

The [0.20.1 hosted run](https://github.com/dingyisun0101/Scientific-Workflow/actions/runs/51664450385)
passed Rust, scientific regression, Python, engine, storage, full replay,
pipeline, documentation, feature and installed-wheel checks. The compatibility
test used Rust 1.97 on Linux x86-64, a new lockfile, crates.io sources and no
workspace overrides. All five archive hashes matched the uploaded packages
and the registry. The native dependency tree excluded the staged suite.
The combined build selected one compute context type across all three libraries.

The [oscillator](../examples/oscillator/README.md) completed in native,
staged-only and mixed builds. The 0.8.0 reader found identical seed records,
initial values, eight positions and six energies. Both staged evolutions
confirmed 20 CPU steps. The separate registry consumer passed 13 checks,
including numerical references and state rollback. Its CUDA-enabled targets
compiled. The staged libraries passed 127 math tests and 116 CPU physics tests.

These checks cover the release set. Downstream applications, long campaigns,
physical GPU execution, live cloud providers and performance remain separate
qualification work.
