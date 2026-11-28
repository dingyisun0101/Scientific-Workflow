"""Attach an independent dashboard in a PTY, detach, and verify terminal restore.

Usage: python scripts/run_dashboard_check.py SOCKET [DASHBOARD_BINARY]
The caller owns engine lifecycle and may keep executing after this check.
"""
import errno
import fcntl
import os
from pathlib import Path
import pty
import select
import struct
import subprocess
import sys
import termios
import time


def main():
    socket = sys.argv[1]
    binary = sys.argv[2] if len(sys.argv) > 2 else str(Path(__file__).resolve().parents[1] / "target/debug/workflow-dashboard")
    master, slave = pty.openpty()
    fcntl.ioctl(slave, termios.TIOCSWINSZ, struct.pack("HHHH", 40, 160, 0, 0))
    before = termios.tcgetattr(slave)
    child = subprocess.Popen([binary, socket], stdin=slave, stdout=slave, stderr=slave,
                             env=dict(os.environ, TERM="xterm-256color"))
    output = bytearray()
    sent = False
    try:
        deadline = time.monotonic() + 15
        while child.poll() is None and time.monotonic() < deadline:
            if select.select([master], [], [], .05)[0]:
                try:
                    output.extend(os.read(master, 65536))
                except OSError as error:
                    if error.errno != errno.EIO:
                        raise
            if not sent and b"q detach" in output:
                os.write(master, b"\x1b[6~\x1b[5~q")
                sent = True
        if child.poll() is None:
            raise RuntimeError("dashboard failed to detach")
        if child.returncode:
            raise RuntimeError(output.decode(errors="replace"))
        assert sent, "dashboard did not render"
        assert termios.tcgetattr(slave) == before, "terminal state was not restored"
        return 0
    finally:
        if child.poll() is None:
            child.kill()
            child.wait()
        os.close(master)
        os.close(slave)


if __name__ == "__main__":
    sys.exit(main())
