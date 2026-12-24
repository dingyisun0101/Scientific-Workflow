# 4. Project configuration

For the schema 3 upgrade, follow the [workload architecture and migration contract](../workload-architecture.md).

Three strict JSON documents are required under `wf_configs/`. Duplicate keys,
unknown reserved fields, old schema generations, and ambiguous layouts fail.
Named state-schema files must be declared in `study.json.paths.states` and remain
beneath `wf_configs/`. Typed constants should deny unknown fields too.

| Document | Owns |
| --- | --- |
| `study.json` | `workflow_schema: 3`, phases/tasks/dependencies, schemas, seed, integer replicate count, reproduction inputs, verification, artifact roles |
| `runtime.json` | positive global threads, compute policy, explicit interface, storage, workspace, phase selection, reuse, replicate admission/failure policy, persistence sizing and disk guard |
| `parameters.json` | shared parameters, each execution unit's same-named constants section, global/local `$sweep` declarations |

```json
{"workflow_schema":3,"seed":42,"replicates":3,"phases":{"prepare":{"tasks":[{"program":"/bin/true"}]}}}
```

```json
{
  "threads":4,
  "compute":{"mode":"isolated"},
  "interface":"headless",
  "storage":{"backend":"filesystem","root":"/absolute/results"},
  "workspace":{"root":"/absolute/work","max_bytes":1073741824}
}
```

Both locations must be outside the input tree and disjoint. Mounted network
storage uses the filesystem backend and must support its durability operations.
Use [storage profiles](../reference/storage.md) for HTTPS and Drive.

`compute.mode` is `isolated` for authored fixed allocations or `auto` for dynamic
sharing among units declaring `THREAD_COUNT_INVARIANT`. Phase controls such as
`max_concurrency`, `start_interval_ms`, `timeout_ms`, `failure_policy`, and `$npy`
thread/mode settings stay on that phase. Task `resources.threads`, timeout, Python
environment, and scientific options stay with the task. These are not duplicated
in runtime policy.

Optional runtime policy includes `active_phases` (zero-based dependency-order
indices), tagged `reuse_from`, `replicate_scheduling: "sequential"|"parallel"`,
`replicate_failure_policy: "fail_fast"|"finish_all"`,
`persistence: {"chunk_target_mb":64,"queue_capacity_mb":64}`, and
`disk: {"pause_at_percent":95.0}` (null disables the disk guard). Sizing uses
positive decimal megabytes. Reserve workspace capacity for the captured runner,
libraries, Python environment, metadata, task files, and at least one chunk.

Select a `calculation` for a single result per member or a `simulation` for a
trajectory. Only state-backed simulations accept a named `state`. Either form
accepts an optional `placement` of `"auto"`, `{"prefer":"gpu"}` or
`{"require":"cpu"}`. The allowed classes are `cpu`, `gpu` and `mixed`. A program
task selects `program` and optional `args`. A Python task selects
`python: {"script":"scripts/analyze.py","environment":{"manager":"system"}}`.
Environment selection remains task-owned. `$npy` is a built-in conversion phase.
Phase `after` declares prerequisites; declare dependencies instead of passing
generated paths through authored parameters. `task_names.mode: "auto"` derives
labels from varying parameters without changing identity.

Task artifact declarations contain relative paths beneath its task directory:
`artifacts: {"reproduction":["artifacts/recipe.json"],"raw":["artifacts/raw"],"processed":["artifacts/report.json"]}`.
Missing declared outputs fail commit. `shared_inputs: {"pair":"artifacts/input"}`
asserts actual equal contents across participating producer tasks. Ordinary
undeclared domain outputs default to raw. Framework bookkeeping is record data.

For inputs outside the authored tree, declare
`reproduction: {"inputs":{"dataset":"/absolute/data"},"software":["/absolute/helper"],"environment":["SCIENTIFIC_MODE"]}`.
Named data is copied or streamed into authoritative capture and accessed through
`context.input("dataset")`. `runtime.input_bindings` can bind a name to a portable
`{storage,run_id,prefix}` instead of a local source. Software and explicitly named
scientific environment values are captured; credentials remain external. Built-in
numerical environment settings are also retained; unset `PYTHONHASHSEED` resolves
to 0. Declare all scientific external dependencies before launch.

Full replay requires a study-owned `verification` program or Python declaration
and an explicit nonempty `criteria` object. See [sealing](../reference/sealing.md).

## Deferred simulations

A registered `Simulation` can be selected directly. Keep its scientific target and
recording intent together in the task declaration:

```json
{
  "simulation": "fluid-relaxation",
  "run_until": {"iteration": 10000},
  "record": {
    "kinetic_energy": {"every_iterations": 100},
    "velocity_field": {"at": ["initial", "final"]}
  }
}
```

Names must be exported by that model's observation schema. Runtime requests only
observables due now and always includes the successful final boundary. Sampling
intervals must be positive; `at` currently supports exactly initial and final.
Model parameters live under `fluid-relaxation` in `parameters.json`; operational
budgets and storage live in `runtime.json`. A simulation declaration requires all
three keys above and cannot also select `calculation`, `program`, `python`, or
an external `state` schema. See the [model contract](../../rust/src/task/simulation/api.md).
