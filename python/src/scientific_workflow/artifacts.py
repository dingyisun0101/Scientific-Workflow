"""Portable artifact access backed by Rust's storage and verification code."""
from __future__ import annotations
import json
from dataclasses import dataclass
from pathlib import Path

@dataclass(frozen=True, slots=True)
class ArtifactRef:
    key: str
    sha256: str
    bytes: int
    role: str
    executable: bool = False

class MaterializationLease:
    """Keep this context alive while any reader or NumPy mmap uses its path."""
    def __init__(self, native):
        self._native = native

    @property
    def path(self) -> Path:
        return Path(self._native.path())

    def close(self):
        self._native.close()

    def __enter__(self):
        return self

    def __exit__(self, *_):
        self.close()

class Artifact:
    def __init__(self, archive, key):
        self.archive, self.key = archive, key
        self.reference = ArtifactRef(**archive.manifest["artifacts"][key])

    def verify(self):
        self.archive._native.verify(self.key)

    def chunks(self, size=1024 * 1024):
        """Stream through EOF, which verifies the exact digest and byte length."""
        if not isinstance(size, int) or not 0 < size <= 8 * 1024 * 1024:
            raise ValueError("chunk size must be between 1 byte and 8 MiB")
        reader = self.archive._native.reader(self.key)
        while chunk := reader.read(size):
            yield chunk

class RunArchive:
    def __init__(self, location: dict, run_id: str):
        from . import _native
        self._native = _native.Archive(json.dumps(location), run_id)
        self.manifest = json.loads(self._native.manifest())

    def artifact(self, key: str) -> Artifact:
        if key in self.manifest["removed"]:
            raise FileNotFoundError("raw artifact was sealed; regenerate it")
        return Artifact(self, key)

    def materialize(self, prefix: str, cache: Path, max_bytes: int) -> MaterializationLease:
        return MaterializationLease(self._native.materialize(prefix, str(cache), max_bytes))

def open_run(location: dict, run_id: str) -> RunArchive:
    return RunArchive(location, run_id)


def read_spooled_chunk(path: Path) -> bytes:
    """Resolve an evicted workspace chunk through Rust's verified transport."""
    from . import _native
    pointer = json.loads(path.with_suffix(".wf-object").read_text())
    reader = _native.open_reference(json.dumps(pointer["locator"]), json.dumps(pointer["reference"]))
    chunks = []
    while chunk := reader.read(1024 * 1024):
        chunks.append(chunk)
    return b"".join(chunks)


class ArtifactSet:
    """A named immutable subtree, independent of backend path semantics."""
    def __init__(self, archive, prefix):
        self.archive, self.prefix = archive, prefix
        self.references = tuple(ArtifactRef(**r) for k, r in archive.manifest["artifacts"].items()
                                if (k == prefix or k.startswith(prefix + "/")) and k not in archive.manifest["removed"])
        if not self.references:
            raise FileNotFoundError(prefix)

    def artifact(self, relative=""):
        return self.archive.artifact(self.prefix + ("/" + relative if relative else ""))

    def materialize(self, cache, max_bytes):
        return self.archive.materialize(self.prefix, cache, max_bytes)
