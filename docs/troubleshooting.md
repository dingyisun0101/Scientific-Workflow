# Troubleshooting

| Symptom | Action |
| --- | --- |
| Unknown field or workflow_schema 1 or 2 rejected | Follow migration.md; split runtime policy and upgrade to schema 3. |
| Unknown calculation or simulation in generic CLI | Supply the executable that links that registration with --runner. |
| Start succeeded but science failed | Read actual wait outcome and durable failure/event evidence. |
| Dashboard disappeared | Attach another to the same socket; engine ownership is independent. |
| Socket unavailable, durable status says running | Treat it as a stale observation; inspect engine.log and recover committed tasks into a new run. |
| Storage safety gate closed | Restore transport/credentials/capacity, wait for health, then explicitly resume. |
| Workspace capacity exceeded | Increase the external workspace budget or reduce chunk/task working size; named remote inputs can stream. |
| Readback or checksum failure | Preserve evidence and repair the source/provider; never relabel corrupted objects as committed. |
| Seal refuses active consumers | Release managed readers and materialization/mmap leases before retrying. |
| Seal sees foreign-host owner | Investigate the original host/process; do not steal live ownership. |
| Raw artifact was sealed | Regenerate it from captured science; retained processed products remain available. |
| Python import _native fails | Rebuild/install the wheel for Python 3.14+; a source-only PYTHONPATH is insufficient. |
| Python environment too large for capture | Select a smaller task environment or increase workspace; declare all needed packages. |

The HTTPS endpoint must implement the writable [object API](reference/storage.md).
Drive credentials and OAuth permissions are external operational prerequisites.
A captured environment reproduces software/data, not unavailable hardware, drivers,
external services, or undeclared dependencies. Validate scientific comparisons on
the intended execution platform.
