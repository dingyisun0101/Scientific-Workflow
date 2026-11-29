# 2. Installation

Use Linux, Rust 1.97+ and Python 3.14+. Runtime, client, protocol and tools are
features of one Rust package; the attribute macro remains an implementation dependency.

```sh
cargo add scientific-workflow@0.18.1
cargo install scientific-workflow --version 0.18.1 --features cli,dashboard --bins --locked
```

For a client or dashboard that excludes the engine, disable default features;
see the [feature matrix](../migration-0.18.md). Scientific model runners retain
ordinary default features and register execution units themselves. The generic
controller needs `--runner` when those models live in another executable.

Install the coordinated Python 0.7.2 native companion with the `npy` extra.
The Linux x86_64 portable wheel requires glibc 2.28+; a source build requires Rust
1.97+. Use the verified release assets if PyPI publishing is pending. Source setup:

```sh
cargo build --workspace --features scientific-workflow/full --locked
python3.14 -m venv /tmp/workflow-env
/tmp/workflow-env/bin/python -m pip install './python[npy]'
```

The Python bridge is built from the same Rust package with its `python` feature.
Activate the intended environment before resolving a system-managed Python task;
Workflow captures the resolved interpreter and packages before execution. See
[development setup](../setup.md) and [package migration](../migration-0.18.md).
