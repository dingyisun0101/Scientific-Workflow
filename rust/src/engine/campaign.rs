//! Model-linked member engines remain strictly serial and share a captured destination binding.
use super::{
    EngineJournal,
    launch::{RunHandle, copy_tree},
};
use crate::{
    artifact::{RunManifest, StorageLocation},
    runtime::StudyExecutor,
    storage::{Store, atomic_json},
};
use scientific_workflow_protocol::Outcome;
use std::{io, path::Path, time::Duration};
pub(super) struct Executor<'a> {
    pub root: &'a Path,
    pub storage: StorageLocation,
    pub journal: EngineJournal,
    pub manifest: &'a mut RunManifest,
}
impl StudyExecutor for Executor<'_> {
    fn cancelled(&self) -> bool {
        self.journal.0.control.cancelled()
    }
    fn execute(&mut self, id: &str, _input: &Path, _runner: &Path) -> io::Result<()> {
        self.journal
            .record("study_started", serde_json::json!({"study":id}))?;
        let handle: RunHandle = serde_json::from_reader(std::fs::File::open(
            self.root.join(format!("records/prepared-member-{id}.json")),
        )?)
        .map_err(io::Error::other)?;
        super::launch::spawn_prepared(&handle).map_err(io::Error::other)?;
        let pid = handle.client()?.status()?.pid;
        let _member_guard = crate::workspace::ProcessGuard::new(pid)?;
        let mut cursor = 0;
        let mut pause = false;
        let status = loop {
            match handle.client() {
                Ok(client) => {
                    if self.journal.0.control.cancelled() {
                        let _ = client.cancel();
                    }
                    let now = self.journal.0.control.paused();
                    if now != pause {
                        if now {
                            let _ = client.pause();
                        } else {
                            let _ = client.resume();
                        }
                        pause = now;
                    }
                    let response = client
                        .events(cursor)
                        .map_err(|e| io::Error::other(format!("read member socket events: {e}")))?;
                    for event in response.events {
                        cursor = event.sequence;
                        let mut data = event.data;
                        data["study"] = id.into();
                        data["member_run"] = handle.run_id.clone().into();
                        data["member_sequence"] = event.sequence.into();
                        let kind = if event.kind.starts_with("engine_")
                            || event.kind.starts_with("study_")
                            || event.kind == "heartbeat"
                        {
                            format!("member_{}", event.kind)
                        } else {
                            event.kind
                        };
                        self.journal.record(&kind, data)?;
                    }
                    if response.status.outcome.terminal() {
                        break response.status;
                    }
                }
                Err(_) => {
                    break handle.wait().map_err(|e| {
                        io::Error::other(format!("read member durable outcome: {e}"))
                    })?;
                }
            }
            std::thread::sleep(Duration::from_millis(100));
        };
        let archive = crate::open_run(&self.storage, &handle.run_id)
            .map_err(|e| io::Error::other(format!("open member authoritative inventory: {e}")))?;
        for (key, r) in &archive.manifest().artifacts {
            let mut r = r.clone();
            let logical = format!("executions/{id}/{}/{key}", handle.run_id);
            r.key = logical.clone();
            self.manifest.artifacts.insert(logical, r);
        }
        let store = Store::open(&self.storage)?;
        store.put_json(&format!("{}/records/member-{id}.json",self.manifest.run_id),&serde_json::json!({"handle":handle,"outcome":status.outcome,"binding":{"storage":self.storage}}),self.root,false).map_err(|e|io::Error::other(format!("commit member binding: {e}")))?;
        self.journal.record(
            "study_finished",
            serde_json::json!({"study":id,"outcome":status.outcome}),
        )?;
        if status.outcome == Outcome::Completed {
            Ok(())
        } else {
            Err(io::Error::other(format!(
                "member ended {:?}",
                status.outcome
            )))
        }
    }
}

/// Freeze every member before the parent admits any scientific task.
pub(super) fn capture_members(
    store: &Store,
    root: &Path,
    input: &Path,
    storage: &StorageLocation,
    inventory: &mut crate::provenance::CaptureInventory,
) -> io::Result<()> {
    let plan = crate::campaign::CampaignPlan::load(input).map_err(io::Error::other)?;
    for member in &plan.declaration.studies {
        let id = &member.id;
        let effective = root.join("member-inputs").join(id);
        std::fs::create_dir_all(&effective)?;
        copy_tree(&input.join(&member.input), &effective)?;
        let runtime_path = effective.join("wf_configs/runtime.json");
        let mut runtime: serde_json::Value =
            serde_json::from_reader(std::fs::File::open(&runtime_path)?)
                .map_err(io::Error::other)?;
        runtime["storage"] = serde_json::to_value(storage).map_err(io::Error::other)?;
        runtime["workspace"]["root"] = root
            .join("member-workspaces")
            .join(id)
            .to_string_lossy()
            .into_owned()
            .into();
        runtime["interface"] = "headless".into();
        atomic_json(&runtime_path, &runtime)?;
        let runner = if member.runner.is_absolute() {
            member.runner.clone()
        } else {
            input.join(&member.runner)
        };
        let result = std::process::Command::new(runner)
            .arg("--workflow-capture")
            .arg(&effective)
            .output()?;
        if !result.status.success() {
            return Err(io::Error::other(format!(
                "capture member {id}: {}",
                String::from_utf8_lossy(&result.stderr)
            )));
        }
        let handle: RunHandle = serde_json::from_slice(&result.stdout).map_err(io::Error::other)?;
        atomic_json(
            &root.join(format!("records/prepared-member-{id}.json")),
            &handle,
        )?;
        let binding = serde_json::json!({"handle":handle,"binding":{"storage":storage}});
        let parent_id = root.file_name().unwrap().to_string_lossy();
        store.put_json(
            &format!("{parent_id}/records/member-{id}.json"),
            &binding,
            root,
            false,
        )?;
        let archive = crate::open_run(storage, &handle.run_id)?;
        for (key, reference) in &archive.manifest().artifacts {
            let mut reference = reference.clone();
            let key = format!("executions/{id}/{}/{key}", handle.run_id);
            reference.key = key.clone();
            inventory.insert(key, reference);
        }
    }
    Ok(())
}
