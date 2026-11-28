# 9. Python analysis

Install the companion with its optional NumPy extra. Python tasks use captured
snapshots and shared artifact verification through the native Rust bridge.

```python
from scientific_workflow import TaskContext
ctx = TaskContext.from_env()
settings = ctx.parameters("analysis")
output = ctx.output_directory
inputs = ctx.input("dataset")
for chunk in inputs.artifact().chunks():
    consume(chunk)
```

`ctx.dependencies` supplies typed prerequisite views. `RecordingReader` accepts
a local recording directory or an `ArtifactSet`; a remote reader has no local
`directory`. Consume through EOF to verify complete content. `open_run(storage,
run_id)` opens authoritative inventory independently of a live engine.

For path-based libraries, keep the materialization context alive for the whole
read, including any NumPy mmap lifetime:

```python
with inputs.materialize(cache="/absolute/cache", max_bytes=100_000_000) as lease:
    process_files(lease.path)
```

Selection preserves logical paths, enforces the byte limit, and removes the local
view when released. Active reader/materialization leases protect raw objects from
sealing. `$npy` converts verified completed recordings into version-3 datasets.
NPY conversion preserves observation meaning and never supplies scientific
acceptance tolerances. Use reporting helpers for progress; do not build another
scheduler or socket server inside analysis code.
