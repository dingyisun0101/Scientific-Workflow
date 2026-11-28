use crate::{
    runtime::{PresentationFailure, RunControl, RuntimeEvent, RuntimeObserver},
    storage::{Store, atomic_json, utc_now},
};
use scientific_workflow_protocol::{Event, Outcome, Status, VERSION};
use serde_json::{Value, json};
use std::{
    io::{self},
    path::{Path, PathBuf},
    sync::{Arc, Condvar, Mutex},
    time::Instant,
};

#[derive(Clone)]
pub(crate) struct EngineJournal(pub(crate) Arc<Inner>);
pub(crate) struct Inner {
    pub(crate) state: Mutex<Status>,
    pub(crate) wake: Condvar,
    pub(crate) control: RunControl,
    root: PathBuf,
    store: Store,
    start: Instant,
    active_start: Instant,
    remote: Mutex<u64>,
    pub(crate) committed: std::sync::atomic::AtomicU64,
}
impl EngineJournal {
    pub(crate) fn new(id: &str, root: &Path, store: Store) -> io::Result<Self> {
        std::fs::create_dir_all(root.join("records"))?;
        let control = RunControl::default();
        let status = Status {
            version: VERSION,
            run_id: id.into(),
            sequence: 0,
            updated_at: utc_now(),
            pid: std::process::id(),
            outcome: Outcome::Starting,
            pause_reason: None,
            control: "running".into(),
            study: None,
            tasks: Default::default(),
            allocations: json!({}),
            message: None,
            wall_ms: 0,
            active_ms: 0,
        };
        let active_start = control.now();
        let this = Self(Arc::new(Inner {
            state: Mutex::new(status),
            wake: Condvar::new(),
            control,
            root: root.into(),
            store,
            start: Instant::now(),
            active_start,
            remote: Mutex::new(0),
            committed: std::sync::atomic::AtomicU64::new(0),
        }));
        this.record("engine_started", json!({"pid":std::process::id()}))?;
        Ok(this)
    }
    pub(crate) fn snapshot(&self) -> Status {
        let mut status = self.0.state.lock().unwrap().clone();
        if status.outcome.terminal()
            && self.0.committed.load(std::sync::atomic::Ordering::Acquire) < status.sequence
        {
            status.outcome = Outcome::Running;
            status.message = Some("committing final durable records".into());
        }
        status.control = self.0.control.status().into();
        status.pause_reason = if self.0.control.storage_paused() {
            Some("storage_pressure".into())
        } else if self.0.control.disk_paused() {
            Some("disk_pressure".into())
        } else if self.0.control.paused() {
            Some("manual".into())
        } else {
            None
        };
        status
    }
    pub(crate) fn record(&self, kind: &str, data: Value) -> io::Result<()> {
        let sequence = self.record_local(kind, data)?;
        self.flush_remote(sequence)
    }
    pub(crate) fn record_control(&self, kind: &str, data: Value) -> io::Result<()> {
        let sequence = self.record_local(kind, data)?;
        let this = self.clone();
        std::thread::spawn(move || {
            let _ = this.flush_remote(sequence);
        });
        Ok(())
    }
    fn record_local(&self, kind: &str, data: Value) -> io::Result<u64> {
        let mut status = self
            .0
            .state
            .lock()
            .map_err(|_| io::Error::other("journal lock poisoned"))?;
        status.control = self.0.control.status().into();
        status.sequence += 1;
        status.updated_at = utc_now();
        status.wall_ms = self.0.start.elapsed().as_millis() as u64;
        status.active_ms = self
            .0
            .control
            .now()
            .saturating_duration_since(self.0.active_start)
            .as_millis() as u64;
        status.pause_reason = if self.0.control.storage_paused() {
            Some("storage_pressure".into())
        } else if self.0.control.disk_paused() {
            Some("disk_pressure".into())
        } else if self.0.control.paused() {
            Some("manual".into())
        } else {
            None
        };
        if kind == "engine_running" {
            status.outcome = Outcome::Running;
        }
        if kind == "study_started" {
            status.study = data["study"].as_str().map(str::to_owned);
        }
        if kind == "engine_completed" {
            status.outcome = Outcome::Completed;
        }
        if kind == "engine_failed" {
            status.outcome = Outcome::Failed;
            status.message = data["reason"].as_str().map(str::to_owned);
        }
        if kind == "engine_cancelled" {
            status.outcome = Outcome::Cancelled;
        }
        if kind == "thread_allocations" {
            status.allocations = data.clone();
        }
        if let (Some(identity), Some(replicate)) =
            (data["identity"].as_str(), data["replicate"].as_u64())
        {
            let key = format!(
                "{}/{replicate}/{identity}",
                status.study.as_deref().unwrap_or("study")
            );
            let active_ms = status.active_ms;
            let task = status.tasks.entry(key).or_insert_with(|| json!({}));
            if let Some(fields) = data.as_object() {
                for (k, v) in fields {
                    task[k] = v.clone();
                }
            }
            task["event"] = kind.into();
            if kind == "task_started" {
                task["active_ms_start"] = active_ms.into();
            }
            let done = task["iteration"]
                .as_u64()
                .or_else(|| task["completed"].as_u64());
            let total = task["target_iteration"]
                .as_u64()
                .or_else(|| task["total"].as_u64());
            if let (Some(done), Some(total), Some(start)) =
                (done, total, task["active_ms_start"].as_u64())
            {
                let elapsed = active_ms.saturating_sub(start) as f64 / 1000.;
                if done > 0 && elapsed > 0. {
                    task["throughput_per_second"] = (done as f64 / elapsed).into();
                    task["eta_seconds"] =
                        (total.saturating_sub(done) as f64 * elapsed / done as f64).into();
                }
            }
        }
        // The durable event log retains every task; snapshots stay bounded.
        while !status.tasks.is_empty()
            && (status.tasks.len() > 512
                || serde_json::to_vec(&*status)
                    .map_err(io::Error::other)?
                    .len()
                    > 2 * 1024 * 1024)
        {
            let key = status
                .tasks
                .iter()
                .find(|(_, v)| {
                    matches!(
                        v["event"].as_str(),
                        Some("task_completed" | "task_failed" | "task_reused")
                    )
                })
                .or_else(|| status.tasks.iter().next())
                .unwrap()
                .0
                .clone();
            status.tasks.remove(&key);
        }
        let event = Event {
            sequence: status.sequence,
            at: status.updated_at.clone(),
            kind: kind.into(),
            data,
        };
        let records = self.0.root.join("records");
        let segment = records.join(format!("event-{:012}.json", event.sequence));
        atomic_json(&segment, &event)?;
        atomic_json(&records.join("status.json"), &*status)?;
        let sequence = status.sequence;
        self.0.wake.notify_all();
        Ok(sequence)
    }
    fn flush_remote(&self, required: u64) -> io::Result<()> {
        let mut acknowledged = self
            .0
            .remote
            .lock()
            .map_err(|_| io::Error::other("remote journal lock poisoned"))?;
        let mut failures = 0;
        loop {
            let snapshot = self.0.state.lock().unwrap().clone();
            let operation = (|| -> io::Result<()> {
                while *acknowledged < snapshot.sequence {
                    let sequence = *acknowledged + 1;
                    let segment = self
                        .0
                        .root
                        .join(format!("records/event-{sequence:012}.json"));
                    match self.0.store.backend.write(
                        &format!("{}/records/event-{sequence:012}.json", snapshot.run_id),
                        &segment,
                        true,
                    ) {
                        Ok(()) => {}
                        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
                            let stored: Event = self.0.store.json(&format!(
                                "{}/records/event-{sequence:012}.json",
                                snapshot.run_id
                            ))?;
                            let local: Event =
                                serde_json::from_reader(std::fs::File::open(&segment)?)
                                    .map_err(io::Error::other)?;
                            if serde_json::to_value(stored).map_err(io::Error::other)?
                                != serde_json::to_value(local).map_err(io::Error::other)?
                            {
                                return Err(io::Error::other(
                                    "committed event conflicts with local journal",
                                ));
                            }
                        }
                        Err(error) => return Err(error),
                    }
                    *acknowledged = sequence;
                    if sequence > 256 {
                        let _ = std::fs::remove_file(
                            self.0
                                .root
                                .join(format!("records/event-{:012}.json", sequence - 256)),
                        );
                    }
                }
                self.0.store.put_json(
                    &format!("{}/records/status.json", snapshot.run_id),
                    &snapshot,
                    &self.0.root,
                    false,
                )?;
                Ok(())
            })();
            match operation {
                Ok(()) => {
                    self.0.control.storage_pressure("journal", true);
                    self.0
                        .committed
                        .store(snapshot.sequence, std::sync::atomic::Ordering::Release);
                    self.0.wake.notify_all();
                    if snapshot.sequence >= required {
                        return Ok(());
                    }
                }
                Err(error) => {
                    failures += 1;
                    if self.0.control.cancelled() {
                        return Err(error);
                    }
                    if failures >= 3 {
                        self.0.control.storage_pressure("journal", false);
                    }
                    std::thread::sleep(std::time::Duration::from_millis(
                        (failures * 200).min(2000),
                    ));
                }
            }
        }
    }
    pub(crate) fn events(&self, after: u64) -> io::Result<Vec<Event>> {
        let last = self.snapshot().sequence;
        let mut events = Vec::new();
        let mut size = 0;
        for sequence in (after.saturating_add(1))..=last {
            let segment = self
                .0
                .root
                .join(format!("records/event-{sequence:012}.json"));
            let bytes = match std::fs::read(&segment) {
                Ok(bytes) => bytes,
                Err(error) if error.kind() == io::ErrorKind::NotFound => {
                    use std::io::Read;
                    let mut bytes = Vec::new();
                    self.0
                        .store
                        .backend
                        .read(&format!(
                            "{}/records/event-{sequence:012}.json",
                            self.snapshot().run_id
                        ))?
                        .take(2 * 1024 * 1024)
                        .read_to_end(&mut bytes)?;
                    bytes
                }
                Err(error) => return Err(error),
            };
            size += bytes.len();
            if size > 2 * 1024 * 1024 && !events.is_empty() {
                break;
            }
            events.push(serde_json::from_slice(&bytes).map_err(io::Error::other)?);
            if events.len() >= 256 {
                break;
            }
        }
        Ok(events)
    }
}
impl RuntimeObserver for EngineJournal {
    fn publish(&self, event: RuntimeEvent<'_>) -> Result<(), PresentationFailure> {
        let value = serde_json::to_value(event)?;
        let kind = value["type"].as_str().unwrap_or("runtime").to_owned();
        self.record(&kind, value)?;
        Ok(())
    }
    fn cancellation_requested(&self) -> Result<bool, PresentationFailure> {
        Ok(self.0.control.cancelled())
    }
    fn control(&self) -> RunControl {
        self.0.control.clone()
    }
    fn finish(&self) -> Result<(), PresentationFailure> {
        Ok(())
    }
}

impl crate::workspace::TransferObserver for EngineJournal {
    fn blocked(&self, reason: &str) {
        self.0.control.storage_pressure("objects", false);
        let _ = self.record_control("storage_blocked", json!({"reason":reason}));
    }
    fn recovered(&self) {
        self.0.control.storage_pressure("objects", true);
        let _ = self.record_control("storage_ready", json!({"requires_explicit_resume":true}));
    }
    fn cancelled(&self) -> bool {
        self.0.control.cancelled()
    }
    fn wait_for_resume(&self) -> io::Result<()> {
        let cancel = std::sync::atomic::AtomicBool::new(false);
        self.0.control.checkpoint(&cancel);
        if self.0.control.cancelled() {
            Err(io::Error::new(
                io::ErrorKind::Interrupted,
                "upload cancelled while waiting for explicit resume",
            ))
        } else {
            Ok(())
        }
    }
}
