# Current package migration

Start with the [verified versions and first comparisons](downstream-readiness.md).

## Move staged models to 0.22

Set `precision` once at the top level of `wf_configs/study.json`. Use `"f32"`
or `"f64"`. An omitted setting means `"f64"`. Unknown values, null and per-task
precision overrides are rejected. Settings apply to every study replicate
and parameter combination. An authored campaign can compare two precisions
by using one study for each. The seed mapping stays fixed across that comparison.

`Project::precision(Precision::Single)` changes the captured study without
editing the template. Check `StudyCheck.precision` before launching. The
staged context applies the setting when it receives the resource grant.
Use `Executor::manifest()` at the boundary between model logic and simulation.
Inside `specialize!` obtain state with `fields.real(shape)?`, operations with
`fields.ordered(...)`, observations with `fields.measure(...)` and the program
with `fields.program()`. Resolve all real parameters once in that same block.
The [oscillator](../examples/oscillator/src/main.rs) illustrates this boundary.

Changing the width invalidates reuse. Inspect the precision recorded with
each task and the staged execution report. An incompatible program fails before
execution. Native and external algorithms are application code. They must
implement the requested arithmetic or reject unsupported values explicitly.
Audit rounding error, solver tolerances and convergence again when switching.

## Move from study schema 2 to 3

1. Update the runner and the study together. Use schema 3 and retain the
   existing keys in `parameters.json`. Keep phase, member and seed identities.
2. For state-backed models replace `impl ExecutionUnit` with `impl StateSimulation`,
   `#[execution_unit("key")]` with `#[simulation("key")]` and the task selector
   `execution_unit` with `simulation`. Keep the existing schema and preflight plan.
3. For deferred models use `Simulation` with `run_until` and `record`. For a
   standalone result implement `Calculation` and use `{"calculation":"key"}`.
   A result has no iteration. Replace recording reads for those producers
   with `dependencies.calculations().one()?.result::<T>()?`.
4. Native support is on by default. Enable `staged-suite` for staged workloads and
   add `staged` as the second argument of the attribute on their implementation.
   Use [the registry dependency](workload-architecture.md#dependency-direction)
   and remove the development workspace override for staged-compute.
   Install the matching Python 0.8 companion for Python stages.
5. Rebuild and run preflight with the linked runner. Use fresh v4 receipts.
   Historical recording v7/v8 and NPY v3 readers remain available. Never
   relabel an existing receipt. See [workload results](../protocol/workload-results.md).

## Historical package migrations

For 0.17 to 0.18, first follow [feature-selected packaging](migration-0.18.md).
The configuration and data format generations described below are unchanged.

# Breaking migration to Rust 0.17 / Python 0.7

This generation deliberately rejects the previous configuration layout and task
receipts. There are no source aliases or automatic compatibility adapters. Keep
old environments available to inspect historical runs; do not rewrite evidence
in place. Recording v7/v8 and NPY v3 reading remain supported.

1. Upgrade all workspace consumers together. Rust needs 1.97+, Python needs 3.14+
   and the compiled companion bridge. The protocol/client packages are 0.1.0;
   the execution-unit macro package is 0.2.2 (Syn 3; registration syntax unchanged).
2. Set `study.json.workflow_schema` to 2. Move global `threads`, `compute`,
   `active_phases`, `reuse_from`, `persistence`, and `disk` into a new required
   `wf_configs/runtime.json`. Keep phase/task allocations, timeouts, concurrency,
   Python environments, and `$npy` options on their owning declarations.
3. Convert the old replicate object to an integer `study.json.replicates` count.
   Move its scheduling/failure_policy to runtime `replicate_scheduling` and
   `replicate_failure_policy`. Keep seed and graph scientific settings in study.
   Keep constants/sweeps in parameters.json.
4. Add explicit runtime `interface: "headless"` or `"dashboard"`, `storage`, and
   `workspace: {root,max_bytes}`. Use absolute external disjoint locations; size
   capture plus working data. The authored folder is input only. Remove callers
   assuming `<input>/output`, `--clean`, required tmux/TTY, or a dashboard-owned run.
5. Preserve application registration and call `run(&Path)` or `start(&Path)`.
   Replace public `study::Study` with `study::StudyPlan`. Runtime is private;
   embedding uses the facade and RunHandle/RunClient. Start confirms readiness;
   `--wait` or handle.wait() establishes actual success. A model-linked runner
   accepts `--workflow-check INPUT` and `--workflow-start INPUT`; generic CLI
   users supply `--runner` for custom units.
6. Replace Python `scientific_workflow.project` imports with
   `scientific_workflow.context` or `TaskContext.from_env()`. Use resolved captured
   parameters and typed dependencies. Prefer portable ArtifactLocator/ArtifactSet
   over cross-host absolute output paths. Keep materialization leases alive for
   mmap readers. Never assume remote artifact paths exist locally.
7. Declare external inputs/software/scientific environment before launch using
   `reproduction`; consume named inputs through context.input(). Keep tokens and
   secrets in external profiles. The new generation captures resolved software
   and environment and executes those frozen versions.
8. Convert reuse selection to a tagged `kind: local` or `kind: run` object.
   Old task-result v2 is not accepted as a current recovery receipt. Reexecute to
   establish v3 task commits; do not relabel old receipts. Successful tasks commit
   individually, even when their phase has a failed sibling.
9. Add artifact roles. Preserve generated scientific inputs as reproduction;
   declare processed analysis outputs explicitly. Use content assertions for
   required shared preparation, and group_seed for explicit cross-task streams.
10. Replace any ad hoc campaign launcher with campaign.json schema 1 and its
    runtime.json. Campaign members run strictly serially and carry their own
    runtime budgets. Default stop-on-failure may be changed explicitly.
11. Use standard seal preview/apply instead of deleting raw data. Add a captured
    verification program and explicit comparison criteria before requesting full
    reproduction. A campaign's retention is an operation on its captured run,
    not a cleanup switch in authored campaign.json.
12. Run check without effects, a small full run, failed-sibling reuse, detached
    dashboard/control, backend readback, scientific regression comparisons, and
    seal preview/apply on disposable data. Compare scientific observations and
    seed streams before increasing scale.

See [configuration](guide/4-project-configuration.md), [storage](reference/storage.md),
[socket](../protocol/socket.md), [sealing](reference/sealing.md), and [tests](tests.md).
