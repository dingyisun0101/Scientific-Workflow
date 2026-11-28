"""Focused accessors for the REQUIRED standard study layout and launch environment.

These helpers do not discover relocated files, activate environments, change
working directories, or create output. Program snapshots contain resolved values.
"""
import os
from pathlib import Path

from ._snapshots import read as _read_snapshot


class TaskContextError(ValueError):
    """A required standard path or snapshot is absent or malformed."""


def _environment_path(variable: str, *, directory: bool) -> Path:
    value = os.environ.get(variable)
    if not value:
        raise TaskContextError(f"missing {variable}; run through Workflow's REQUIRED standard study layout")
    path = Path(value)
    if not path.is_absolute() or not (path.is_dir() if directory else path.is_file()):
        raise TaskContextError(f"expected {'directory' if directory else 'file'} at {path} from {variable}; preserve Workflow's REQUIRED standard layout")
    return path


def project_root() -> Path:
    """Return the launched program's WORKFLOW_PROJECT_ROOT."""
    return _environment_path("WORKFLOW_PROJECT_ROOT", directory=True)


def output_directory() -> Path:
    """Return the current program's writable standard artifacts directory."""
    return _environment_path("WORKFLOW_TASK_OUTPUT", directory=True)


def study_path(root: str | Path) -> Path:
    """Require <root>/wf_configs/study.json, without parsing source configuration."""
    path = Path(root) / "wf_configs" / "study.json"
    if not path.is_file():
        raise TaskContextError(f"expected {path}; REQUIRED layout: <study>/wf_configs/study.json")
    return path


def parameters(section: str | None = None, *, snapshot: str | Path | None = None) -> object:
    """Read resolved parameters, optionally selecting one exact top-level key.

    Omit snapshot only inside a Workflow-launched program. This does not read
    unresolved wf_configs/parameters.json or implement a second resolution graph.
    """
    path = Path(snapshot) if snapshot is not None else _environment_path("WORKFLOW_CONFIG_PATH", directory=False)
    try:
        value = _read_snapshot(path, "config")["config"]["parameters.json"]
        if not isinstance(value, dict):
            raise ValueError("parameters.json must contain an object")
        return value if section is None else value[section]
    except (OSError, ValueError, KeyError, TypeError) as error:
        raise TaskContextError(f"cannot read resolved parameters {section!r} at {path}; expected Workflow's standard workflow-config.json snapshot: {error}") from error


class TaskContext:
    """Immutable captured parameters, dependencies and task-local output workspace."""
    def __init__(self):
        from .dependencies import Dependencies
        self.dependencies = Dependencies.from_env()
        self._parameters = parameters()
        self.output_directory = output_directory()

    @classmethod
    def from_env(cls):
        return cls()

    def parameters(self, section):
        import copy
        return copy.deepcopy(self._parameters[section])

    def input(self, name):
        from .artifacts import open_run, ArtifactSet
        import json
        if not name or any(part in ("", ".", "..") for part in name.split("/")):
            raise TaskContextError("input name must be a safe logical key")
        handle = json.loads(Path(os.environ["WORKFLOW_RUN_HANDLE"]).read_text())
        return ArtifactSet(open_run(handle["storage"], handle["run_id"]), f"reproduction/external-inputs/{name}")
