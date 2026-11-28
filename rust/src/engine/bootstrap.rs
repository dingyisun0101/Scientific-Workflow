use super::{EngineJournal, launch::LaunchSpec};
use crate::{
    WorkflowError,
    artifact::ArtifactRole,
    storage::{Store, atomic_json},
    study::StudyPlan,
    workspace::{TransferContext, install},
};
use fs4::FileExt;
use scientific_workflow_protocol::Outcome;
use std::{
    io,
    path::Path,
    sync::{Arc, Mutex},
};

pub(crate) fn application(input: &Path) -> Result<(), WorkflowError> {
    let args = std::env::args_os().skip(1).collect::<Vec<_>>();
    if args.first().is_some_and(|s| s == "--workflow-engine") {
        let path = args
            .get(1)
            .ok_or_else(|| io::Error::other("missing engine launch specification"))?;
        return worker(Path::new(path));
    }
    let checking = args
        .first()
        .is_some_and(|s| s == "--workflow-check" || s == "check");
    let selected = if args.first().is_some_and(|s| {
        s == "--workflow-check" || s == "--workflow-start" || s == "--workflow-capture"
    }) {
        args.get(1).map(Path::new).unwrap_or(input)
    } else {
        input
    };
    if checking {
        println!("{}", serde_json::to_string(&crate::check(selected)?)?);
        return Ok(());
    }
    if args.first().is_some_and(|s| s == "--workflow-capture") {
        let handle = super::launch::start_mode(selected, true)?;
        println!("{}", serde_json::to_string(&handle)?);
        return Ok(());
    }
    let handle = super::start(selected)?;
    println!("{}", serde_json::to_string(&handle)?);
    if args.iter().any(|s| s == "--wait") {
        let status = handle.wait()?;
        if status.outcome != Outcome::Completed {
            return Err(io::Error::other(
                status
                    .message
                    .unwrap_or_else(|| format!("run ended: {:?}", status.outcome)),
            )
            .into());
        }
    } else if if selected.join("campaign.json").is_file() {
        crate::campaign::CampaignPlan::load(selected)?
            .settings
            .interface
            == crate::config::InterfaceMode::Dashboard
    } else {
        StudyPlan::load(selected)?.runtime_settings().interface
            == crate::config::InterfaceMode::Dashboard
    } {
        std::process::Command::new("workflow-dashboard")
            .arg(&handle.socket)
            .status()?;
    }
    Ok(())
}
fn worker(spec_path: &Path) -> Result<(), WorkflowError> {
    let spec: LaunchSpec = serde_json::from_reader(std::fs::File::open(spec_path)?)?;
    let lock = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(spec.handle.workspace.join("engine.lock"))?;
    FileExt::try_lock(&lock).map_err(io::Error::from)?;
    let store = Store::open(&spec.handle.storage)?;
    let journal = EngineJournal::new(&spec.handle.run_id, &spec.handle.workspace, store.clone())?;
    let _server = super::server::start(&spec.handle.socket, journal.clone())?;
    let heartbeat = journal.clone();
    std::thread::spawn(move || {
        while !heartbeat.snapshot().outcome.terminal() {
            std::thread::sleep(std::time::Duration::from_secs(1));
            if heartbeat.snapshot().outcome.terminal() {
                break;
            }
            if heartbeat
                .record("heartbeat", serde_json::json!({}))
                .is_err()
            {
                heartbeat.0.control.cancel();
                break;
            }
        }
    });
    let context = TransferContext {
        root: spec.handle.workspace.clone(),
        store: store.clone(),
        references: Arc::new(Mutex::new(Default::default())),
        remote: !matches!(
            spec.handle.storage,
            crate::artifact::StorageLocation::Filesystem { .. }
        ),
        max_bytes: spec.max_bytes,
        observer: Arc::new(journal.clone()),
        relocations: Arc::new(Mutex::new(Vec::new())),
        external_references: Arc::new(Mutex::new(Default::default())),
        manifest: Arc::new(Mutex::new(spec.manifest.clone())),
        assertions: Arc::new(Mutex::new(Default::default())),
    };
    install(Some(context));
    let mut manifest = spec.manifest;
    let result = (|| -> Result<(), WorkflowError> {
        if manifest.kind == "campaign" {
            let plan = crate::campaign::CampaignPlan::load(&spec.input)?;
            journal.record("engine_running", serde_json::json!({}))?;
            let mut executor = super::campaign::Executor {
                root: &spec.handle.workspace,
                storage: spec.handle.storage.clone(),
                journal: journal.clone(),
                manifest: &mut manifest,
            };
            crate::runtime::execute_campaign(&plan, &mut executor)?;
            return Ok(());
        }
        let mut study = StudyPlan::load(&spec.input)?;
        if let Some(path) =
            crate::provenance::restore_reuse(study.runtime_settings(), &spec.handle.workspace)?
        {
            study = study.with_recovery(path);
        }
        journal.record("engine_running", serde_json::json!({}))?;
        journal.record("study_started", serde_json::json!({"study":"study"}))?;
        let output = spec
            .handle
            .workspace
            .join("executions/study")
            .join(crate::storage::run_id())
            .join("raw");
        std::fs::create_dir_all(&output)?;
        let summary = crate::runtime::execute_at(study, || Ok(journal.clone()), output)?;
        journal.record("study_completed", summary.report())?;
        Ok(())
    })();
    let terminal = match &result {
        Ok(()) => Outcome::Completed,
        Err(_) if journal.0.control.cancelled() => Outcome::Cancelled,
        Err(_) => Outcome::Failed,
    };
    // Preserve partial and failed outputs too; only receipts represent reusable work.
    if let Err(error) = capture_results(&store, &spec.handle.workspace, &mut manifest) {
        journal.record(
            "engine_failed",
            serde_json::json!({"reason":error.to_string()}),
        )?;
        return Err(error.into());
    }
    manifest.outcome = terminal;
    store.put_json(
        &format!("{}/manifest.json", spec.handle.run_id),
        &manifest,
        &spec.handle.workspace,
        false,
    )?;
    let (kind, data) = match &result {
        Ok(()) => ("engine_completed", serde_json::json!({})),
        Err(_) if terminal == Outcome::Cancelled => ("engine_cancelled", serde_json::json!({})),
        Err(e) => ("engine_failed", serde_json::json!({"reason":e.to_string()})),
    };
    journal.record(kind, data)?;
    atomic_json(&spec.handle.workspace.join("manifest.json"), &manifest)?;
    crate::registry::index_manifest(&store, &manifest, &spec.handle.workspace)?;
    crate::workspace::cleanup_completed(&spec.handle.workspace, &store, &manifest)?;
    install(None);
    // Allow connected waiters to receive the final acknowledged snapshot.
    std::thread::sleep(std::time::Duration::from_millis(250));
    let _ = std::fs::remove_file(&spec.handle.socket);
    result
}
fn capture_results(
    store: &Store,
    root: &Path,
    manifest: &mut crate::artifact::RunManifest,
) -> io::Result<()> {
    fn walk(
        store: &Store,
        root: &Path,
        dir: &Path,
        manifest: &mut crate::artifact::RunManifest,
    ) -> io::Result<()> {
        if !dir.exists() {
            return Ok(());
        }
        for e in std::fs::read_dir(dir)? {
            let e = e?;
            if e.file_type()?.is_dir() {
                walk(store, root, &e.path(), manifest)?;
            } else {
                let path = e.path();
                if path.extension().is_some_and(|e| e == "wf-object") {
                    continue;
                }
                let key = path
                    .strip_prefix(root)
                    .unwrap()
                    .to_string_lossy()
                    .replace('\\', "/");
                let role = if key.contains("/processed/") {
                    ArtifactRole::Processed
                } else if key.ends_with("workflow-result.json")
                    || key.ends_with("config.json")
                    || key.ends_with("dependencies.json")
                    || key.ends_with("input-manifest.json")
                    || key.ends_with("program.json")
                    || key.ends_with("metadata.json")
                {
                    ArtifactRole::Record
                } else {
                    ArtifactRole::Raw
                };
                let previous = crate::workspace::remote_references()
                    .into_iter()
                    .find(|(p, _)| p == &path)
                    .map(|(_, r)| r);
                if let Some(reference) = &previous
                    && crate::artifact::digest_reader(std::fs::File::open(&path)?)?
                        != (reference.sha256.clone(), reference.bytes)
                {
                    return Err(io::Error::other(
                        "a committed output was modified by a later task",
                    ));
                }
                let role = previous.map(|r| r.role).unwrap_or(role);
                let reference = store.publish(&key, &path, role)?;
                manifest.artifacts.insert(key, reference);
            }
        }
        Ok(())
    }
    walk(store, root, &root.join("executions"), manifest)?;
    for (path, reference) in crate::workspace::remote_references()
        .into_iter()
        .chain(crate::workspace::external_references())
    {
        if path.starts_with(root) {
            manifest.artifacts.insert(reference.key.clone(), reference);
        }
    }
    Ok(())
}
