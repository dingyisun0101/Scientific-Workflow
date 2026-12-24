# Workload results for study schema 3

Task receipt v4 adds the workload kind `calculation`. Its `execution_unit`
identifier is the stable registration key. Each member has an identity and a
verified artifact set containing `result.json`. The member summary includes the
lowercase SHA-256 of those exact bytes as `sha256`. The envelope includes
the task identity in `task` and the zero-based member slot in `index`. The result envelope identifies
`scientific-workflow-calculation.v1`, the workload key in `workload`, member identity in `member`,
seed requests in `seeds`, resource evidence in `compute` and the typed JSON result in `value`. It has no scientific iteration. Preserve
separate member identities even when the workload shares preparation. A completed
receipt covers all member files and the captured task inputs. Reject malformed
or incompatible receipts. A result by itself cannot authorize reuse.

Simulation records retain their wire kind `execution_unit`, typed observation
streams, member coordinates and recording v7/v8. A task selector is part of
authored configuration. Its spelling is independent of the recording wire kind.
NPY v3 consumes trajectory records only. Never synthesize a one-element time axis
to turn a calculation into a trajectory. Historical recording and NPY readers
remain available. External programs and their output directories retain their
own contract.

A single-result dependency must match exactly one source in the allowed
replicate and configuration. Verify the selected artifact before decoding.
Readers of a complete stream verify through EOF. Checkpoint recovery is an
explicit model capability. A terminal sample alone provides no restart guarantee.
