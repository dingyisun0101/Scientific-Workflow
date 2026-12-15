//! Failure-atomic observation staging with bounded payload memory and lazy spill.
use super::{PersistenceError, StateWriterWorker, jsonl_format::EncodedStateRecord};
use crate::{
    observation::{ObservationError, ObservationSink},
    state::StateTime,
};
use std::{
    fs::{File, OpenOptions},
    io::{self, Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

/// Distinguishes private spill files without replacing any existing artifact.
static SEQUENCE: AtomicU64 = AtomicU64::new(0);

/// One indivisible, already encoded record; payload bytes stay in memory or spill.
struct Record {
    stream: String,
    time: StateTime,
    bytes: usize,
}

/// Small batches avoid I/O. Larger batches use one private sequential file.
enum Payloads {
    Memory(Vec<Vec<u8>>),
    Spilled(Spool),
}

/// Owns uncommitted records until every serializer succeeds. Encoded payload
/// memory is at most one queue budget of staged data plus one bounded record,
/// independently of stream count. Queue-owned data and allocator overhead are separate.
pub(super) struct StagedObservations<'a> {
    directory: &'a Path,
    limit: u64,
    memory_bytes: u64,
    records: Vec<Record>,
    payloads: Payloads,
}

impl<'a> StagedObservations<'a> {
    /// Retains settings only; neither a file nor a payload buffer is created yet.
    pub(super) fn new(directory: &'a Path, limit: u64) -> Self {
        Self {
            directory,
            limit,
            memory_bytes: 0,
            records: Vec::new(),
            payloads: Payloads::Memory(Vec::new()),
        }
    }

    /// Submits only after the complete batch encoded successfully. Each file
    /// read allocates at most one record, and no scientific borrow survives here.
    pub(super) fn submit(mut self, writer: &StateWriterWorker) -> Result<(), PersistenceError> {
        match &mut self.payloads {
            Payloads::Memory(values) => {
                for (record, bytes) in self.records.into_iter().zip(values.drain(..)) {
                    writer.submit_record(
                        record.stream,
                        EncodedStateRecord::new(record.time, bytes),
                    )?;
                }
            }
            Payloads::Spilled(spool) => {
                spool
                    .file
                    .seek(SeekFrom::Start(0))
                    .map_err(|source| spool.error("rewind observation staging", source))?;
                for record in self.records {
                    let mut bytes = Vec::new();
                    bytes
                        .try_reserve_exact(record.bytes.saturating_add(1))
                        .map_err(|source| {
                            spool.error("allocate staged observation", io::Error::other(source))
                        })?;
                    bytes.resize(record.bytes, 0);
                    spool
                        .file
                        .read_exact(&mut bytes)
                        .map_err(|source| spool.error("read observation staging", source))?;
                    writer.submit_record(
                        record.stream,
                        EncodedStateRecord::new(record.time, bytes),
                    )?;
                }
            }
        }
        Ok(())
    }
}

impl ObservationSink for StagedObservations<'_> {
    type Error = PersistenceError;

    fn observation_error(source: ObservationError) -> Self::Error {
        PersistenceError::Observation { source }
    }

    fn stage(
        &mut self,
        stream: &str,
        time: StateTime,
        encode: impl FnOnce(&mut dyn Write) -> Result<(), ObservationError>,
    ) -> Result<(), Self::Error> {
        // Reserve the JSONL newline before the first serializer write. The
        // bounded writer checks every requested growth before reserving memory.
        let mut output = BoundedRecord::new(self.limit.saturating_sub(1));
        let result = encode(&mut output);
        if let Some(bytes) = output.rejected {
            return Err(PersistenceError::RecordTooLarge {
                stream: stream.to_owned(),
                bytes: bytes.saturating_add(1),
                limit: self.limit,
            });
        }
        result.map_err(Self::observation_error)?;
        // Keep the framing newline within this same bounded allocation.
        output
            .bytes
            .try_reserve_exact(1)
            .map_err(|source| PersistenceError::Io {
                operation: "reserve observation framing",
                path: self.directory.to_owned(),
                source: io::Error::other(source),
            })?;
        let bytes = output.bytes;
        let retained_bytes = bytes.capacity() as u64;
        if matches!(&self.payloads, Payloads::Memory(_))
            && self.memory_bytes.saturating_add(retained_bytes) > self.limit
        {
            let mut spool = Spool::create(&self.directory)?;
            if let Payloads::Memory(previous) = &mut self.payloads {
                for payload in previous.drain(..) {
                    spool.append(&payload)?;
                }
            }
            self.payloads = Payloads::Spilled(spool);
            self.memory_bytes = 0;
        }
        let length = bytes.len();
        match &mut self.payloads {
            Payloads::Memory(values) => {
                values.push(bytes);
                self.memory_bytes += retained_bytes;
            }
            Payloads::Spilled(spool) => spool.append(&bytes)?,
        }
        self.records.push(Record {
            stream: stream.to_owned(),
            time,
            bytes: length,
        });
        Ok(())
    }
}

/// Checks serializer writes before bounded geometric vector growth. A rejected
/// write records a lower bound, since encoding stops without visiting the tail.
struct BoundedRecord {
    bytes: Vec<u8>,
    limit: usize,
    rejected: Option<u64>,
}
impl BoundedRecord {
    fn new(limit: u64) -> Self {
        Self {
            bytes: Vec::new(),
            limit: usize::try_from(limit).unwrap_or(usize::MAX),
            rejected: None,
        }
    }
}
impl Write for BoundedRecord {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let required = self.bytes.len().checked_add(bytes.len());
        let Some(required) = required.filter(|&n| n <= self.limit) else {
            self.rejected = Some((self.bytes.len() as u64).saturating_add(bytes.len() as u64));
            return Err(io::Error::other("observation exceeds its record budget"));
        };
        if required > self.bytes.capacity() {
            let capacity = required
                .max(self.bytes.capacity().saturating_mul(2).max(256))
                .min(self.limit.saturating_add(1));
            self.bytes
                .try_reserve_exact(capacity - self.bytes.len())
                .map_err(io::Error::other)?;
        }
        self.bytes.extend_from_slice(bytes);
        Ok(bytes.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// RAII file owning private spill bytes. Linux permits unlinking immediately;
/// a crash then releases the file without leaving scientific-looking artifacts.
struct Spool {
    file: File,
    path: PathBuf,
}
impl Spool {
    fn create(directory: &Path) -> Result<Self, PersistenceError> {
        let sequence = SEQUENCE.fetch_add(1, Ordering::Relaxed);
        let path = directory.join(format!(
            ".observation-stage-{}-{sequence}.tmp",
            std::process::id()
        ));
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .create_new(true)
            .open(&path)
            .map_err(|source| PersistenceError::Io {
                operation: "create observation staging",
                path: path.clone(),
                source,
            })?;
        let spool = Self { file, path };
        std::fs::remove_file(&spool.path)
            .map_err(|source| spool.error("unlink observation staging", source))?;
        Ok(spool)
    }
    fn append(&mut self, bytes: &[u8]) -> Result<(), PersistenceError> {
        self.file
            .write_all(bytes)
            .map_err(|source| self.error("write observation staging", source))
    }
    fn error(&self, operation: &'static str, source: io::Error) -> PersistenceError {
        PersistenceError::Io {
            operation,
            path: self.path.clone(),
            source,
        }
    }
}
impl Drop for Spool {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_before_growing_and_keeps_small_batches_off_disk() {
        let mut record = BoundedRecord::new(31);
        record.write_all(&[1; 30]).unwrap();
        let capacity = record.bytes.capacity();
        assert!(record.write_all(&[2; 2]).is_err());
        assert_eq!(record.bytes.len(), 30);
        assert_eq!(record.bytes.capacity(), capacity);
        assert!(capacity <= 32);

        let mut staged = StagedObservations::new(Path::new("nonexistent-staging-directory"), 128);
        staged
            .stage("scalar", StateTime::from_iteration(0), |writer| {
                serde_json::to_writer(writer, &42_u64).unwrap();
                Ok(())
            })
            .unwrap();
        assert!(matches!(staged.payloads, Payloads::Memory(_)));
    }

    #[test]
    fn spilling_preserves_canonical_bytes_without_retaining_all_payloads() {
        let directory = std::env::temp_dir().join(format!(
            "workflow-staging-{}-{}",
            std::process::id(),
            SEQUENCE.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir(&directory).unwrap();
        let mut staged = StagedObservations::new(&directory, 64);
        let value = "a moderately sized independent observation";
        for iteration in 0..3 {
            staged
                .stage("values", StateTime::from_iteration(iteration), |writer| {
                    serde_json::to_writer(writer, &value).unwrap();
                    Ok(())
                })
                .unwrap();
            assert!(staged.memory_bytes <= 64);
        }
        let Payloads::Spilled(spool) = &mut staged.payloads else {
            panic!("aggregate payloads must spill")
        };
        spool.file.seek(SeekFrom::Start(0)).unwrap();
        let mut actual = Vec::new();
        spool.file.read_to_end(&mut actual).unwrap();
        assert_eq!(actual, serde_json::to_vec(&value).unwrap().repeat(3));
        assert_eq!(staged.memory_bytes, 0);
        assert_eq!(std::fs::read_dir(&directory).unwrap().count(), 0);
        drop(staged);
        std::fs::remove_dir(directory).unwrap();
    }
}
