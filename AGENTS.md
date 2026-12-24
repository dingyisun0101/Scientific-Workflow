# Scientific Workflow maintenance

The current upgrade is a fully breaking generation. For schema 3 read
`docs/workload-architecture.md` and `docs/workload-refactor.md` first. Read `docs/target-architecture.md`
and the owning subsystem's `api.md` before changing a boundary. Application-facing
instructions live in `docs/AGENTS.md`; keep them synchronized with implementation,
examples, protocols, and migration guidance.

Keep scientific algorithms in application-owned execution units. Physics in
Parallel is a numerical dependency, not a scheduler or storage layer. Preserve
state ownership, observation semantics, deterministic seeds, and verified decoding.

Configuration has three owners: `study.json` for scientific intent and graph,
`runtime.json` for global operational policy, and `parameters.json` for resolved
scientific values. Phase/task budgets, environments, timeouts, and concurrency
remain beside their declaration. Config is the sole authored-configuration parser;
reject duplicate keys, unknown fields, old schema generations, and ambiguous input.
Do not introduce compatibility aliases or old-layout fallbacks.

Authored study and campaign folders are input-only. Capture the reproduction
closure before execution and execute captured software and data. Credentials stay
in external profiles. Build files, sockets, caches, spools, and results belong
outside the input tree. Operational UTC identities must never affect seed streams.

The engine owns execution and durable facts. Every run records status and lifecycle
history without a viewer. All live controller and dashboard communication uses the
versioned local socket. A dashboard is independently attachable and disposable;
closing it cannot stop the engine. A stale durable running status is not liveness.

Campaigns execute complete studies strictly in series. Every study owns its budget;
parallelism exists only within the active study. Successful tasks commit their
outputs and receipts individually. A failed phase must not erase successful sibling
receipts. Reuse requires compatible scientific inputs and verified committed data.

Backend adapters own transport and publication, not scientific retention meaning.
An upload is successful only after authoritative verification. Apply bounded local
buffering and backpressure; never publish success for local-only remote output.
Artifact consumers use verified references and protected local materializations.

Sealing verifies the reproduction closure and declared processed products, commits
preservation evidence before removal, protects shared dependencies, and journals
recoverable deletion progress. Full scientific reproduction is optional and uses
study-defined comparisons. Preserve original execution history and distinguish
outcome, liveness, and current artifact availability.

Expose public and peer APIs only through module roots. Keep implementation children
private. Lower domains own their host ports; avoid coordinator imports and cycles.
Python's native bridge consumes the public Rust SDK and shares storage verification.
Clients and dashboards depend on protocol contracts independently of the engine.

Test changed contracts with meaningful failure cases. Run the scientific regression
suite, socket and campaign integration, storage conformance and fault tests, Python
readers/converters, package checks, formatting, linting, and documentation checks.
Qualify Python capture with both venv and global-prefix layouts; frozen runtimes
must retain nested search entries when automatic site initialization is disabled.
Use isolated temporary test destinations. Record whether a provider was tested
through its local API emulator or a real account; do not imply live validation.

Maintain one public feature-selected `scientific-workflow` package and the allowed
procedural macro helper. Client/protocol/dashboard-only builds must exclude the
execution/storage/numerical stack when defaults are disabled. The Python extension
also builds through the main package. Coalesce bounded telemetry off scientific
stepping; never put full-state serialization or file/provider I/O under the shared
status lock. Lifecycle/receipt/final publication durability must remain intact.

Native CPU backend units may use fixed task-local `BackendManagedNativeCpu`
admission. Keep their CPU token through the final numerical owner, bypass
Workflow Rayon, supply no GPU token, and reject native-study budgets exceeding
visible capacity. Preserve the existing whole-set `BackendManaged` JIT/device
contract. Observation serializers must obey record limits before buffer growth;
all due streams stage failure-atomically before submission. Small batches stay in
bounded memory and larger batches may use Persistence-owned private spill.
