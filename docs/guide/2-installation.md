# 2. Installation

Use Linux, Rust 1.97 or newer, and Python 3.14 or newer. The Rust release can be installed from crates.io:

```sh
cargo add scientific-workflow@0.17.1
cargo install scientific-workflow-cli --version 0.1.0 --locked
cargo install scientific-workflow-dashboard --version 0.1.0 --locked
```

Download the coordinated Python 0.7.0 companion from the
[v0.17.0 release assets](https://github.com/dingyisun0101/Scientific-Workflow/releases/tag/v0.17.0),
verify SHA256SUMS, then install with
`python -m pip install 'scientific_workflow-0.7.0-cp314-abi3-manylinux_2_28_x86_64.whl[npy]'`.
PyPI upload awaits its publishing credential. Linux x86_64 wheels require glibc
2.28+; building the source distribution requires Rust 1.97+. A source checkout can also build/install the controller and dashboard:

```sh
cargo build --workspace --locked
cargo install --path cli --locked
cargo install --path dashboard --locked
python3.14 -m venv /tmp/workflow-env
/tmp/workflow-env/bin/python -m pip install './python[npy]'
```

Building the Python package compiles its Rust native bridge with maturin. Activate
the intended Python environment before resolving a `manager: "system"` task.
Workflow captures the resolved interpreter and package paths before execution.

A scientific application links the core crate, Serde, and its numerical libraries,
registers execution units, and calls `scientific_workflow::run(Path::new(...))`.
The generic CLI needs `--runner` for models registered in another executable.
See [setup](../setup.md) for development and package checks.
