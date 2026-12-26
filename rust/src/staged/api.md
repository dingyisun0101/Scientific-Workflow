# Staged adapter

## Basic API

Enable `staged-suite` and use `#[simulation("key", staged)]` or
`#[calculation("key", staged)]`. The registration stays in Rust. The
study and parameter declarations are independent of the adapter.
Use `staged::compute` for the exact linked compute types.

Import `staged::compute::Executor` and resolve the entire model once through `specialize!(context.manifest(), |fields, Real| { ... })`. The adapter rejects conflicting programs. ExecutionReport includes the study precision.

For named state, declare the model with `compute::model!`. Attach its pure
step with `initialize(initial).evolve("step", step)`. Call `manifest(fields, sample)`
once to prepare storage at the configured precision. The adapter admits that
program and binds study names to projections of its sample.

```rust,ignore
let run = context.start_named(simulation)?
    .bind("position", |s| s.position)?
    .bind("energy", |s| s.energy)?
    .into_run();
```

## Advanced API

Use `Context::discover` with a device probe. Only an admitted GPU grant
invokes it. Pass the context as a compute `Executor`. Read `report()` after
synchronization for provider, fallback, device and confirmed steps across all
managed bindings. A device name alone cannot demonstrate GPU execution.

`Context::new` shares a CPU pool across member factories. Use
`Context::with_gpu` after initializing an admitted GPU provider.
`prepare` validates placement and returns a guarded `Prepared` plan.
`start` produces a `ManagedRun`. Each step increments the iteration by one.
For custom clocks or ensemble coordination, manage several runs from one
context. Use `run()` for custom observations and explicit checkpoints.
A fresh run can `resume` from a compatible imported checkpoint.
The plan returned by `plan()` retains its grant. Custom calls directly on
the raw plan have no managed run counters.

## Example

See the [oscillator implementation](../../../examples/oscillator/src/main.rs).
The model binds its two typed measurements once and opts into blocks of at
most 64 steps. The next observation may shorten a block.

## Not API

The reporting ledger, grant internals and task execution ports are private.
A model must join device operations before returning. Workflow does not
provide GPU drivers, numerical algorithms or a global compute context.
