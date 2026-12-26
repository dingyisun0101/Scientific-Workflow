"""End-to-end generation-2 qualification against the built controller binary.

Run after cargo build --workspace with Python 3.14 and the installed companion.
The suite creates only isolated temporary input, storage and workspace folders.
"""
from __future__ import annotations
import hashlib
import json
import os
from pathlib import Path
import shutil
import signal
import sys
import subprocess
import tempfile
import time
import unittest

BINARY = Path(os.environ.get("WORKFLOW_TEST_BINARY", Path(__file__).resolve().parents[1] / "target/debug/workflow"))

def digest_tree(root):
    return {str(p.relative_to(root)): hashlib.sha256(p.read_bytes()).hexdigest()
            for p in root.rglob("*") if p.is_file()}

class UpgradeTests(unittest.TestCase):
    def setUp(self):
        self.root = Path(tempfile.mkdtemp(prefix="/tmp/wfu-"))
        self.input = self.root / "i"
        (self.input / "wf_configs").mkdir(parents=True)
        self.store, self.work = self.root / "s", self.root / "w"
        self.handles = []
        self.runtime = dict(threads=2, compute={"mode": "isolated"}, interface="headless",
                            storage={"backend": "filesystem", "root": str(self.store)},
                            workspace={"root": str(self.work), "max_bytes": 2**30})
        self.write("parameters.json", {})
        self.write("runtime.json", self.runtime)
        self.study = {"workflow_schema": 3, "seed": 42,
                      "phases": {"run": {"tasks": [{"program": "/bin/true"}]}}}
        self.write("study.json", self.study)

    def tearDown(self):
        for handle in self.handles:
            try:
                from scientific_workflow.client import RunClient
                c = RunClient(handle["socket"])
                if c.status()["outcome"] not in ("completed", "failed", "cancelled"):
                    c.cancel()
                    c.wait()
            except OSError:
                pass
        time.sleep(.3)
        if os.environ.get("WORKFLOW_KEEP_TESTS"): print("KEPT", self.root); return
        shutil.rmtree(self.root, ignore_errors=True)

    def write(self, name, value):
        (self.input / "wf_configs" / name).write_text(json.dumps(value))

    def cli(self, *args, success=True, timeout=90):
        result = subprocess.run([str(BINARY), *map(str, args)], capture_output=True, text=True, timeout=timeout)
        if success:
            self.assertEqual(result.returncode, 0, result.stderr)
        return result

    def start(self, input=None):
        result = self.cli("start", input or self.input)
        handle = json.loads(result.stdout)
        self.handles.append(handle)
        return handle

    def client(self, handle):
        from scientific_workflow.client import RunClient
        return RunClient(handle["socket"])

    def finish(self, handle):
        try:
            return self.client(handle).wait()
        except OSError:
            status = json.loads((self.store / handle["run_id"] / "records/status.json").read_text())
            self.assertIn(status["outcome"], ("completed", "failed", "cancelled"))
            return status

    def inventory(self, handle):
        return json.loads((self.store / handle["run_id"] / "manifest.json").read_text())

    def object(self, reference):
        return self.store / "objects" / reference["sha256"]

    def shell(self, code, **kwargs):
        return dict(program="/bin/sh", args=["-c", code], **kwargs)

    def test_project_commands_and_verified_export(self):
        self.write("quick.json", {})
        (self.input / "wf_configs/runtime.json").unlink()
        source = digest_tree(self.input)
        output = self.root / "out"
        args = [self.input, "--template", "--runner", BINARY,
                "--profile", "quick", "--output", output]
        check = json.loads(self.cli("check", *args).stdout)
        self.assertEqual(check["members"][0]["programs"], 1)
        self.assertFalse(output.exists())
        self.cli("run", *args)
        self.assertEqual(digest_tree(self.input), source)
        storage = self.root / "storage.json"
        storage.write_text(json.dumps(dict(backend="filesystem", root=str(output / "store"))))
        run, = (output / "store").glob("*/manifest.json")
        command = ["export", storage, run.parent.name, self.root / "data"]
        manifest = json.loads(self.cli(*command).stdout)
        self.assertEqual(manifest["reused"], 0)
        self.assertEqual(len(manifest["tasks"]), 1)
        self.assertNotEqual(self.cli(*command, success=False).returncode, 0)

    def test_check_is_effect_free_and_rejects_old_layout(self):
        original = digest_tree(self.input)
        report = json.loads(self.cli("check", self.input).stdout)
        self.assertEqual(report["tasks"], 1)
        self.assertEqual(digest_tree(self.input), original)
        self.assertFalse(self.store.exists())
        self.assertFalse(self.work.exists())
        self.study["threads"] = 2
        self.write("study.json", self.study)
        self.assertNotEqual(self.cli("check", self.input, success=False).returncode, 0)
        self.assertFalse(self.work.exists())
        self.study.pop("threads")
        self.study["workflow_schema"]=1
        self.write("study.json",self.study)
        self.assertNotEqual(self.cli("check",self.input,success=False).returncode,0)
        self.study["workflow_schema"]=3
        self.write("study.json",self.study)
        (self.input/"wf_configs/runtime.json").unlink()
        self.assertNotEqual(self.cli("check",self.input,success=False).returncode,0)
        self.assertFalse(self.store.exists())
        self.assertFalse(self.work.exists())

    def test_capture_failure_keeps_a_failed_incomplete_run_record(self):
        (self.input/"uncapturable-link").symlink_to("/bin/true")
        result=self.cli("start",self.input,success=False)
        self.assertNotEqual(result.returncode,0)
        manifests=list(self.store.glob("*/manifest.json"))
        self.assertEqual(len(manifests),1)
        manifest=json.loads(manifests[0].read_text())
        self.assertFalse(manifest["capture_complete"])
        self.assertEqual(manifest["outcome"],"failed")
        status=json.loads((manifests[0].parent/"records/status.json").read_text())
        self.assertEqual(status["outcome"],"failed")

    def test_detached_capture_durable_status_and_native_materialization(self):
        self.study["phases"]["run"]["tasks"] = [self.shell("printf preserved > result.txt")]
        self.write("study.json", self.study)
        original = digest_tree(self.input)
        handle = self.start()
        self.assertEqual(self.finish(handle)["outcome"], "completed")
        self.assertEqual(digest_tree(self.input), original)
        inventory = self.inventory(handle)
        key = next(k for k in inventory["artifacts"] if k.endswith("artifacts/result.txt"))
        self.assertEqual(self.object(inventory["artifacts"][key]).read_bytes(), b"preserved")
        from scientific_workflow.artifacts import open_run
        archive = open_run(self.runtime["storage"], handle["run_id"])
        self.assertEqual(b"".join(archive.artifact(key).chunks(3)), b"preserved")
        with archive.materialize(key, self.root / "cache", 100) as lease:
            path = lease.path
            self.assertEqual(path.read_bytes(), b"preserved")
        self.assertFalse(path.exists())
        record = json.loads(self.cli("registry", self.input / "wf_configs/runtime.json").stdout)[0]
        self.assertEqual(record["outcome"], "completed")
        shutil.rmtree(self.store / "registry")
        rebuilt = json.loads(self.cli("rebuild", self.input / "wf_configs/runtime.json", self.root / "maintenance").stdout)
        self.assertEqual(rebuilt[0]["run_id"], handle["run_id"])

    def test_pause_resume_and_explicit_cancel(self):
        self.study["phases"]["run"]["tasks"] = [self.shell("sleep 3; printf done > result.txt")]
        self.write("study.json", self.study)
        handle = self.start()
        client = self.client(handle)
        paused = client.pause()
        self.assertEqual(paused["pause_reason"], "manual")
        time.sleep(.6)
        resumed = client.resume()
        self.assertIsNone(resumed["pause_reason"])
        client.cancel()
        self.assertEqual(client.wait()["outcome"], "cancelled")
        events = client.events(0)["events"] if Path(handle["socket"]).exists() else []
        if events:
            self.assertEqual([e["sequence"] for e in events], sorted(e["sequence"] for e in events))
        status = json.loads((Path(handle["workspace"]) / "records/status.json").read_text())
        self.assertGreaterEqual(status["wall_ms"] - status["active_ms"], 400)

    def test_wait_returns_failure_and_successful_sibling_receipt_survives(self):
        self.study["phases"]["run"].update(failure_policy="finish_all", max_concurrency=2,
            tasks=[self.shell("printf good > result.txt"), self.shell("exit 17")])
        self.write("study.json", self.study)
        first = self.start()
        self.assertEqual(self.finish(first)["outcome"], "failed")
        raw = next((Path(first["workspace"]) / "executions/study").glob("*/raw"))
        receipt = raw / "replicate-000000/task-000000/workflow-result.json"
        self.assertTrue(receipt.is_file())
        self.assertFalse((raw / "replicate-000000/task-000001/workflow-result.json").exists())
        self.runtime["reuse_from"] = dict(kind="local", execution=str(raw))
        self.write("runtime.json", self.runtime)
        second = self.start()
        self.assertEqual(self.finish(second)["outcome"], "failed")
        events = [json.loads(p.read_text()) for p in sorted((Path(second["workspace"]) / "records").glob("event-*.json"))]
        starts = [e["data"]["identity"] for e in events if e["kind"] == "task_started"]
        self.assertEqual(len(starts), 1, starts)
        self.assertIn("000001", starts[0])
        self.assertTrue(receipt.exists())

    def test_run_locator_recovers_completed_tasks_after_workspace_loss(self):
        self.study["phases"]["run"].update(failure_policy="finish_all",max_concurrency=2,
            tasks=[self.shell("printf frozen > result"),self.shell("exit 7")])
        self.write("study.json",self.study)
        first=self.start()
        self.assertEqual(self.finish(first)["outcome"],"failed")
        prefix=str(next((Path(first["workspace"])/"executions/study").glob("*/raw")).relative_to(first["workspace"]))
        self.runtime["reuse_from"]=dict(kind="run",run_id=first["run_id"],execution=prefix)
        self.write("runtime.json",self.runtime)
        time.sleep(.3)
        shutil.rmtree(first["workspace"])
        second=self.start()
        self.assertEqual(self.finish(second)["outcome"],"failed")
        events=[json.loads(p.read_text()) for p in sorted((Path(second["workspace"])/"records").glob("event-*.json"))]
        starts=[e["data"]["identity"] for e in events if e["kind"]=="task_started"]
        self.assertEqual(len(starts),1,starts)
        self.assertIn("000001",starts[0])
        self.assertTrue((Path(second["workspace"])/"reuse"/first["run_id"]).is_dir())
        prefix=str(next((Path(second["workspace"])/"executions/study").glob("*/raw")).relative_to(second["workspace"]))
        self.runtime["reuse_from"]=dict(kind="run",run_id=second["run_id"],execution=prefix)
        self.write("runtime.json",self.runtime)
        time.sleep(.3)
        shutil.rmtree(second["workspace"])
        third=self.start()
        self.assertEqual(self.finish(third)["outcome"],"failed")
        events=[json.loads(p.read_text()) for p in sorted((Path(third["workspace"])/"records").glob("event-*.json"))]
        starts=[e["data"]["identity"] for e in events if e["kind"]=="task_started"]
        self.assertEqual(len(starts),1,starts)
        self.assertIn("000001",starts[0])

    def test_dashboard_detaches_and_launcher_group_closure_keeps_engine(self):
        self.study["phases"]["run"]["tasks"]=[self.shell("sleep 4; printf finished > result")]
        self.write("study.json",self.study)
        launcher=subprocess.Popen(["/bin/sh","-c",'"$1" start "$2" || exit; sleep 60',"test",str(BINARY),str(self.input)],stdout=subprocess.PIPE,text=True,start_new_session=True)
        try:
            handle=json.loads(launcher.stdout.readline())
            self.handles.append(handle)
            subprocess.run([str(Path(sys.executable)),str(BINARY.parents[2]/"scripts/run_dashboard_check.py"),handle["socket"]],check=True,timeout=20)
            os.killpg(launcher.pid,signal.SIGTERM)
            launcher.wait(timeout=5)
            self.assertEqual(self.finish(handle)["outcome"],"completed")
        finally:
            if launcher.poll() is None: os.killpg(launcher.pid,signal.SIGKILL); launcher.wait()
            launcher.stdout.close()

    def test_engine_crash_kills_owned_grandchildren_and_preserves_last_observation(self):
        self.study["phases"]["run"]["tasks"]=[self.shell("sleep 60 & echo $! > child.pid; wait")]
        self.write("study.json",self.study)
        handle=self.start()
        deadline=time.monotonic()+10
        while not (paths:=list(Path(handle["workspace"]).rglob("child.pid"))) and time.monotonic()<deadline: time.sleep(.03)
        self.assertTrue(paths)
        pid=int(paths[0].read_text())
        engine=self.client(handle).status()["pid"]
        os.kill(engine,signal.SIGKILL)
        def living():
            try: return Path(f"/proc/{pid}/stat").read_text().rsplit(") ",1)[1].split()[0] not in ("Z","X")
            except FileNotFoundError: return False
        deadline=time.monotonic()+5
        while living() and time.monotonic()<deadline: time.sleep(.03)
        self.assertFalse(living(),"orphaned scientific grandchild survived engine loss")
        status=json.loads((self.store/handle["run_id"]/"records/status.json").read_text())
        self.assertEqual(status["outcome"],"running")
        self.assertFalse(list(Path(handle["workspace"]).rglob("workflow-result.json")))

    def test_seal_keeps_reproduction_and_processed_removes_raw(self):
        self.study["phases"]["run"]["tasks"] = [self.shell(
            "printf rawdata > raw.bin; printf measured > summary.json",
            artifacts={"raw": ["artifacts/raw.bin"], "processed": ["artifacts/summary.json"]})]
        self.write("study.json", self.study)
        handle = self.start()
        self.assertEqual(self.finish(handle)["outcome"], "completed")
        before = self.inventory(handle)
        raw = next(k for k in before["artifacts"] if k.endswith("raw.bin"))
        processed = next(k for k in before["artifacts"] if k.endswith("summary.json"))
        location = self.input / "wf_configs/runtime.json"
        plan = json.loads(self.cli("seal", location, handle["run_id"], self.root / "m").stdout)
        self.assertIn(raw, plan["remove"])
        self.assertTrue(self.object(before["artifacts"][raw]).exists())
        report = json.loads(self.cli("seal", location, handle["run_id"], self.root / "m", "--apply").stdout)
        self.assertEqual(report["format"], "scientific-workflow-seal.v1")
        after = self.inventory(handle)
        self.assertIn(raw, after["removed"])
        self.assertFalse(self.object(before["artifacts"][raw]).exists())
        self.assertTrue(self.object(before["artifacts"][processed]).exists())
        self.assertEqual(after["outcome"], "completed")
        self.cli("seal", location, handle["run_id"], self.root / "m", "--apply")

    def test_failed_scientific_reproduction_preserves_original_raw(self):
        self.study["phases"]["run"]["tasks"]=[self.shell("printf raw > raw; printf product > report",artifacts={"processed":["artifacts/report"]})]
        self.study["verification"]={'program': '/bin/sh', 'args': ['-c', 'printf \'%s\' \'{"passed": false, "measurement": 5}\''], 'criteria': {'maximum': 1}}
        self.write("study.json",self.study)
        handle=self.start();self.assertEqual(self.finish(handle)["outcome"],"completed")
        before=self.inventory(handle)
        raw=next(r for k,r in before["artifacts"].items() if k.endswith("artifacts/raw"))
        result=self.cli("seal",self.input/"wf_configs/runtime.json",handle["run_id"],self.root/"maintenance","--apply","--reproduce",success=False)
        self.assertNotEqual(result.returncode,0)
        self.assertIn("scientific reproduction comparison failed",result.stderr)
        self.assertFalse(self.inventory(handle)["removed"])
        self.assertTrue(self.object(raw).exists())

    def test_seal_aborts_on_processed_corruption(self):
        self.study["phases"]["run"]["tasks"] = [self.shell(
            "printf raw > raw; printf processed > result", artifacts={"processed": ["artifacts/result"]})]
        self.write("study.json", self.study)
        handle = self.start()
        self.finish(handle)
        manifest = self.inventory(handle)
        processed = next(r for k, r in manifest["artifacts"].items() if k.endswith("artifacts/result"))
        raw = next(r for k, r in manifest["artifacts"].items() if k.endswith("artifacts/raw"))
        self.object(processed).write_bytes(b"corrupt")
        result = self.cli("seal", self.input / "wf_configs/runtime.json", handle["run_id"], self.root / "m", "--apply", success=False)
        self.assertNotEqual(result.returncode, 0)
        self.assertTrue(self.object(raw).exists())
        self.assertFalse(self.inventory(handle)["removed"])

    def test_managed_readers_and_materializations_exclude_sealing(self):
        self.study["phases"]["run"]["tasks"]=[self.shell("printf raw > raw; printf result > summary",artifacts={"processed":["artifacts/summary"]})]
        self.write("study.json",self.study)
        handle=self.start();self.assertEqual(self.finish(handle)["outcome"],"completed")
        from scientific_workflow.artifacts import open_run
        archive=open_run(self.runtime["storage"],handle["run_id"])
        key=next(k for k in archive.manifest["artifacts"] if k.endswith("artifacts/raw"))
        stream=archive.artifact(key).chunks(1)
        self.assertEqual(next(stream),b"r")
        args=("seal",self.input/"wf_configs/runtime.json",handle["run_id"],self.root/"m","--apply")
        blocked=self.cli(*args,success=False)
        self.assertNotEqual(blocked.returncode,0)
        self.assertIn("active reader",blocked.stderr)
        stream.close();time.sleep(.1)
        with archive.materialize(key,self.root/"cache",100) as lease:
            self.assertEqual(lease.path.read_bytes(),b"raw")
            blocked=self.cli(*args,success=False)
            self.assertNotEqual(blocked.returncode,0)
            self.assertIn("active reader",blocked.stderr)
        time.sleep(.1)
        self.cli(*args)
        with self.assertRaises(OSError):
            next(archive.artifact(key).chunks())

    def test_shared_raw_blobs_survive_until_the_last_namespace_is_sealed(self):
        self.study["phases"]["run"]["tasks"]=[self.shell("printf shared-raw > raw; printf retained > summary",artifacts={"processed":["artifacts/summary"]})]
        self.write("study.json",self.study)
        first=self.start();self.finish(first)
        second=self.start();self.finish(second)
        manifest=self.inventory(first)
        key=next(k for k in manifest["artifacts"] if k.endswith("artifacts/raw"))
        blob=self.object(manifest["artifacts"][key])
        self.cli("seal",self.input/"wf_configs/runtime.json",first["run_id"],self.root/"m","--apply")
        self.assertIn(key,self.inventory(first)["removed"])
        self.assertTrue(blob.exists())
        self.cli("seal",self.input/"wf_configs/runtime.json",second["run_id"],self.root/"m","--apply")
        self.assertFalse(blob.exists())

    def test_explicit_full_reproduction_uses_captured_comparison_criteria(self):
        comparison=self.input/"compare.py"
        comparison.write_text("""import json,os
from pathlib import Path
reference=json.loads(Path(os.environ['WORKFLOW_REFERENCE_PRODUCTS_PATH']).read_text())
replay=json.loads(Path(os.environ['WORKFLOW_REPLAY_PRODUCTS_PATH']).read_text())
criteria=json.loads(Path(os.environ['WORKFLOW_COMPARISON_CRITERIA_PATH']).read_text())
def selected(view):
    return {p['key']:p['sha256'] for p in view['products'] if p['key'].endswith('/'+criteria['product'])}
a,b=selected(reference),selected(replay)
print(json.dumps({'passed':len(a)==1 and a==b,'report':{'reference':a,'replay':b}}))
""")
        self.study["phases"]["run"]["tasks"]=[self.shell("printf original-raw > raw; printf measured > summary.json",artifacts={"processed":["artifacts/summary.json"]})]
        self.study["verification"]={"python":{"script":"compare.py","environment":{"manager":"system","executable":sys.executable}},"criteria":{"product":"summary.json","comparison":"exact SHA-256 equality"}}
        self.runtime["workspace"]["max_bytes"]=2**31
        self.write("study.json",self.study);self.write("runtime.json",self.runtime)
        handle=self.start();self.assertEqual(self.finish(handle)["outcome"],"completed")
        # The authored comparison is now deliberately different. Replay must use
        # its captured original and the retained explicit criteria.
        comparison.write_text("raise RuntimeError('uncaptured comparison must never execute')")
        report=json.loads(self.cli("seal",self.input/"wf_configs/runtime.json",handle["run_id"],self.root/"m","--apply","--reproduce",timeout=300).stdout)
        self.assertTrue(report["reproduction"]["passed"])
        self.assertEqual(report["reproduction"]["criteria"]["study"]["comparison"],"exact SHA-256 equality")
        self.assertIsNotNone(report["reproduction_record"])
        self.assertTrue(self.inventory(handle)["removed"])
        replay=report["reproduction"]["report"]["replay"]
        self.assertTrue(self.inventory(replay)["removed"])

    def test_content_assertion_rejects_equal_seed_with_different_actual_inputs(self):
        self.study["phases"]["run"].update(max_concurrency=2, tasks=[
            self.shell(f"printf {value} > input.bin", artifacts={"reproduction": ["artifacts/input.bin"],
                       "shared_inputs": {"paired-mesh": "artifacts/input.bin"}})
            for value in ("one", "two")])
        self.write("study.json", self.study)
        handle = self.start()
        status = self.finish(handle)
        self.assertEqual(status["outcome"], "failed")
        self.assertIn("actual scientific contents differ", status["message"])

    def test_campaign_has_serial_members_and_study_owned_budgets(self):
        campaign = self.root / "campaign"
        campaign.mkdir()
        members = []
        external=self.root/"external.dat"
        external.write_bytes(b"frozen campaign dataset")
        for index, threads in enumerate((1, 3)):
            input = campaign / f"study-{index}"
            shutil.copytree(self.input, input)
            runtime = dict(self.runtime, threads=threads)
            (input / "wf_configs/runtime.json").write_text(json.dumps(runtime))
            study = dict(self.study, phases={"run": {"tasks": [self.shell("sleep .1; printf raw-member > raw; printf done > result",artifacts={"processed":["artifacts/result"]})]}})
            study["reproduction"]={"inputs":{"external":str(external)}}
            (input / "wf_configs/study.json").write_text(json.dumps(study))
            members.append(dict(id=f"s{index}", input=f"study-{index}", runner=str(BINARY)))
        (campaign / "campaign.json").write_text(json.dumps(dict(campaign_schema=1, studies=members)))
        policy = {k: self.runtime[k] for k in ("interface", "storage", "workspace")}
        (campaign / "runtime.json").write_text(json.dumps(policy))
        self.cli("check", campaign)
        policy["threads"] = 99
        (campaign / "runtime.json").write_text(json.dumps(policy))
        self.assertNotEqual(self.cli("check", campaign, success=False).returncode, 0)
        del policy["threads"]
        (campaign / "runtime.json").write_text(json.dumps(policy))
        handle = self.start(campaign)
        external.write_bytes(b"authored data changed after campaign launch")
        status=self.finish(handle)
        self.assertEqual(status["outcome"], "completed",status.get("message"))
        events = [json.loads(p.read_text()) for p in sorted((Path(handle["workspace"]) / "records").glob("event-*.json"))]
        lifecycle = [(e["kind"], e["data"]["study"]) for e in events if e["kind"] in ("study_started", "study_finished")]
        self.assertEqual(lifecycle, [("study_started", "s0"), ("study_finished", "s0"), ("study_started", "s1"), ("study_finished", "s1")])
        refs=[r for k,r in self.inventory(handle)["artifacts"].items() if k.endswith("reproduction/external-inputs/external")]
        self.assertEqual(len(refs),2)
        self.assertTrue(all(self.object(r).read_bytes()==b"frozen campaign dataset" for r in refs))
        report=json.loads(self.cli("seal",campaign/"runtime.json",handle["run_id"],self.root/"maintenance","--apply").stdout)
        self.assertTrue(report["plan"]["remove"])
        inventory=self.inventory(handle)
        raw=[r for k,r in inventory["artifacts"].items() if k.endswith("artifacts/raw")]
        self.assertEqual(len(raw),2)
        self.assertTrue(all(not self.object(r).exists() for r in raw))
        for member in (self.store/handle["run_id"]/"records").glob("member-*.json"):
            child=json.loads(member.read_text())["handle"]["run_id"]
            self.assertTrue((self.store/child/"seal.json").is_file())

if __name__ == "__main__":
    unittest.main(verbosity=2)
