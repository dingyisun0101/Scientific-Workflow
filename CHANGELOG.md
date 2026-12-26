# Changelog

## Rust 0.22.1

- Use `Context::start_named` to bind projections of a named staged-compute
  0.5.1 sample. Batch limits, admission and confirmed-step reporting use
  the same managed run. The oscillator shares one update across all builds.
- Study schema, recording formats, macros and the Python package are unchanged.

## Rust 0.22.0

- Set real precision in study schema 3 with `"precision": "f32"` or
  `"precision": "f64"`. Binary64 remains the default. Reuse checks compare
  the effective precision. Inspection, initialization and run evidence expose it.
- Use `Project::precision` to override rendered studies. The staged adapter
  supplies a single manifest through staged-compute 0.5.0.
- The macros, Python package and recording formats are unchanged.

## Rust 0.21.0

- Render configuration-only projects with profiles and per-task placement defaults.
  Use the linked runner for inspection and execution. Checks now include every
  campaign member, its resource budget and its expanded numerical task count.
- Export verified processed results with the active task and reuse inventory.
  The archive owns receipt resolution. Study schema 3, receipts v4, the
  0.3.0 macros and the Python 0.8.0 companion are unchanged.
- Enable `staged-suite` for staged-compute 0.4.0. Pass the admitted context
  directly to models, discover devices lazily and read typed execution reports.
  Cooperative calculations can yield progress without a custom future driver.

## Rust 0.20.1

- Deferred simulations can supply per-member iteration targets and structured
  completion reasons. Workflow bounds each batch by the earliest active target.
  The same API covers native and staged models. Existing implementations keep
  their defaults. The recording format and Python companion 0.8.0 are unchanged.
- CI captures smaller development binaries and gives full replay a separate
  time budget. The original content comparison and sealing checks remain in place.

## Rust 0.20.0 / Python 0.8.0

- Use `#[calculation]` for typed results and `#[simulation]` for trajectories.
  The 0.3.0 macro helper supports both native and staged registration.
- Enable `staged-suite` to add the optional staged-compute 0.3.1 adapter.
  Reservations follow the final resource owner. Native support remains the default.
- Upgrade studies to schema 3 and use new task receipts v4. Historical recordings
  v7/v8 and NPY v3 remain readable. See the [migration guide](docs/migration.md).
- Use the matching Python companion for verified calculation and series reads.
  The [oscillator](examples/oscillator/README.md) runs in all three build modes.

## Rust 0.19.0

- Register deferred simulations with scientific-workflow-macros 0.2.3 and configure their observation schedules in studies.
- Admit bounded native CPU tasks and stage observations within bounded buffers.
- Use the registry macro helper for the library and keep Python packaging separate.

## Rust 0.18.1 / Python 0.7.2 — 2026-11-28

- Preserve captured Python search entries nested below the standard library,
  including site-packages and lib-dynload. Frozen interpreters run with `-S`, so
  copied packages still need their explicit rebased search paths.
- Add a complete scientific regression using a disposable global-prefix layout,
  checking exact results, input immutability, sealing and readback after removal.
  Use it in CI. Correct the stale Python prerequisite diagnostic to the 0.7 range.
- Keep Cargo features, scientific formats and Python public APIs unchanged.
  Supersede 0.18.0 after its CI exposed a layout absent from the local venv checks.

## Rust 0.18.0 / Python 0.7.1 — 2026-11-28

- Consolidate protocol, client, controller, dashboard and native Python bridge in
  `scientific-workflow`; Cargo features select runtime/client/tools/Python. Retain
  the unchanged optional 0.2.2 attribute-macro implementation only.
- Coalesce bounded progress/allocation telemetry on one background worker; remove
  disk/provider operations and full-status serialization from scientific progress
  and the shared status lock. Buffer atomic JSON writes, retaining flush/fsync,
  lifecycle durability, control acknowledgement and terminal publication barriers.
- Preserve configuration, recording, NPY, task receipt and socket wire generations.
  Coordinate package migration, feature checks, contention tests and registry
  retirement planning. Old published packages remain available pending that plan.

## Rust 0.17.1 — 2026-11-28 / Python 0.7.0 unchanged

- Update the exact PiP development fixture to published 4.2.0-alpha after
  verifying the registry archive against its tagged source and upload checksum.
  Workflow runtime code, APIs, recording formats, and the Python companion are unchanged.
- Coordinate the 0.17.1 core version, workspace requirements, current API guides,
  and compatibility metadata. Unchanged support crates retain their versions.

## Rust 0.17.0 — 2026-11-28 / Python 0.7.0 — coordinated companion

- Fully breaking schema-2 studies split science, runtime policy and parameters;
  explicit headless/dashboard interfaces replace terminal-dependent execution.
- Detached engines publish durable facts and versioned socket control; the
  independent dashboard can attach/detach without owning execution.
- Strictly serial campaigns preserve each study budget; task-result v3 commits
  support compatible sibling recovery, including source workspace loss.
- Capture and execute frozen software, Python environments and declared inputs;
  UTC identities stay independent of scientific seed/group streams.
- Verified filesystem, HTTPS Object API and native Drive share Rust/Python artifact
  streaming, bounded materialization, backpressure and external credential profiles.
- Standard sealing verifies retained reproduction/processed products, protects
  consumers/shared publications and journals raw removal; optional replay applies
  captured study-owned comparisons and tolerances.
- Refresh every direct dependency and compatible transitive resolution; migrate
  Reqwest to 0.13.5 (explicit form/query/rustls), the native bridge to PyO3 0.30.1,
  and macros 0.2.2 to Syn 3.0.10. Qualify NumPy 2.5.5, threadpoolctl 3.8.0 and
  Maturin 1.16.0; update the official CI actions.
- Publish the independent protocol/client/controller/dashboard 0.1.0 crates.
  Distribute the coordinated Python 0.7.0 source and manylinux_2_28 x86_64 wheel
  through the v0.17.0 GitHub release. PyPI upload awaits a publishing credential.
- Coordinate migration, agent guidance, examples, protocols, qualification and CI.
  Scientific state/observation and recording v7/v8 readers remain supported.

## Rust 0.16.1 / Python 0.6.1 — 2026-10-07

- Accept stable compatible Python companion patches `>=0.6,<0.7` for standard
  conversion and completed-NPY reuse, retaining minimum companion 0.6.0.
- Python 0.6.1 is a documentation-only patch: correct the published README's
  recording-protocol/compatibility links and synchronize current version guides.
- Scientific APIs, raw recording formats 7/8, NPY v3, and v2 receipts/program
  metadata remain unchanged from the initial 0.16.0 / 0.6.0 breaking release.

## Rust 0.16.0 / Python 0.6.0 — 2026-10-06

- Require v2 receipts/program metadata with durable output-owned configuration
  and dependency snapshot checksums; remove legacy receipt imports.
- Produce NPY v3 with lossless numeric fallback, strict typed values, preserved
  scalar rank, and complete coordinate verification. Historical v2/v3 handling
  belongs to downstream analysis.
- Validate resolved invocation identity, distinct member states, interpreter
  path provenance, stored grammar, and correlated-case paths.
- Preserve payload-defined Clone semantics and correct deep-copy documentation.
- Initialize the required dashboard before destructive cleanup; center its
  uppercase title and use a two-second CPU average with one-second resource
  refresh and responsive controls.
- Respect Python/application worker context and pass current control settings
  explicitly; refresh compatible dependencies and synchronize contracts/guides.

## Rust 0.15.5 / Python 0.5.0 unchanged — 2026-10-02

- Add numeric linspace/logspace axes, optional automatic phase-local task labels,
  and dashboard title/status/replicate presentation with rolling CPU sampling.


## Rust 0.15.4 / Python 0.5.0 unchanged — 2026-09-15

- Update the PiP development dependency to published 4.1.1-alpha after its
  documentation release. Workflow runtime code, APIs, and recording formats are
  unchanged. Synchronize current Rust version references and compatibility metadata.


## Rust 0.15.3 / Python 0.5.0 unchanged — 2026-09-15

- Add an eight-step migration procedure to `docs/AGENTS.md` for existing Rust,
  Python, and mixed-language projects, including baseline validation and cutover.
- Distinguish external program orchestration from typed Rust member recording;
  include a complete external-Python task graph and parameter-sweep example.
- Advertise existing migration instructions in both READMEs and documentation
  entry points. Runtime, scientific APIs, and recording formats are unchanged.

## Rust 0.15.2 / Python 0.5.0 unchanged — 2026-09-15

- Add canonical `docs/AGENTS.md` instructions distilled from real scientific
  integrations: configuration scope, generated handoffs, model adapters, seeds,
  verified data, analysis stages, resources, and scientific validation.
- Require all AI agents to read those instructions in both READMEs and the
  documentation entry points; retain the old agent-guide URL as navigation.
- Documentation-only patch; runtime, scientific APIs, and formats are unchanged.

## Rust 0.15.1 / Python 0.5.0 unchanged — 2026-09-15

- Reframe the repository and crate READMEs around scientific work and AI-assisted
  JSON configuration; add the real terminal dashboard screenshot.
- Introduce twelve numbered guides with sequential navigation, complete first-run
  and plotting examples, and dedicated reference and troubleshooting pages.
- Retain and complete the crate README’s `study.json` parameter tables; expand
  their explanations in the configuration guide.
- Preserve the previous setup/getting-started entry points as guide links.
- Documentation-only patch: Rust behavior, scientific APIs, recording formats,
  and the Python companion are unchanged.

## Rust 0.15.0 / Python 0.5.0 — 2026-09-12

- Use UTC timestamp execution names and timestamp every physical live-log line.
- Add guarded `--clean` startup with shared/exclusive project ownership.
- Exclude operational settings from scientific reuse comparison; detect changes
  to captured program input JSON and prevent repeated terminal JSON publication.
- Preserve matching completed NPY batch manifests unchanged on retry.
- Default to a 95% output-disk pause, configurable or bypassable in `study.json`,
  requiring typed `resume` after disk recovery, with pause and recovery reminders.
- Default NPY to gradual automatic worker admission, with optional phase limits.
- Require the dashboard for execution; reject missing terminals before cleanup
  or output creation and direct users to screen/tmux. Remove headless/plain modes.
- Show actual pool allocations and global thread reservations in the dashboard;
  page tasks by visible capacity and clamp after terminal resizing.
- Refresh approved dependencies, replacing fs2 with synchronous fs4 1.1.0.

## Rust 0.14.2 / Python 0.4.5 unchanged — 2026-09-08

- Prevent automatic compute registration from waiting again after its requested
  pool-allocation epoch has already committed. Existing tasks may resume before
  the registering thread wakes without starving that admission.
- Keep the step-boundary pool-replacement invariant and the existing
  `compute.mode` configuration contract unchanged. Add deterministic coverage
  for the reported resumed-compute interleaving.

## Rust 0.14.1 / Python 0.4.5 unchanged — 2026-09-07

- Correct packaged installation snippets and release links to the current
  coordinated Rust/Python tag. Runtime behavior is unchanged from 0.14.0.

## Rust 0.14.0 / Python 0.4.5 unchanged — 2026-09-07

- Replace the starvation-prone shared Rayon pool with task-private pools.
  Required `compute.mode: "auto"` divides the global thread budget equally
  among working execution-unit tasks and rebalances only between steps;
  pending tasks receive no share. `"isolated"` instead requires a fixed
  `resources.threads` value on every execution-unit task.
- Require execution units used by automatic allocation to opt into the
  `ExecutionUnit::THREAD_COUNT_INVARIANT` contract. There is no 0.13.x
  configuration default or compatibility alias.
- Expose compute mode and isolated task allocations through plan inspection,
  and persist each execution unit's allocation history. Recording formats 7
  and 8 and Python 0.4.5 remain unchanged.
- Add a dashboard Usage section for CPU, RAM, and execution-filesystem disk
  occupation. Remove Alt-Up/Down message scrolling and synchronously mirror
  complete timestamped UI messages to `<execution>/log.txt` in real time.
- Make `active_phases` optional with a run-all default, and add optional
  execution-unit task `active` flags. Inactive units remain in compiled plan
  inspection without running, reuse, output, or identity renumbering.
- Consolidate runtime admission and compute allocation behind one task lease,
  separate execution/phase/task runtime ownership, move reuse policy under
  Runtime, and split the stable Python NPY namespace by responsibility.
- Add `docs/agent-guide.md` for strict JSON authoring, API discovery, and
  downstream-first changes.

## 0.13.11 / Python 0.4.5 unchanged

- Allow changes to `$npy.exclude_streams` when reusing completed phases that
  do not depend on NPY output. Keep exact filter matching for NPY itself and
  its direct or transitive consumers.
- Retain all scientific-input, phase-graph, task-identity, completion, and
  provenance checks. Apply the same comparison to modern and legacy results.
- Cover filter changes, chained reuse, unchanged source receipts, and rejection
  of changed scientific inputs. No Python or recording-format change is needed.

## 0.13.10 / Python 0.4.5

- Correct live ensemble progress to maximum member iteration/target, consistent
  with completion; preserve unknown targets and scientific execution semantics.
- Prevent narrow terminal tables from silently clipping iteration digits.
- Add exact-name `$npy.exclude_streams`, Python `exclude_streams=`, and repeatable
  CLI `--exclude-stream`; excluded chunks are not read or converted.
- Record filters in NPY v2 manifests and reject mismatched conversion reuse.
- Keep recording formats 7/8 and NPY v2, with regression tests and synchronized
  configuration, runtime, UI, Python, setup, and protocol documentation.


## Rust 0.13.9 - explicit phase indices

Breaking configuration update: every study requires `active_phases`, with no
implicit run-all default. Indices follow deterministic dependency order and do
not change task identities. Optional `reuse_from` imports completed prerequisite
outputs after checking captured inputs and completion metadata, including
legacy outputs backed by program snapshots. New task receipts permit chained
reuse. Plan inspection exposes index/selection and phase summaries expose reuse.
Python remains 0.4.4 and recording formats remain unchanged.

This repository coordinates the independently versioned Rust workflow crate
and Python recording reader. Recording-format versions remain independent of
both package versions; see the [compatibility matrix](protocol/compatibility.md).

## Rust 0.13.7 — 2026-09-05

- Expand each `$sweep` alternative recursively, so one base can accompany the
  Cartesian product of independent axes within a variation. Preserve flat
  sweep order, global/local scope, terminal `$cases`, and literal arrays.
- Reject empty/malformed nested selections before publishing a plan and retain
  capacity-overflow errors when concatenating expanded alternatives.

## Rust 0.13.6 — 2026-09-05

- Resolve example Workflow dependencies and runtime macros from crates.io instead
  of local workspace paths.
- Update the PiP integration-test dependency to 4.1.0-alpha.
- Keep runtime APIs, recording formats, macros 0.2.1, and Python 0.4.3 unchanged.

## Rust 0.13.5 and Python companion 0.4.3 — 2026-09-05

**Breaking changes despite the requested patch increments:** typed initialization
dependencies replace raw JSON access; the Python distribution becomes
`scientific-workflow`, imported as `scientific_workflow`, with no old-name aliases.
Python tools require 3.14+ on Linux and a manually installed, activated environment.
Follow the [migration guide](docs/migration-0.13.5.md) before upgrading.

- Adds typed dependency selection, standard-layout project accessors, cached
  whole-series NPY views, and opt-in Python logging/progress reporting.
- Adds true initial/final observations and recording format 8 for that policy;
  periodic-only recordings remain v7, both readers support v7/v8, and NPY stays v2.
- Runs bounded converter processes under the shared study resource budget with
  single-thread native numeric libraries, resumable publication, and pause points.
- Supervises owned Linux process trees, preserves raw logs, validates bounded
  live event frames, and treats logging/renderer failures as execution failures.
- Freezes execution budgets during pause, adds a continuously advancing total
  wall clock, and shows active groups with bounded, scrollable outcome messages.
- Adds a complete dependency pipeline example, synchronized subsystem references,
  installation/migration guides, cross-language tests, and Linux qualification.
- Leaves `scientific-workflow-macros` at 0.2.1 and project schema at 1.

## Rust 0.13.3 and Python reader 0.4.2 — 2026-09-03

- Converts every recorded top-level field into manifest-described NumPy data:
  fixed-shape numeric fields use C-contiguous arrays, changing numeric shapes
  use flat data with offsets and per-record shapes, and all other fields retain
  a lossless canonical-JSON fallback.
- Discovers generic numeric projections inside structured fields, including
  typed tensor envelopes, without adding dependencies on downstream scientific
  crates or relying on NumPy object arrays and pickle.
- Adds verified single-recording and batch reader APIs that reconstruct fields
  exclusively from `manifest.json`, checking member manifests, array headers,
  shapes, offsets, C-contiguity, and SHA-256 checksums before exposing data.
- Publishes the normative manifest-directed NPY v2 dataset contract and updates
  the end-to-end attractor example to consume it through the standard reader.

## Rust 0.13.2 and Python reader 0.4.1 — 2026-09-01

- Makes `$npy` one aggregate task per replicate, covering transitive member
  recordings across every inferred global configuration.
- Publishes converted data at the standard discoverable path
  `<execution>/processed/replicate-NNNNNN` and exposes that path to downstream
  tasks as `processed_directory`.
- Simplifies the attractor plotter to read the batch manifest and C-contiguous
  arrays directly from the standard processed directory.

## Rust 0.13.1 and Python reader 0.4.0 — 2026-09-01

- Adds the standard single-recording `scientific-workflow-to-npy` converter.
  It verifies completed metadata and chunks, publishes fixed-shape numeric
  fields and scientific coordinates as C-contiguous `.npy` arrays, records
  non-convertible fields, and never modifies the raw recording.
- Keeps the core Python reader dependency-free while offering NumPy conversion
  through the `npy` installation extra.
- Adds the reserved task-free `$npy` phase. Workflow synthesizes one converter
  per global configuration and supplies all transitive prerequisite member
  recordings from that configuration.
- Extends the attractor example with `$npy` and makes its plotter consume only
  processed manifests and arrays.

## Rust 0.13.0 — 2026-09-01

This is a breaking parameter-expansion release. It keeps project configuration
at `workflow_schema: 1` and recording format v7, but does not provide a
compatibility alias for the former interpretation of non-unit top-level
`$sweep` values.

- Infers global parameter sweeps from every top-level `parameters.json` value
  not selected as an execution-unit section, then clones the complete phase
  graph for each resolved configuration.
- Keeps execution-unit-section sweeps local, correlates dependency summaries
  by resolved global configuration, exposes them through
  `InitializationContext`, and supplies each program with its resolved config.
- Records resolved project parameters in execution-unit provenance without
  adding user-authored scope, reference, or ordinal syntax.

## Rust 0.12.1 and Python reader 0.3.1 — 2026-08-31

This is a breaking Rust workflow-generation release and the coordinated Python
reader release for recording format v7.

### Rust workflow

- Requires `workflow_schema: 1` in every `wf_configs/study.json`; projects from
  the unversioned 0.11.x grammar have no compatibility alias for an omitted
  schema declaration.
- Exposes immutable, output-free study-plan inspection while keeping runtime
  execution responsible for effects.
- Makes Runtime the owner of lifecycle and progress facts and keeps UI as the
  downstream presentation adapter. The default interactive dashboard and
  redirected plain-output behavior are unchanged for users.
- Adds an explicit opt-out `default-features = false` mode that excludes the
  terminal dependencies and attaches a silent observer.
- Enforces one required study-wide compute budget. External program and Python
  tasks may reserve `resources.threads`; omitted reservations consume one slot.
- Uses one repository Cargo workspace, lockfile, and CI qualification path.

### Recording compatibility and Python reader

- Keeps `scientific-workflow-jsonl` recording format v7 unchanged and publishes
  its normative protocol, strict structural schema, and package compatibility
  manifest together.
- Qualifies Rust writing/reading and Python reading against the same golden
  fixture plus bidirectional cross-language conformance tests.
- Publishes `scientific-workflow-reader` 0.3.1 as the verified, dependency-free
  Python 3.10+ reader. It has no supported writer API.

### Upgrade notes

- Add `"workflow_schema": 1` and a positive top-level `"threads"` value to
  existing study manifests before upgrading from 0.11.x.
- Keep the default Rust feature set to preserve all existing dashboard and
  plain lifecycle output. Disable default features only when intentionally
  selecting silent/headless execution.
- Recording consumers should continue accepting only the format versions
  listed in `protocol/compatibility.json`; package versions do not replace the
  recording-format marker.
