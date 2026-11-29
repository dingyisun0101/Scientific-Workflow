# Retirement plan for the fragmented Cargo packages

Requested on 28 November 2026. This document is a plan; it does not authorize or
perform registry deletion or yanking. Continue publishing `scientific-workflow`
and the permitted standalone `scientific-workflow-macros` implementation only.

## Why deletion is blocked

A local Cargo.lock controls the selected versions for that checkout. Removing it
or updating it cannot change the dependency declarations already published to
crates.io. The registry's deletion check examines dependencies across historical
published versions, including yanked versions; it does not filter to the newest
release. Its current implementation rejects every crate with a reverse dependency.
See the [registry deletion implementation](https://github.com/rust-lang/crates.io/blob/main/src/controllers/krate/delete.rs),
especially `RevDep::for_crate`, and [Cargo's yank semantics](https://doc.rust-lang.org/cargo/commands/cargo-yank.html).

In addition to having no reverse dependencies, deletion requires direct owner
permission and either an age under 72 hours or the registry's single-owner and
monthly-download conditions. The checked implementation currently uses 1,000
downloads per month, with age rounded to 30-day periods. Recheck the actual
confirmation page before any action; these service conditions can change.
Deletion removes the whole crate, not just an old version, and can break local
lockfiles and reproduction captures that still need its downloadable archive.
Yanking keeps archives and existing locks usable, but does not remove deletion
blockers and can prevent fresh resolution of dependent historical crates.

## Audited family graph

The public reverse-dependency API was read on 28 November 2026. Its results are a
[retained current/latest-dependent view](crate-retirement-inventory.json); the registry deletion query additionally includes
historical versions. This is the observed graph, not an assertion that future
third-party users cannot appear:

| Package | Observed dependents | Treatment |
| --- | --- | --- |
| `scientific-workflow-cli` | none | Leaf deletion candidate after migration, inventory and separate approval |
| `scientific-workflow-dashboard` | none | Leaf deletion candidate after migration, inventory and separate approval |
| `scientific-workflow-client` | Workflow 0.17.1, CLI 0.1.0, dashboard 0.1.0 | Blocked by retained published history |
| `scientific-workflow-protocol` | Workflow 0.17.1, client 0.1.0 | Blocked by retained published history |
| `scientific-workflow` | ecological-state-toolkit 0.16.0, general-lotka-volterra-rs 0.21.0, CLI 0.1.0 | Retain; publish consolidated 0.18 here |
| `scientific-workflow-macros` | Workflow 0.17.1 | Retain by design; also used by 0.18's `macros` feature |

Deleting the CLI and dashboard would remove their edges, but **would not unblock
client or protocol deletion**: old Workflow versions still require them. A new
Workflow release cannot rewrite those old manifests. Deleting the main Workflow
crate to get around this would remove the maintained package and break published
scientific libraries; it is not part of this plan. There is no owner-side
individual-version deletion procedure to use as a shortcut.

## Execution order

1. Publish and verify consolidated Workflow 0.18 and its coordinated Python build.
   Check that its normal dependency graph contains no old client/protocol packages
   and that feature-only clients/viewers do not pull in the runtime.
2. Identify maintained consumers, migrate common SDK layers first, then work outward
   toward scientific runners and dispatchers. Release in dependency order, update their
   lockfiles, and rebuild/capture the new scientific runner. Keep historical release
   archives, checksums, source tags and any environments required for reproduction.
3. Replace installation guidance with feature-selected `scientific-workflow` commands.
   Treat the old names as retired. Do not publish additional fragments. Do not yank
   old versions merely to hide them: this does not resolve the deletion constraint.
4. Before leaf deletion, inventory owners, all versions, downloads, reverse
   dependencies, external installation/CI references and archive/reproduction users.
   Save exact archives/checksums and a dated report. Check the registry eligibility
   page again and present the exact CLI/dashboard deletion set for approval. A
   local archive is not a substitute for preserving other users' locked builds.
5. After approval, delete only eligible obsolete leaves, one at a time, through the
   registry owner interface. Re-query dependents after each operation. Keep the
   blocked client/protocol archives available with their historical dependencies.
6. If removing those blocked names remains a requirement, prepare an exceptional
   removal request for crates.io maintainers explaining the graph and preservation
   implications. Do not send it without explicit instruction and do not promise an
   exception. Otherwise leave these historical archives retired in place.

The practical result is one maintained feature-selected crate plus its macro
helper. Physical deletion of every old name is conditional on registry policy
and preservation of the published ecosystem; migration alone cannot guarantee it.
