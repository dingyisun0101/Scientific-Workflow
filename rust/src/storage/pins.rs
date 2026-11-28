//! Publication pins fence garbage collection until a manifest owns verified bytes.
use super::Backend;
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeSet,
    io,
    sync::{
        Arc, Condvar, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};
#[derive(Clone, Serialize, Deserialize)]
struct Writer {
    owner: String,
    host: String,
    pid: u32,
    start: String,
    expires: i64,
}
#[derive(Serialize, Deserialize)]
struct Pin {
    owner: String,
    sha256: String,
}
struct State {
    alive: AtomicBool,
    started: AtomicBool,
    lost: AtomicBool,
    pins: Mutex<BTreeSet<String>>,
    wait: Mutex<()>,
    wake: Condvar,
}
pub(crate) struct PublicationPins {
    backend: Arc<dyn Backend>,
    writer: Writer,
    state: Arc<State>,
}
fn now() -> i64 {
    time::OffsetDateTime::now_utc().unix_timestamp()
}
fn start(pid: u32) -> Option<String> {
    std::fs::read_to_string(format!("/proc/{pid}/stat"))
        .ok()?
        .rsplit_once(") ")?
        .1
        .split_whitespace()
        .nth(19)
        .map(str::to_owned)
}
fn raw_json(backend: &dyn Backend, key: &str, value: &impl Serialize) -> io::Result<()> {
    let root =
        std::env::temp_dir().join(format!("workflow-metadata-{}", unsafe { libc::geteuid() }));
    std::fs::create_dir_all(&root)?;
    let path = root.join(format!("pin-{}.json", super::run_id()));
    super::atomic_json(&path, value)?;
    let result = backend.write(key, &path, false);
    let _ = std::fs::remove_file(path);
    result
}
impl PublicationPins {
    pub(crate) fn new(backend: Arc<dyn Backend>) -> Self {
        static SEQUENCE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let pid = std::process::id();
        let nonce = format!(
            "{}:{}:{}:{}:{}",
            crate::workspace::host_id(),
            pid,
            start(pid).unwrap_or_default(),
            super::run_id(),
            SEQUENCE.fetch_add(1, Ordering::Relaxed)
        );
        Self {
            backend,
            writer: Writer {
                owner: crate::artifact::digest_bytes(nonce.as_bytes()),
                host: crate::workspace::host_id(),
                pid,
                start: start(pid).unwrap_or_default(),
                expires: now() + 300,
            },
            state: Arc::new(State {
                alive: AtomicBool::new(true),
                started: AtomicBool::new(false),
                lost: AtomicBool::new(false),
                pins: Mutex::new(BTreeSet::new()),
                wait: Mutex::new(()),
                wake: Condvar::new(),
            }),
        }
    }
    fn heartbeat(&self) -> io::Result<()> {
        let mut writer = self.writer.clone();
        writer.expires = now() + 300;
        raw_json(
            &*self.backend,
            &format!("writers/{}.json", writer.owner),
            &writer,
        )
    }
    pub(crate) fn check_gc(&self) -> io::Result<()> {
        match self.backend.read("gc-lock.json") {
            Ok(_) => Err(io::Error::new(
                io::ErrorKind::WouldBlock,
                "storage retention maintenance is fencing artifact publication",
            )),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(e),
        }
    }
    pub(crate) fn pin(&self, sha: &str) -> io::Result<()> {
        self.check_gc()?;
        if !self.state.started.load(Ordering::Acquire) || self.state.lost.load(Ordering::Acquire) {
            self.heartbeat()?;
        }
        if !self.state.started.swap(true, Ordering::AcqRel) {
            let state = self.state.clone();
            let backend = self.backend.clone();
            let mut writer = self.writer.clone();
            std::thread::spawn(move || {
                while state.alive.load(Ordering::Acquire) {
                    let lock = state.wait.lock().unwrap();
                    let _ = state.wake.wait_timeout(lock, Duration::from_secs(20));
                    if !state.alive.load(Ordering::Acquire) {
                        break;
                    }
                    writer.expires = now() + 300;
                    if raw_json(
                        &*backend,
                        &format!("writers/{}.json", writer.owner),
                        &writer,
                    )
                    .is_err()
                    {
                        state.lost.store(true, Ordering::Release);
                    }
                }
            });
        }
        let mut pins = self.state.pins.lock().unwrap();
        if !pins.contains(sha) {
            raw_json(
                &*self.backend,
                &format!(
                    "pins/{}.json",
                    crate::artifact::digest_bytes(
                        format!("{}/{sha}", self.writer.owner).as_bytes()
                    )
                ),
                &Pin {
                    owner: self.writer.owner.clone(),
                    sha256: sha.into(),
                },
            )?;
            pins.insert(sha.into());
        }
        self.check_gc()
    }
    pub(crate) fn prepare_manifest(
        &self,
        manifest: &crate::artifact::RunManifest,
    ) -> io::Result<()> {
        self.check_gc()?;
        if !self.state.pins.lock().unwrap().is_empty() {
            self.heartbeat()?;
        }
        self.check_gc()?;
        if self.state.lost.load(Ordering::Acquire) {
            let pins = self.state.pins.lock().unwrap().clone();
            for (key, r) in &manifest.artifacts {
                if pins.contains(&r.sha256) && !manifest.removed.contains(key) {
                    let (sha, bytes) = crate::artifact::digest_reader(
                        self.backend.read(&format!("objects/{}", r.sha256))?,
                    )?;
                    if sha != r.sha256 || bytes != r.bytes {
                        return Err(io::Error::new(
                            io::ErrorKind::InvalidData,
                            "publication lost verified bytes while its storage lease was unavailable",
                        ));
                    }
                }
            }
            self.state.lost.store(false, Ordering::Release);
        }
        Ok(())
    }
    pub(crate) fn committed(&self, manifest: &crate::artifact::RunManifest) -> io::Result<()> {
        let live = manifest
            .artifacts
            .iter()
            .filter(|(key, _)| !manifest.removed.contains(key))
            .map(|(_, r)| r.sha256.clone())
            .collect::<BTreeSet<_>>();
        let mut pins = self.state.pins.lock().unwrap();
        let done = pins.intersection(&live).cloned().collect::<Vec<_>>();
        for sha in done {
            self.backend.remove(&format!(
                "pins/{}.json",
                crate::artifact::digest_bytes(format!("{}/{sha}", self.writer.owner).as_bytes())
            ))?;
            pins.remove(&sha);
        }
        Ok(())
    }
}
impl Drop for PublicationPins {
    fn drop(&mut self) {
        self.state.alive.store(false, Ordering::Release);
        self.state.wake.notify_all();
    }
}
pub(crate) fn live_pins(backend: &dyn Backend) -> io::Result<BTreeSet<String>> {
    let mut writers = std::collections::HashMap::new();
    let mut live = BTreeSet::new();
    for key in backend.list("pins/")? {
        let pin: Pin = serde_json::from_reader(backend.read(&key)?).map_err(io::Error::other)?;
        let active = if let Some(active) = writers.get(&pin.owner) {
            *active
        } else {
            let writer: Writer =
                serde_json::from_reader(backend.read(&format!("writers/{}.json", pin.owner))?)
                    .map_err(io::Error::other)?;
            let active = if writer.host == crate::workspace::host_id() {
                start(writer.pid).as_deref() == Some(writer.start.as_str())
            } else {
                writer.expires > now()
            };
            writers.insert(pin.owner.clone(), active);
            active
        };
        if active {
            live.insert(pin.sha256);
        }
    }
    Ok(live)
}
