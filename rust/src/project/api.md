# Project templates

## Basic API

Use `Project::new(source, output)?` for a configuration-only study or campaign.
Keep storage outside the source. Provide `wf_configs/study.json` and
`parameters.json` for each member. Use `@runner@` for the linked program or
campaign runner. Provide `campaign.json` at the root for one scientific
objective covering several studies. Use a regular input tree when tasks need
relative data or interpreter files. Treat runner and program declarations as
executable input and review them before use.

Use `Project::precision(Precision::Single)` to override all rendered studies explicitly. Omit the call to keep the authored value. Read `StudyCheck.precision` to inspect the result.

## Advanced API

Call `Project::studies` to list a campaign. Use `profile("quick")?` to select
`quick.json` where present, falling back to each remaining member's parameters.
The profile must exist somewhere in the project. Select a single member for
`reuse_from`. Use `render_with` for application metadata. `mixed(true)` requires
initialization. Use `placement` to express numerical requirements. Authored
placements take precedence. `parallel_sweeps` respects explicit limits.
Rendering generates headless filesystem storage under `output/store` and a
workspace under `output/workspace` with 2 GiB per study and 12 GiB per campaign.

## Example

In a linked runner that already handles Workflow entry points, keep the
rendered project alive through check or capture.

```rust,ignore
let project = scientific_workflow::project::Project::new("investigation", "runs")?;
let input = project.profile("quick")?.render(None)?;
println!("{} numerical tasks", input.check()?.numerical_tasks()?);
let run = input.start()?;
```

## Not API

The private temporary layout disappears with the rendered project. Use
`RunArchive::results` for durable output.
