# Rust public API map

| Module root / package | Public responsibility |
| --- | --- |
| scientific_workflow | run, check, start, RunHandle, WorkflowError; open_run, reproduction and seal facades; ordinary unit types |
| study | immutable StudyPlan and borrowed plan summaries |
| campaign | CampaignPlan load/check and ordered intent |
| task | ExecutionUnit, InitializationContext, TaskContext and typed dependencies |
| state / observation | canonical model state, schemas, member views and observation meaning |
| persistence | verified recording readers and payload decoders |
| artifact | StorageLocation, ArtifactLocator/Ref/Set, RunArchive, protected materialization |
| provenance | reproduction integrity reports |
| registry | derived query/rebuild records |
| seal | preview/evidence/report contracts and ReproductionRunner port |
| scientific-workflow-protocol | framing, requests, events, status and version |
| scientific-workflow-client | socket RunClient |

Engine, runtime, storage transports and workspace implementation are private.
Public and crate-private peer exports pass through owning roots; implementation
children are private. Scientific applications should not depend on internal paths.
The Python native bridge consumes the same public artifact SDK.
