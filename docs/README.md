# Documentation

This checkout implements [study schema 3](workload-architecture.md) and campaign
schema 1. Start with the [oscillator](../examples/oscillator/README.md), the
[authoring guide](guide/5-scientific-models.md) and the [migration steps](migration.md).
The [decision record](workload-refactor.md) explains the twelve design choices.
Use Rust 0.21.0 with Python 0.8.0. See the [release checks](tests.md#workload-upgrade).

[Project templates](../rust/src/project/api.md) and [command examples](guide/10-running-and-monitoring.md#linked-projects) cover the one-command launch path.

1. [Overview](guide/1-overview.md)
2. [Installation](guide/2-installation.md)
3. [First study](guide/3-first-study.md)
4. [Configuration](guide/4-project-configuration.md)
5. [Scientific models](guide/5-scientific-models.md)
6. [State and recording](guide/6-state-and-recording.md)
7. [Sweeps and replicates](guide/7-parameter-sweeps-and-replicates.md)
8. [Phases and dependencies](guide/8-phases-and-dependencies.md)
9. [Python](guide/9-python-analysis-and-visualization.md)
10. [Running and monitoring](guide/10-running-and-monitoring.md)
11. [Reuse](guide/11-reusing-results.md)
12. [AI-assisted studies](guide/12-ai-assisted-studies.md)

Use [migration.md](migration.md) for this breaking upgrade. Earlier versioned
migration documents are historical. See [module ownership](target-architecture.md),
[output layout](reference/output-layout.md), [storage](reference/storage.md),
[sealing](reference/sealing.md), [tests](tests.md), [setup](setup.md),
[examples](examples.md), and [troubleshooting](troubleshooting.md).

[Cargo features and package migration](migration-0.18.md) · [Release qualification](patch-0.18.1-validation.md) · [Registry retirement plan](crate-retirement-plan.md)
