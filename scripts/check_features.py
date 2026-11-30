"""Compile supported Cargo selections and verify lightweight dependency isolation."""
from pathlib import Path
import os
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[1]
env = dict(os.environ)
env.setdefault("PYO3_PYTHON", sys.executable)


def cargo(*args):
    return subprocess.check_output(
        ["cargo", *args, "--locked", "--offline"], cwd=ROOT, env=env, text=True
    )


for feature in ("", "protocol", "client", "runtime", "macros", "cli", "dashboard", "full", "python"):
    args = ["check", "-p", "scientific-workflow", "--no-default-features"]
    if feature:
        args += ["--features", feature]
    if feature in ("cli", "full"):
        args += ["--bin", "workflow"]
    if feature in ("dashboard", "full"):
        args += ["--bin", "workflow-dashboard"]
    cargo(*args)
    print(f"Compiled features: {feature or '(none)'}", flush=True)

for feature in ("protocol", "client", "dashboard"):
    tree = cargo("tree", "-p", "scientific-workflow", "--no-default-features",
                 "--features", feature, "--edges", "normal", "--prefix", "none")
    packages = {line.split()[0] for line in tree.splitlines()}
    forbidden = {"reqwest", "rayon", "fs4", "inventory", "scientific-workflow-macros", "pyo3", "cubecl", "physics_in_parallel",
                 "staged-compute", "staged-math", "staged-physics"}
    assert not (packages & forbidden), (feature, packages & forbidden)
    print(f"Verified isolated dependency graph: {feature}", flush=True)

tree = cargo("tree", "-p", "scientific-workflow", "--all-features", "--edges", "normal", "--prefix", "none")
packages = {line.split()[0] for line in tree.splitlines()}
assert not packages & {"scientific-workflow-protocol", "scientific-workflow-client",
                       "scientific-workflow-cli", "scientific-workflow-dashboard", "scientific-workflow-python"}
print("No fragmented Workflow packages remain in the full dependency graph.")
