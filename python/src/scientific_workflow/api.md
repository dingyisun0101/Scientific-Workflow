# Python API — 0.8.0

## Basic API

Top-level exports: RunClient/ProtocolError, TaskContext/TaskContextError,
ArtifactRef/Artifact/ArtifactSet/RunArchive/MaterializationLease/open_run,
RecordingReader/open_completed_recording, StateField/StateRecord/StateSeries,
and recording decoder/integrity errors. Python requires 3.14+ and the compiled
_native extension; artifact transport shares Rust's verified public SDK.

## Advanced API

context supplies immutable resolved parameters and output paths; dependencies
supplies typed program/member/NPY views with portable artifacts() selection.
reporting supplies task progress/log/control checkpoints. npy supplies verified
conversion and fixed/ragged/numeric series. RecordingReader accepts a local path
or ArtifactSet; remote directory is None. Consume artifact chunks through EOF.
Materializations require a byte bound and a live lease through all mmap users.
RunClient status/events/wait/pause/resume/cancel use socket protocol 1. A client
never owns engine lifetime. Event cursors reconnect without changing run identity.

## Example

```python
from scientific_workflow import open_run, ArtifactSet
archive = open_run(storage, run_id)
inputs = ArtifactSet(archive, "inputs")
with inputs.materialize("/absolute/cache", 1_000_000) as lease:
    inspect_files(lease.path)
```

## Not API

Private native bindings and underscore modules, direct CAS/provider path parsing,
a separate storage implementation, or old project-module imports. No aliases
bridge the breaking 0.8 generation. See the migration and current Python guide.

## Workload results

Call `dependencies.calculations().in_phase("prepare").one().result()` to
read a verified JSON value. Use `recordings().one().latest(stream, field)`
for one value or iterate `series(stream, field)` to the end for verified
iteration and value pairs. The same phase, task, registration key and
member filters apply to both forms. No calculation participates in NPY
trajectory conversion. See the [result contract](../../../protocol/workload-results.md).
