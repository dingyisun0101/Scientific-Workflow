# Study API — Rust 0.22.1

Effect-free binding of parsed declarations, linked registrations, schemas and observation plans.

## Basic API

StudyPlan::load(&Path) compiles and preflights without initializing models or creating output.

Use `PlanSummary::precision()` to inspect the resolved study-wide representation.

## Advanced API

Borrowed PlanSummary, PhasePlanSummary and TaskPlanSummary expose validated intent. PlannedTaskKind distinguishes Simulation from Calculation and exposes the adapter and placement of each. StudyPlan is immutable and clone-cheap. No public runtime construction is required.

## Example

```rust,ignore
let plan = scientific_workflow::study::StudyPlan::load(std::path::Path::new("/study"))?;
println!("{}", plan.threads());
```

## Not API

Task execution, live status and destination mutation. Implementation children are private. Public and crate-private peer
contracts are exposed only through the owning root. See the repository's
[API map](https://github.com/dingyisun0101/Scientific-Workflow/blob/v0.22.1/docs/reference/rust-api.md)
and breaking migration for complete integration requirements.
