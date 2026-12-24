# Examples

- [Oscillator](../examples/oscillator/README.md) runs a typed preparation and a trajectory with native, staged-only and mixed builds.
- [Standalone study](../examples/standalone_study/README.md): a minimal linked model,
  split configuration, headless execution, and remote-capable recording.
- [Dependency pipeline](../examples/dependency_pipeline/README.md): preparation,
  dependent simulation, built-in NPY, and Python processed products.
- [Attractor](../examples/attractor_2d/README.md): application-owned numerical science
  using Physics in Parallel and Workflow observation/recording.

Example destinations default to separate /tmp/workflow-examples subfolders. Copy
inputs and override runtime storage/workspace for deployment. Inputs are unchanged
by execution. Use a linked runner for check/start, and --wait for final status.
Campaign serial/failure cases live in scripts/test_upgrade.py; native Drive and
TLS remote examples are exercised by isolated test fixtures instead of embedded
credentials or account-specific checked-in folder IDs.
