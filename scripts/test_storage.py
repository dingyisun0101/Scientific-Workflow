"""TLS object-API integration and bounded remote recording qualification."""
from __future__ import annotations
import hashlib
import json
import math
import os
from pathlib import Path
import shutil
import ssl
import subprocess
import tempfile
import threading
import time
import unittest
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from urllib.parse import urlsplit, parse_qs, unquote

ROOT = Path(__file__).resolve().parents[1]
BINARY = ROOT / "target/debug/workflow"
RUNNER = ROOT / "target/debug/workflow-standalone-study"

class ObjectServer(ThreadingHTTPServer):
    daemon_threads = True
    def __init__(self, root):
        super().__init__(("127.0.0.1", 0), Handler)
        self.root = root
        self.keys = set()
        self.lock = threading.Lock()
        self.fail_next = 0
        self.retry_failures = 0
        self.arm_fault = True
        self.fault_count = 2
        self.fail_delete_after = None
        self.capabilities = True

class Handler(BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"
    def log_message(self, *_):
        pass
    def reply(self, status, data=b""):
        self.send_response(status)
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)
    def authorized(self):
        if self.headers.get("Authorization") != "Bearer test-token":
            self.reply(401)
            return False
        return True
    def key(self):
        return unquote(urlsplit(self.path).path).removeprefix("/v1/objects/")
    def file(self, key):
        return self.server.root / hashlib.sha256(key.encode()).hexdigest()
    def do_GET(self):
        if not self.authorized():
            return
        parsed = urlsplit(self.path)
        if parsed.path == "/v1/capabilities":
            self.reply(200, json.dumps(dict(protocol="scientific-workflow-object.v1",
                create_only=True, replace=True, read=True, delete=self.server.capabilities, list=True)).encode())
        elif parsed.path == "/v1/objects":
            prefix = parse_qs(parsed.query).get("prefix", [""])[0]
            with self.server.lock:
                keys = sorted(k for k in self.server.keys if k.startswith(prefix))
            self.reply(200, json.dumps(keys).encode())
        else:
            key = self.key()
            with self.server.lock:
                exists = key in self.server.keys
            if not exists:
                self.reply(404)
                return
            path = self.file(key)
            self.send_response(200)
            self.send_header("Content-Length", str(path.stat().st_size))
            self.end_headers()
            with path.open("rb") as source:
                shutil.copyfileobj(source, self.wfile, 65536)
    def do_PUT(self):
        if not self.authorized():
            return
        key = self.key()
        length = int(self.headers["Content-Length"])
        temp = self.file(key).with_suffix(f".{threading.get_ident()}.tmp")
        with temp.open("wb") as target:
            remaining = length
            while remaining:
                chunk = self.rfile.read(min(65536, remaining))
                if not chunk:
                    raise EOFError("truncated upload")
                target.write(chunk)
                remaining -= len(chunk)
        with self.server.lock:
            if key.startswith("objects/") and self.server.fail_next:
                self.server.fail_next -= 1
                self.server.retry_failures += 1
                temp.unlink()
                self.reply(503)
                return
            if key in self.server.keys and self.headers.get("If-None-Match") == "*":
                temp.unlink()
                self.reply(412)
                return
            temp.replace(self.file(key))
            self.server.keys.add(key)
            if key.endswith("/records/status.json") and self.server.arm_fault:
                status = json.loads(self.file(key).read_bytes())
                if status["outcome"] == "running":
                    self.server.fail_next = self.server.fault_count
                    self.server.arm_fault = False
        self.reply(201)
    def do_DELETE(self):
        if not self.authorized():
            return
        key = self.key()
        with self.server.lock:
            if key.startswith("objects/") and self.server.fail_delete_after is not None:
                if self.server.fail_delete_after == 0:
                    self.server.fail_delete_after = None
                    self.reply(503)
                    return
                self.server.fail_delete_after -= 1
            self.server.keys.discard(key)
            self.file(key).unlink(missing_ok=True)
        self.reply(204)

class StorageTests(unittest.TestCase):
    def setUp(self):
        self.root = Path(tempfile.mkdtemp(prefix="/tmp/wfs-"))
        self.remote = self.root / "remote"
        self.remote.mkdir()
        self.server = ObjectServer(self.remote)
        cert, private = self.root / "ca.pem", self.root / "key.pem"
        subprocess.run(["openssl", "req", "-x509", "-newkey", "rsa:2048", "-nodes",
                        "-keyout", str(private), "-out", str(cert), "-days", "1", "-subj", "/CN=localhost",
                        "-addext", "subjectAltName=IP:127.0.0.1,DNS:localhost", "-addext", "basicConstraints=critical,CA:FALSE"], check=True, capture_output=True)
        tls = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
        tls.load_cert_chain(cert, private)
        self.server.socket = tls.wrap_socket(self.server.socket, server_side=True)
        self.thread = threading.Thread(target=self.server.serve_forever, daemon=True)
        self.thread.start()
        profile = self.root / "profile.json"
        profile.write_text(json.dumps(dict(bearer_token="test-token", ca_certificate=str(cert))))
        self.input = self.root / "i"
        shutil.copytree(ROOT / "examples/standalone_study/wf_configs", self.input / "wf_configs")
        self.location = dict(backend="https", endpoint=f"https://127.0.0.1:{self.server.server_port}", credential_profile=str(profile))
        self.runtime = json.loads((self.input / "wf_configs/runtime.json").read_text())
        self.runtime.update(storage=self.location, workspace=dict(root=str(self.root / "w"), max_bytes=RUNNER.stat().st_size + 16*1024*1024))
        (self.input / "wf_configs/runtime.json").write_text(json.dumps(self.runtime))
    def tearDown(self):
        from scientific_workflow import RunClient
        for path in (self.root/"w").glob("*/handle.json"):
            try:
                handle=json.loads(path.read_text())
                client=RunClient(handle["socket"])
                if client.status()["outcome"] not in ("completed","failed","cancelled"):client.cancel()
            except OSError:pass
        self.server.shutdown()
        self.server.server_close()
        if os.environ.get("WORKFLOW_KEEP_TESTS"): print("KEPT",self.root); return
        shutil.rmtree(self.root, ignore_errors=True)
    def cli(self, *args, success=True):
        result = subprocess.run([str(BINARY), *map(str,args)], capture_output=True, text=True, timeout=180)
        if success:
            self.assertEqual(result.returncode, 0, result.stderr)
        return result
    def test_capability_rejection_precedes_capture(self):
        self.server.capabilities = False
        result=self.cli("start", self.input, "--runner", RUNNER, success=False)
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("lacks required Workflow Object API", result.stderr)
        self.assertFalse(self.root.joinpath("w").exists())
        self.assertFalse(self.server.keys)
    def test_sustained_outage_pauses_and_requires_explicit_resume(self):
        self.server.fault_count=5
        (self.input/"wf_configs/parameters.json").write_text(json.dumps(dict(counter=dict(steps=1500,width=2048))))
        handle=json.loads(self.cli("start",self.input,"--runner",RUNNER).stdout)
        from scientific_workflow import RunClient
        client=RunClient(handle["socket"])
        try:
            deadline=time.monotonic()+30
            while time.monotonic()<deadline:
                status=client.status()
                if status["pause_reason"]=="storage_pressure": break
                self.assertNotIn(status["outcome"],("failed","completed"))
                time.sleep(.05)
            self.assertEqual(status["pause_reason"],"storage_pressure")
            # Health can recover, but execution remains parked until explicit resume.
            time.sleep(4)
            self.assertEqual(client.status()["pause_reason"],"storage_pressure")
            deadline=time.monotonic()+15
            while True:
                try: client.resume(); break
                except OSError:
                    if time.monotonic()>deadline: raise
                    time.sleep(.1)
            self.assertEqual(client.wait()["outcome"],"completed")
            self.assertEqual(self.server.retry_failures,5)
        finally:
            try:
                if client.status()["outcome"] not in ("completed","failed","cancelled"):client.cancel()
            except OSError:pass

    def test_seal_resumes_after_provider_delete_failure(self):
        self.server.arm_fault=False
        study=dict(workflow_schema=2,phases={"run":{"tasks":[dict(program="/bin/sh",args=["-c","printf a > raw-a; printf b > raw-b; printf result > processed"],artifacts={"processed":["artifacts/processed"]})]}})
        (self.input/"wf_configs/study.json").write_text(json.dumps(study))
        handle=json.loads(self.cli("start",self.input,"--runner",RUNNER,"--wait").stdout.splitlines()[0])
        location=self.input/"wf_configs/runtime.json"
        self.server.fail_delete_after=1
        failed=self.cli("seal",location,handle["run_id"],self.root/"maintenance","--apply",success=False)
        self.assertNotEqual(failed.returncode,0)
        self.assertIn(f"{handle['run_id']}/records/seal-preservation.json",self.server.keys)
        self.assertNotIn(f"{handle['run_id']}/seal.json",self.server.keys)
        report=json.loads(self.cli("seal",location,handle["run_id"],self.root/"maintenance","--apply").stdout)
        self.assertEqual(report["format"],"scientific-workflow-seal.v1")
        self.assertTrue(report["plan"]["remove"])
        from scientific_workflow import open_run
        archive=open_run(self.location,handle["run_id"])
        self.assertTrue(archive.manifest["removed"])
        for key in report["plan"]["processed"]:archive.artifact(key).verify()

    def test_chunk_streaming_retries_and_remote_native_readback(self):
        budget = self.runtime["workspace"]["max_bytes"]
        width=131072
        steps=math.ceil(budget*1.2/(2*width))
        (self.input / "wf_configs/parameters.json").write_text(json.dumps(dict(counter=dict(steps=steps,width=width))))
        result=self.cli("start",self.input,"--runner",RUNNER,"--wait")
        lines=result.stdout.splitlines()
        handle=json.loads(lines[0])
        workspace=Path(handle["workspace"])
        from scientific_workflow.artifacts import open_run
        archive=open_run(self.location,handle["run_id"])
        chunks=[r for k,r in archive.manifest["artifacts"].items() if k.endswith(".jsonl")]
        self.assertGreater(sum(r["bytes"] for r in chunks), budget)
        self.assertGreater(len(chunks), 2)
        self.assertEqual(self.server.retry_failures,2)
        self.assertFalse(list((workspace/"executions").rglob("chunk-*.jsonl")))
        self.assertTrue(list((workspace/"executions").rglob("*.wf-object")))
        self.assertLess(sum(p.stat().st_size for p in workspace.rglob("*") if p.is_file()), budget)
        first=chunks[0]
        data=b"".join(archive.artifact(first["key"]).chunks(65536))
        self.assertEqual(hashlib.sha256(data).hexdigest(),first["sha256"])
        self.assertEqual(len(data),first["bytes"])
        # Captured credentials contain only the external profile reference.
        captured=archive.artifact("inputs/wf_configs/runtime.json")
        self.assertNotIn(b"test-token",b"".join(captured.chunks()))

if __name__=="__main__":
    unittest.main(verbosity=2)
