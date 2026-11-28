# Run layout

Operational IDs are UTC nanosecond timestamps, for example
`20261128T174205.123456789Z`; `-0001` is added only on collision. IDs do not seed
science. Each run manifest maps stable logical keys to content-addressed objects.

```text
destination/
├── objects/<sha256>             immutable data, shared between runs
├── <UTC-run-id>/
│   ├── reservation.json
│   ├── manifest.json           authoritative inventory, roles, removed keys
│   ├── records/                status, ordered events, task/member evidence
│   ├── records/seal-preservation.json  committed before seal removal
│   ├── records/seal-deletions.json     recoverable seal progress
│   └── seal.json               final retention receipt
├── registry/<UTC-run-id>.json   rebuildable derived index
├── pins/                       publication ownership
└── writers/                    publisher health records
```

Manifest artifact keys preserve this logical tree (materialize a selected subtree
to obtain ordinary files):

```text
inputs/                         exact authored input hierarchy
reproduction/
  effective-inputs/             captured execution bindings
  software/                     runner, declared helpers
  libraries/                    captured linked libraries
  python/                       resolved interpreter and import environment
  external-inputs/<name>/        streamed/captured named data
  environment/                  numerical values and capture metadata
executions/study/<UTC>/raw/
  replicate-000000/task-000000/  bookkeeping, members or program artifacts
  processed/                    converted data (logical subtree)
reuse/<source-run>/             retained reused closure when applicable
```

Campaign inventories bind member runs under `executions/<member>/<member-run>/`;
member authoritative runs also remain individually inspectable. Each study retains
its own complete graph and budget. Local workspaces additionally contain launch
specification, socket, engine lock, engine.log, and bounded working views. Verified
`.wf-object` pointers can replace evicted data; they are not raw scientific files.
Never edit them or infer destination paths from them. Read through artifact APIs.

Task `workflow-result.json` uses result v3, input snapshots use inputs v1, member
recordings use recording v8 (readers also support v7), and NPY uses v3. Explicit
artifact roles govern sealing; directory names alone do not establish retention.
