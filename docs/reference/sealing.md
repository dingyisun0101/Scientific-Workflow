# Sealing and scientific reproduction

Use the standard operation after terminal execution has declared processed
products. `STORAGE_JSON` may be a runtime file or standalone storage object.

```sh
workflow seal STORAGE_JSON RUN_ID /absolute/maintenance-work
workflow seal STORAGE_JSON RUN_ID /absolute/maintenance-work --apply
workflow seal STORAGE_JSON RUN_ID /absolute/maintenance-work --apply --reproduce
workflow reproduce STORAGE_JSON RUN_ID /absolute/maintenance-work
```

Preview verifies the capture closure and processed products and returns exact raw
removal and shared-content retention inventories. Apply acquires exclusive
maintenance ownership, excludes live readers/materializations, commits preservation
evidence before any removal, journals deletion progress, and writes a final seal
receipt. A campaign seals its owned member namespaces before releasing its final
shared references; every member must satisfy preservation requirements. Interrupted sealing resumes its recorded plan. Repeating a completed seal
reverifies retained data. Original outcome/history remain intact; retention and
execution outcome are separate facts.

Raw logical keys become unavailable even when their content blob must remain for
another run. Shared references and live publication pins protect those objects.
Only verified, matching local caches on the recorded host are cleaned. Same-host
stale ownership is recovered using process identity; ambiguous foreign-host
ownership fails safely and needs operator investigation. Do not manually steal a
lease from a possible live process.

Ordinary sealing verifies preservation and integrity; full scientific reproduction
is explicitly requested. A study declares a verification program or Python task:

```json
{"verification":{"python":{"script":"scripts/compare.py","environment":{"manager":"system"}},"criteria":{"relative_tolerance":0.000001}}}
```

The comparator receives paths in `WORKFLOW_REFERENCE_PRODUCTS_PATH`,
`WORKFLOW_REPLAY_PRODUCTS_PATH`, and `WORKFLOW_COMPARISON_CRITERIA_PATH`.
Product descriptors contain portable artifact locators. It must print one JSON
object with boolean `passed` and may include scientific measurements. Workflow
uses the supplied criteria without inventing tolerances. A failed comparison
prevents deletion. Captured runner, effective inputs, software, and numerical
environment are used even if authored files have changed. Successful replay raw
results are sealed too. The current replay software materialization limit is
8 GiB; comparison channels are 8 MiB each and comparison timeout is 300 seconds.

Retain scientific preparation artifacts as reproduction inputs. A recipe or seed
is sufficient only when the study's reproducibility contract establishes that it
regenerates the required input. Sealed raw results must be regenerated for later
raw-only analysis; processed products and complete reproduction evidence remain.
