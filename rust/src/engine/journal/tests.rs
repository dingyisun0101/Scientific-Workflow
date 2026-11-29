use super::*;
use crate::{artifact::StorageLocation, storage::Backend};
use std::{
    io::Read,
    sync::atomic::{AtomicBool, Ordering},
    time::Duration,
};

struct Fixture {
    journal: Option<EngineJournal>,
    root: PathBuf,
}
impl Fixture {
    fn new() -> Self {
        let root = std::env::temp_dir().join(format!(
            "workflow-journal-test-{}",
            crate::storage::run_id()
        ));
        let store = Store::open(&StorageLocation::Filesystem {
            root: root.join("store"),
        })
        .unwrap();
        let journal =
            EngineJournal::new(&crate::storage::run_id(), &root.join("work"), store).unwrap();
        Self {
            journal: Some(journal),
            root,
        }
    }
    fn journal(&self) -> EngineJournal {
        self.journal.as_ref().unwrap().clone()
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        self.journal.take();
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

#[derive(Default)]
struct Gate {
    blocked: Mutex<bool>,
    wake: Condvar,
    entered: AtomicBool,
}
impl Gate {
    fn release(&self) {
        *self.blocked.lock().unwrap() = false;
        self.wake.notify_all();
    }
}
struct Delayed {
    backend: Arc<dyn Backend>,
    gate: Arc<Gate>,
}
impl Backend for Delayed {
    fn read(&self, key: &str) -> io::Result<Box<dyn Read + Send>> {
        self.backend.read(key)
    }
    fn write(&self, key: &str, path: &Path, create_only: bool) -> io::Result<()> {
        let mut blocked = self.gate.blocked.lock().unwrap();
        if *blocked {
            self.gate.entered.store(true, Ordering::Release);
            self.gate.wake.notify_all();
        }
        while *blocked {
            blocked = self.gate.wake.wait(blocked).unwrap();
        }
        self.backend.write(key, path, create_only)
    }
    fn write_stream(
        &self,
        key: &str,
        reader: Box<dyn Read + Send>,
        bytes: u64,
        create_only: bool,
    ) -> io::Result<()> {
        self.backend.write_stream(key, reader, bytes, create_only)
    }
    fn remove(&self, key: &str) -> io::Result<()> {
        self.backend.remove(key)
    }
    fn list(&self, prefix: &str) -> io::Result<Vec<String>> {
        self.backend.list(prefix)
    }
}

#[test]
fn eighty_three_tasks_and_sixteen_producers_do_not_wait_for_remote_progress_io() {
    let mut fixture = Fixture::new();
    let initial = fixture.journal.take().unwrap();
    let gate = Arc::new(Gate::default());
    let mut store = initial.0.store.clone();
    store.backend = Arc::new(Delayed {
        backend: store.backend.clone(),
        gate: gate.clone(),
    });
    drop(initial);
    let journal = EngineJournal::new(
        &crate::storage::run_id(),
        &fixture.root.join("concurrent"),
        store,
    )
    .unwrap();
    fixture.journal = Some(journal.clone());
    journal.record("engine_running", json!({})).unwrap();
    for task in 0..83 {
        journal
            .record(
                "task_planned",
                json!({"replicate":0,"identity":task.to_string(),"label":"case"}),
            )
            .unwrap();
    }
    *gate.blocked.lock().unwrap() = true;
    journal
        .record(
            "task_progress",
            json!({"replicate":0,"identity":"0","iteration":1}),
        )
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(5);
    while !gate.entered.load(Ordering::Acquire) && Instant::now() < deadline {
        std::thread::yield_now();
    }
    if !gate.entered.load(Ordering::Acquire) {
        gate.release();
        panic!("writer did not reach the slow backend");
    }
    let (done, receive) = std::sync::mpsc::channel();
    let start = Instant::now();
    let mut producers = Vec::new();
    for task in 0..16 {
        let journal = journal.clone();
        let done = done.clone();
        producers.push(std::thread::spawn(move || {
            for iteration in 1..=1000 {
                journal.record("task_progress", json!({"replicate":0,"identity":task.to_string(),"iteration":iteration,"target_iteration":1000})).unwrap();
            }
            done.send(()).unwrap();
        }));
    }
    let progress_finished = (0..16).all(|_| receive.recv_timeout(Duration::from_secs(10)).is_ok());
    let elapsed = start.elapsed();
    // Local control acknowledgement and snapshots remain reachable while remote I/O is blocked.
    let (control_done, control_receive) = std::sync::mpsc::channel();
    let controller = journal.clone();
    let control_worker = std::thread::spawn(move || {
        let result = controller.record_control("control_acknowledged", json!({"command":"pause"}));
        let snapshot = controller.snapshot();
        let _ = control_done.send((result, snapshot));
    });
    let control_result = control_receive.recv_timeout(Duration::from_secs(5));
    gate.release();
    for producer in producers {
        producer.join().unwrap();
    }
    control_worker.join().unwrap();
    let (control_result, snapshot) =
        control_result.expect("control/status waited for remote publication");
    assert!(
        progress_finished,
        "scientific progress waited for a blocked backend"
    );
    control_result.unwrap();
    assert_eq!(snapshot.tasks.len(), 83);
    for task in 0..16 {
        journal
            .record(
                "task_completed",
                json!({"replicate":0,"identity":task.to_string()}),
            )
            .unwrap();
    }
    journal.record("engine_completed", json!({})).unwrap();
    let final_status = journal.snapshot();
    assert_eq!(final_status.outcome, Outcome::Completed);
    for task in 0..16 {
        assert_eq!(
            final_status.tasks[&format!("study/0/{task}")]["iteration"],
            1000
        );
        assert_eq!(
            final_status.tasks[&format!("study/0/{task}")]["event"],
            "task_completed"
        );
    }
    let events = journal.events(0).unwrap();
    assert_eq!(events.len() as u64, final_status.sequence);
    assert!(
        events.len() < 200,
        "telemetry was not coalesced: {}",
        events.len()
    );
    for (index, event) in events.iter().enumerate() {
        assert_eq!(event.sequence, index as u64 + 1);
    }
    println!(
        "83 tasks / 16 producers / 16000 progress updates: {elapsed:?}; {} persisted events",
        events.len()
    );
}

#[test]
fn terminal_outcome_requires_authoritative_ack_and_late_progress_cannot_reopen_it() {
    let fixture = Fixture::new();
    let journal = fixture.journal();
    journal.record("engine_running", json!({})).unwrap();
    journal
        .record(
            "task_progress",
            json!({"replicate":0,"identity":"a","iteration":7}),
        )
        .unwrap();
    // Split the local terminal commit from remote publication to test the barrier directly.
    let remote_guard = journal.0.remote.lock().unwrap();
    let sequence = journal
        .record_local(Some(("engine_completed", json!({}))))
        .unwrap();
    assert_eq!(journal.snapshot().outcome, Outcome::Running);
    drop(remote_guard);
    journal.flush_remote(sequence).unwrap();
    assert_eq!(journal.snapshot().outcome, Outcome::Completed);
    journal
        .record(
            "task_progress",
            json!({"replicate":0,"identity":"a","iteration":8}),
        )
        .unwrap();
    journal.record("heartbeat", json!({})).unwrap();
    assert_eq!(journal.snapshot().sequence, sequence);
    assert_eq!(journal.snapshot().tasks["study/0/a"]["iteration"], 7);
    let persisted: Status = journal
        .0
        .store
        .json(&format!(
            "{}/records/status.json",
            journal.snapshot().run_id
        ))
        .unwrap();
    assert_eq!(persisted.outcome, Outcome::Completed);
    assert_eq!(persisted.sequence, sequence);
}

#[test]
fn failed_local_progress_batch_is_retried_without_exposing_missing_replay_sequences() {
    let fixture = Fixture::new();
    let journal = fixture.journal();
    let previous = journal.snapshot().sequence;
    let records = journal.0.root.join("records");
    std::fs::remove_dir_all(&records).unwrap();
    std::fs::write(&records, b"blocked").unwrap();
    journal
        .record(
            "task_progress",
            json!({"replicate":0,"identity":"a","iteration":9}),
        )
        .unwrap();
    assert!(journal.record_local(None).is_err());
    assert_eq!(journal.snapshot().sequence, previous);
    std::fs::remove_file(&records).unwrap();
    std::fs::create_dir(&records).unwrap();
    journal.finish().unwrap();
    assert_eq!(journal.snapshot().tasks["study/0/a"]["iteration"], 9);
    assert_eq!(journal.events(previous).unwrap()[0].sequence, previous + 1);
}

#[test]
fn terminal_acknowledgement_is_synchronized_with_the_wait_predicate() {
    let fixture = Fixture::new();
    let journal = fixture.journal();
    let sequence = journal
        .record_local(Some(("engine_completed", json!({}))))
        .unwrap();
    let state = journal.0.state.lock().unwrap();
    let previous = journal.0.committed.load(Ordering::Acquire);
    let (ready, started) = std::sync::mpsc::channel();
    let (done, finished) = std::sync::mpsc::channel();
    let publisher = journal.clone();
    let worker = std::thread::spawn(move || {
        ready.send(()).unwrap();
        publisher.acknowledge(sequence).unwrap();
        done.send(()).unwrap();
    });
    started.recv_timeout(Duration::from_secs(5)).unwrap();
    let premature = finished.recv_timeout(Duration::from_millis(100));
    let observed = journal.0.committed.load(Ordering::Acquire);
    drop(state);
    if premature.is_err() {
        finished.recv_timeout(Duration::from_secs(5)).unwrap();
    }
    worker.join().unwrap();
    assert!(
        premature.is_err(),
        "commit raced between a wait predicate check and parking"
    );
    assert_eq!(observed, previous);
    assert_eq!(journal.snapshot().outcome, Outcome::Completed);
}
