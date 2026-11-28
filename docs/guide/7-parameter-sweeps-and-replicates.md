# 7. Sweeps and replicates

`parameters.json` is the single source of scientific values. A `$sweep` outside a
registered unit's section expands the whole protocol; a local `$sweep` inside
that section varies its unit while sharing applicable preparation. Sweeps expand
before execution and never depend on runtime queue order.

`study.json.replicates` is a positive integer. Each replicate executes the graph
with its own deterministic seed scope. Admission belongs in runtime policy:
`replicate_scheduling` is sequential or parallel and `replicate_failure_policy`
is fail_fast or finish_all. All active tasks still share the study's global budget.

`InitializationContext.member_seed(member,purpose)` and `shared_seed(purpose)`
derive named streams within the task. `group_seed(group,purpose)` explicitly
shares a stream across tasks in the same study/replicate. Changing UTC run ID,
start time, allocation, or scheduling cannot change streams. Equal seeds alone
do not establish equal prepared input; declare content assertions for that.
