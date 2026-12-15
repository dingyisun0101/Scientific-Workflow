# Backend-managed CPU and mixed execution

This development branch additionally supports `BackendManagedNativeCpu`; the
published 0.18.1 version number alone does not establish this capability.

Backend-managed numerical models declare `ComputeRequirement::BackendManaged`.
This replaces the test branch's CPU-specific `ExclusiveCpu` name; the CPU policy
and whole-visible-capacity requirement remain intact. Normal `WorkflowPool` units
retain their task-private Rayon allocation and invariance contract.

`BackendManagedNativeCpu` declares CPU-only native worker ownership under a
fixed task-local grant. Workflow invokes calls directly and supplies
`CpuAllocation(capacity)`, with no task-private Rayon pool or GPU token. The
backend must enforce that capacity, including its caller, and retain a clone of
the opaque token through prepared plans and resident allocations. Sharing a token
never grants additional capacity. Every call must join its work before returning.

In isolated policy, the task's required `resources.threads` is its fixed grant.
In auto policy, an explicit task request is accepted or capacity defaults to one;
native grants never resize between steps. Both the task request and a native
study's total budget must fit process-visible capacity. Concurrency declarations
may be larger: admission queues tasks until their fixed grants fit. Fixed native
and isolated tasks share the existing study budget; automatic Workflow-pool tasks
remain governed by their existing admission/rebalancing rules. Actual retained
grants remain visible in allocation provenance until the final owner drops.

This requirement supplies native CPU execution only, even when the global policy
admits mixed execution for other tasks. A native adapter must reject JIT/device
entry; use the existing whole-set `BackendManaged` requirement for that capability.
Workflow imports no backend implementation types and creates no numerical pool.

The operational setting belongs in runtime.json, alongside allocation policy:

```json
{"compute":{"mode":"auto","execution":{"mode":"mixed","require_gpu":true,"gpu_memory_limit_bytes":1073741824}}}
```

Omitting execution selects CPU. Mixed execution may specify a stable `gpu_device`
identity; the numerical adapter validates its meaning. Config rejects unknown
fields, empty/whitespace device identities, GPU fields in CPU policy and zero limits.
Scientific values, representation defaults and observation schedules keep their
existing owners.

InitializationContext supplies a CPU token and optional GpuAllocation. Retain both
through all numerical allocations, including replicas and caches. The initial
combined grant excludes other active-study tasks/replicates by reserving the whole
CPU set and the visible accelerator envelope. One GPU is selected by the adapter.
This is an authority-local admission contract, not OS isolation or device-memory
reservation against unrelated processes/engines. GPU sharing and independent
per-device concurrency are outside this first generation.

An adapter records BackendEnvironment after successful runtime initialization.
Implementation version, actual initialized identities and fallback reasons then
accompany compute provenance on initial/final/failure publication. Device facts
report initialized eligibility; numerical prepared plans own actual operation
placement. Recording facts twice is allowed only when identical.

Every scientific advance still completes bounded backend work before returning.
Workflow owns cancellation, recording, durability and scheduling. It imports no
staged or CubeCL types; clients and dashboards keep their lightweight dependency
graphs. The staged consumer qualifies real GPU tasks through the detached engine,
local socket and verified recording reader. No live provider or stress qualification
is implied.

## Test-branch qualification, 2026-11-30

The all-feature Rust workspace passed 190 checks (two existing tests remain
ignored), strict Clippy, formatting, documentation validation, package source
listing and all nine supported feature selections. Protocol/client/dashboard
dependency isolation remains intact. The installed Python companion passed 49
reader/converter checks and four local HTTPS storage/fault checks. The nested
global-prefix pipeline retained verified processed readback after its interpreter
and workspace were removed. All 16 engine/campaign/capture cases passed across
the main run and a corrected-path rerun of its dashboard helper; the initial
shared-build-path harness error remains in the evidence. Real CUDA engine qualification and the immutable
source/log evidence are maintained with the PiP staged consumer on its
`codex/scalar-preparation-test` branch, in staged-compute's GPU qualification report.
