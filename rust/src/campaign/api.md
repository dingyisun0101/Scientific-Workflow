# Campaign API — Rust 0.22.0

Immutable ordered campaign intent.

## Basic API

CampaignPlan::load/check validate campaign schema 1 and all model-linked members. Runtime policy has interface/storage/workspace only; each member owns its threads.

## Advanced API

Inspect `CheckReport::members` and `numerical_tasks()?` for the linked
expansion, including replicates. Each member retains its own resource budget.
Applied placement is available only after execution.

Member input paths are contained relative folders; runner paths identify linked executables. continue_on_failure is explicit, default false. Active execution is private and completes entire studies serially.

## Example

```rust,ignore
let plan = scientific_workflow::campaign::CampaignPlan::load(std::path::Path::new("/campaign"))?;
plan.check()?;
```

## Not API

Cross-study parallel scheduling or a campaign-level compute budget. Implementation children are private. Public and crate-private peer
contracts are exposed only through the owning root. See the repository's
[API map](https://github.com/dingyisun0101/Scientific-Workflow/blob/v0.22.0/docs/reference/rust-api.md)
and breaking migration for complete integration requirements.
