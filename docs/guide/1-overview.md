# 1. Overview

A study declares science, operational policy, and parameter values separately.
Workflow validates the complete graph, captures its execution closure, and starts
an independent engine. Linked Rust execution units own numerical algorithms and
state. External tasks own domain-specific preparation and analysis. Workflow owns
compute admission, dependencies, observations, recording, and durable receipts.

A campaign contains ordered studies and completes one entire study before starting
the next. Parallelism exists inside the active study only.

The input folder is immutable to execution. The configured destination owns the
captured inputs, structured outputs, lifecycle journal, and retention evidence.
The local workspace is disposable, bounded working storage. Clients consume the
engine socket and may attach or disappear freely.

Continue with [installation](2-installation.md) and [the first study](3-first-study.md).
