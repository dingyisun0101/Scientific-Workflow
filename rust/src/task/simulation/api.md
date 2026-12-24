# Simulation authoring

For the schema 3 upgrade, follow the [workload architecture and migration contract](../../../../docs/workload-architecture.md).

This API lets a model register its deferred constructor with
`#[scientific_workflow::simulation("model-name")]` on an implementation of
`scientific_workflow::simulation::Simulation`. Ordinary models need no handwritten
StateSimulation, member bookkeeping, host state mirror, persistence writer, or pool.

`Simulation` owns `Parameters`, `Running`, resource requirement `COMPUTE`, optional
`THREAD_COUNT_INVARIANT`, `observation_schema`, `define`, and `start`.
`define` validates metadata and retains initialization recipes without reading
files, filling numerical storage, or launching workers. `start` receives the
ordinary InitializationContext: named seed streams, verified captured inputs,
dependencies, and the admitted CPU token are available at that final boundary.
The model's numerical library remains independently usable; the application
implements this integration contract beside it.

`RunningSimulation` exposes authoritative `time`, one bounded complete `advance`,
and independent owned `observe` results addressed by model-declared names.
The single-step default completes one iteration. Batched models must obey the supplied limit. Physical time, integration
order, initialization, and reductions belong to the model. The integration
boundary moves typed results into `Measurement::new(result)` without cloning data
or constructing a JSON tree; recording performs the sole encoding. Direct
mathematical APIs retain typed observation handles and typed results. Name lookup never occurs
inside a numerical element loop.

A task in `study.json` declares scientific run and recording intent:

```json
{
  "simulation": "series-evolution",
  "run_until": {"iteration": 10000},
  "record": {
    "total": {"every_iterations": 100},
    "values": {"at": ["initial", "final"]}
  }
}
```

The matching `parameters.json` section contains only model parameters; global
operational budgets and storage remain in `runtime.json`. Config alone parses
these declarations and rejects missing intent, ambiguous task selectors, duplicate
JSON keys, unknown fields, and zero sampling intervals. Study validates observable
names and boundary schedules against the registered model schema before creating
outputs. `at` currently requires exactly `initial` and `final`, once each.

Both state-backed and deferred models use `#[simulation("key")]`.
For a staged model use `#[simulation("key", staged)]`. The task thread owns
initialization, live computation, observation and destruction. A model may
override `member_count`, `member_identity`, `member_time`, `finished`,
`batch_limit`, `advance_by` and `collect`. Each grouped request carries the
member, slot, coordinate and observable. Return `request.measured(value)` in
request order. An incomplete or reordered response fails before persistence.

For independent horizons, return a fixed `member_target_iteration(index)`
between the initial iteration and the study ceiling. Returning `None` uses the
study target. Freeze members at their own horizon or at earlier scientific
completion. Return a borrowed JSON object from `completion_reason(index)` to
populate `terminal_metadata.completion_reason`. This hook is read only on
completion. No reason is required.

The private adapter reuses the uniform task driver. Its SystemState is an
ephemeral projection of observations due at this boundary, not an authoritative
host copy of numerical state. Unsampled iterations materialize no payloads.
Observation's bound stream policies determine cadence; successful final
observations are included even off cadence and deduplicated by the existing
observation session. Failed advances publish no successful observation.
Cancellation is checked between complete advances. No checkpoint continuation is
inferred from an observation.

The adapter, initializer ports, recording plan, and Config declaration structs are
private. Runtime/client/protocol contain no staged or CubeCL dependency, and
client-only feature builds exclude this authoring and execution stack.
