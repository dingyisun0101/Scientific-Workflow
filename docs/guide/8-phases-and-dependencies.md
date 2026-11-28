# 8. Phases and dependencies

Declare a nonempty ordered phase map in study.json. `after` names prerequisite
phases. Workflow validates the graph and correlates global configurations,
replicates, and producing tasks. A phase may contain linked execution units,
programs, Python tasks, or the built-in `$npy` conversion.

The dependency API exposes typed program, member-recording, and converted-data
views. A portable `ArtifactLocator` identifies `{storage,run_id,prefix}`;
`artifacts()` opens the verified immutable subtree. Use its readers for large
remote data. Path-based tools require an explicit bounded materialization lease.
Legacy local directory views remain valid for local working dependencies, but
are not a portable storage address.

Prepared scientific input belongs in the producer's artifacts. Mark input needed
for replay as `reproduction`, and declare `shared_inputs` when producers must
agree on actual bytes. Never rewrite authored parameters with generated paths.
Successful task receipts commit individually after authoritative output checks;
a failed sibling does not erase them.

See the [dependency pipeline](../../examples/dependency_pipeline/README.md) for
simulation → conversion → Python analysis, and [reuse](11-reusing-results.md).
