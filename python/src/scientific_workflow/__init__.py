"""Official verified Python reader for Scientific Workflow recordings."""

from .errors import (
    DecoderError,
    IntegrityError,
    MetadataError,
    RecordError,
    RecordingError,
    RecordingNotCompleteError,
    UnknownStreamError,
)
from .state import StateField, StateRecord, StateSeries
from .reader import (
    FORMAT_NAME,
    FORMAT_VERSION,
    Decoder,
    RecordingReader,
    open_completed_recording,
)

__all__ = [
    "RunClient", "ProtocolError", "TaskContext", "TaskContextError",
    "ArtifactSet", "ArtifactRef", "Artifact", "RunArchive", "MaterializationLease", "open_run",
    "Decoder",
    "DecoderError",
    "FORMAT_NAME",
    "FORMAT_VERSION",
    "IntegrityError",
    "MetadataError",
    "RecordError",
    "RecordingError",
    "RecordingNotCompleteError",
    "RecordingReader",
    "StateField",
    "StateRecord",
    "StateSeries",
    "UnknownStreamError",
    "open_completed_recording",
]

__version__ = "0.7.0"

from .client import RunClient, ProtocolError
from .context import TaskContext, TaskContextError
from .artifacts import ArtifactSet, ArtifactRef, Artifact, RunArchive, MaterializationLease, open_run
