# 2. Installation

Use Linux, Rust 1.97+ and Python 3.14+. Runtime, client, protocol and tools are
features of one Rust package; the attribute macro remains an implementation dependency.

```sh
cargo add scientific-workflow@0.20.1
cargo install scientific-workflow --version 0.20.1 --features cli,dashboard --bins --locked
```

For a client or dashboard that excludes the engine, disable default features;
see the [feature matrix](../workload-architecture.md). Model runners use native
registration by default. Add `--features staged-suite` to the `cargo add` command
to include the staged adapter. The generic controller needs `--runner` when
models live in another executable.

Install the Python 0.8.0 native companion from the
[release assets](https://github.com/dingyisun0101/Scientific-Workflow/releases/tag/v0.20.0)
or build from a checkout of `v0.20.1` with the following commands.

```sh
cargo build --workspace --features scientific-workflow/full --locked
python3.14 -m venv /tmp/workflow-env
/tmp/workflow-env/bin/python -m pip install './python[npy]'
```

The Python bridge is built from the same Rust package with its `python` feature.
Activate the intended environment before resolving a system-managed Python task;
Workflow captures the resolved interpreter and packages before execution. See
[development setup](../setup.md) and [package migration](../migration-0.18.md).
