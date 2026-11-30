# Backend-managed CPU qualification

The coordinated test branch adds `ExecutionUnit::COMPUTE`,
`ComputeRequirement::ExclusiveCpu` and `InitializationContext::cpu_allocation()`.
An opaque `CpuAllocation` retains actual admission and allocation reporting until
the last backend owner drops. Units synchronize their backend work before returning;
Workflow owns scheduling, cancellation, observations, receipts and durability.
There are no CubeCL or staged dependencies in Workflow.

Study rejects a partial process CPU budget or partial isolated task allocation
before initialization. Backend-managed units bypass Rayon and do not participate
in private-pool resizing. Existing native units retain their configured pool policy
and thread-count-invariance contract. CPU capacity is not a strict OS worker limit.
GPU/VRAM admission and math-owned device serialization remain future work.

Source qualified: `85fc7b2f4e7d8c70ed27d14877e6c92cd09fa309` on `codex/staged-compute-integration-test`.
This is a coordinated test-branch upgrade, not a newly published release.

| Check | Result |
| --- | --- |
| Default Workflow regression | 159 unit, 18 public API and 3 documentation tests passed |
| All-feature workspace regression | 184 tests including documentation passed |
| Captured NumPy handoff/reuse | 2 additional integration tests passed |
| Installed current Python wheel | 49 reader/converter/context tests passed |
| Detached engine, socket, campaign, recovery and sealing | 16 tests passed |
| TLS storage retry/outage/delete-failure emulator | 4 tests passed |
| Native Drive storage | Local API emulator passed; no live account used |
| Captured Python pipeline | Nested site-packages passed; processed readback after workspace/interpreter removal passed |
| Feature matrix | All nine selections compiled; protocol/client/dashboard excluded execution and numerical packages |
| Quality gates | Strict Clippy, formatting, Rustdoc and documentation links passed |

The external staged consumer separately exercises real CubeCL CPU kernels in both
precisions, independent tasks and snapshots, active cancellation and truthful
failure recordings. Its numeric policy and observation cadence remain application
owned. Performance, stress and GPU qualification were not performed.

The adjacent JSON stores source identity, counts and detailed log hashes. Disposable
build/test output stays outside authored inputs and is not part of this source tree.
