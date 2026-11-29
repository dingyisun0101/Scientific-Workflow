# Workflow 0.18.1 qualification — 28 November 2026

This patch retains the unified Cargo features and asynchronous journal from 0.18.0.
It fixes frozen Python search paths for global-prefix installations. Python 0.7.2
is the coordinated native companion; public APIs and scientific formats are unchanged.

The original release CI passed Rust, Python and all 20 engine/storage integration
cases, then failed the complete scientific pipeline: its site-packages directory
was inside the standard library. Capture copied that directory but omitted the
corresponding search-path entry. Since frozen Python uses `-S`, it could not import
the companion. Venv-backed qualification did not cover this layout. Nested entries
are now explicitly rebased to their frozen location without copying files twice.
The prerequisite error also reports the correct stable companion range, 0.7.

The new complete regression builds a disposable prefix with nested site-packages,
runs the registered four-phase pipeline, verifies exact iterations 0–5 and values
7–12, checks authored input immutability, seals nine raw keys and verifies the
processed summary after removing both workspace and selected interpreter. It runs
in CI and complements the existing venv NPY regressions.

Final qualification and publication results follow below after verification.
