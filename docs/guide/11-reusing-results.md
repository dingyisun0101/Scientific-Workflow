# 11. Reusing results

Recovery is task-granular. Only a successful current-format receipt whose captured
scientific inputs, software, and committed output checksums match can be reused.
A failed phase may still contain compatible successful siblings. Active tasks
with absent/incompatible receipts rerun from their beginning; inactive prerequisite
phases require valid complete results. Scientific checkpoint continuation is a
separate model capability.

Set runtime policy with an explicit tagged source:

```json
{"reuse_from":{"kind":"run","run_id":"20261128T174205.123456789Z","execution":"executions/study/20261128T174206.123456789Z/raw"}}
```

The optional source `storage` overrides the current destination. Local working
sources use `{"kind":"local","execution":"/absolute/execution/raw"}`.
The run form reconstructs bounded metadata and lazy artifact views even when its
original workspace has disappeared. New runs retain references to reused data;
sealing another run must not delete shared content still referenced here.

Operational policy can change without changing scientific compatibility. Actual
software, data, schema, observations, parameter values, seed scope, and applicable
conversion selection must match. UTC IDs never define scientific identity.

Sealed raw output is deliberately unavailable; regenerate it. Processed products
and reproduction inputs remain readable. Use the registry as a derived index,
and authoritative manifests/receipts to establish availability and integrity.
