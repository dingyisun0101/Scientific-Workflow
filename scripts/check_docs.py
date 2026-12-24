"""Check local documentation links, current examples, versions and API guide structure."""
import json
from pathlib import Path
import re
import subprocess
import tomllib

ROOT = Path(__file__).resolve().parents[1]
files = subprocess.check_output(["git", "ls-files", "--cached", "--others", "--exclude-standard"], cwd=ROOT, text=True).splitlines()
errors = []
for name in files:
    path = ROOT / name
    if not path.is_file() or path.suffix != ".md":
        continue
    source = re.sub(r"```.*?```", "", path.read_text(), flags=re.S)
    for target in re.findall(r"\]\(([^)\s]+)(?:\s+\"[^\"]*\")?\)", source):
        target = target.strip("<>")
        if ":" in target or target.startswith("#"):
            continue
        destination = (path.parent / target.split("#", 1)[0]).resolve()
        if not destination.exists():
            errors.append(f"{name}: missing link {target}")
for path in (ROOT / "rust/src").glob("*/api.md"):
    for heading in ("Basic API", "Advanced API", "Example", "Not API"):
        if f"## {heading}\n" not in path.read_text():
            errors.append(f"{path}: missing {heading}")
def strict(p):
    def pairs(items):
        result = {}
        for key, value in items:
            if key in result: raise ValueError(f"duplicate key {key}")
            result[key] = value
        return result
    return json.loads(p.read_text(), object_pairs_hook=pairs)
for name in files:
    path = ROOT / name
    if path.is_file() and path.suffix == ".json" and (name.startswith("protocol/") or "/wf_configs/" in name):
        try:
            value = strict(path)
            if path.name == "study.json" and value.get("workflow_schema") != 3:
                errors.append(f"{name}: old workflow schema")
        except (ValueError, KeyError) as error:
            errors.append(f"{name}: {error}")
compat = strict(ROOT / "protocol/compatibility.json")
core = tomllib.loads((ROOT / "rust/Cargo.toml").read_text())["package"]["version"]
python = tomllib.loads((ROOT / "python/pyproject.toml").read_text())["project"]["version"]
assert compat["implementations"]["rust"]["version"] == core
assert compat["project_configuration"]["rust_package_version"] == core
assert compat["implementations"]["python"]["version"] == python
assert compat["project_configuration"]["workflow_schema"] == 3
assert compat["calculation"] == "scientific-workflow-calculation.v1"
assert compat["task_result"] == "scientific-workflow-task-result.v4"
if errors:
    raise SystemExit("\n".join(errors))
print("Documentation links, API sections, strict example JSON and coordinated versions passed.")
