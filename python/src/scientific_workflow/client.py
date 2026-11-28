"""Socket-only control and replay of an independent Workflow engine."""
from __future__ import annotations
import json
import socket
import struct
import uuid
from pathlib import Path

VERSION = 1
MAX_FRAME_BYTES = 8 * 1024 * 1024

class ProtocolError(OSError):
    """Version, framing, command or response validation failed."""

class RunClient:
    """Reconnectable Unix socket client. Closing it never cancels a run."""
    def __init__(self, endpoint: str | Path):
        self.endpoint = str(endpoint)
        self.request("hello")

    def request(self, command: str, **fields) -> dict:
        identity = uuid.uuid4().hex
        encoded = json.dumps({"version": VERSION, "id": identity,
                              "command": {"type": command, **fields}},
                             separators=(",", ":")).encode()
        if len(encoded) > MAX_FRAME_BYTES:
            raise ProtocolError("request frame too large")
        with socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as connection:
            connection.settimeout(None if command == "wait" else 30)
            connection.connect(self.endpoint)
            connection.sendall(struct.pack(">I", len(encoded)) + encoded)
            def exact(count):
                chunks = bytearray()
                while len(chunks) < count:
                    chunk = connection.recv(count - len(chunks))
                    if not chunk:
                        raise ProtocolError("truncated engine response")
                    chunks.extend(chunk)
                return chunks
            size, = struct.unpack(">I", exact(4))
            if not 0 < size <= MAX_FRAME_BYTES:
                raise ProtocolError("invalid engine frame size")
            response = json.loads(exact(size))
        if response.get("version") != VERSION or response.get("id") != identity:
            raise ProtocolError("response version or command id differs")
        if response.get("error"):
            raise ProtocolError(f"{response['error']}: {response.get('message') or ''}")
        return response

    def status(self) -> dict:
        return self.request("status")["status"]

    def events(self, after: int = 0) -> dict:
        if not isinstance(after, int) or isinstance(after, bool) or after < 0:
            raise ValueError("event cursor must be a nonnegative integer")
        return self.request("events", after=after)

    def wait(self) -> dict:
        return self.request("wait")["status"]

    def pause(self) -> dict:
        return self.request("pause")["status"]

    def resume(self) -> dict:
        return self.request("resume")["status"]

    def cancel(self) -> dict:
        return self.request("cancel")["status"]
