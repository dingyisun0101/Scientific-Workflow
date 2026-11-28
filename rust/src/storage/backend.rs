use crate::artifact::{ArtifactRef, ArtifactRole, StorageLocation, digest_reader, validate_key};
use std::{
    io::{self, Read},
    path::Path,
    sync::Arc,
};

pub(crate) trait Backend: Send + Sync {
    fn read(&self, key: &str) -> io::Result<Box<dyn Read + Send>>;
    fn write(&self, key: &str, path: &Path, create_only: bool) -> io::Result<()>;
    fn write_stream(
        &self,
        key: &str,
        reader: Box<dyn Read + Send>,
        bytes: u64,
        create_only: bool,
    ) -> io::Result<()>;
    fn remove(&self, key: &str) -> io::Result<()>;
    fn list(&self, prefix: &str) -> io::Result<Vec<String>>;
}
#[derive(Clone)]
pub(crate) struct Store {
    pub(crate) backend: Arc<dyn Backend>,
    pub(crate) location: StorageLocation,
    publication: Arc<std::sync::Mutex<()>>,
    pins: Arc<super::pins::PublicationPins>,
}
impl Store {
    pub(crate) fn open(location: &StorageLocation) -> io::Result<Self> {
        let backend: Arc<dyn Backend> = match location {
            StorageLocation::Filesystem { root } => {
                Arc::new(super::filesystem::Filesystem::new(root)?)
            }
            StorageLocation::Https {
                endpoint,
                credential_profile,
            } => Arc::new(super::https::Https::new(endpoint, credential_profile)?),
            StorageLocation::Gdrive {
                folder_id,
                credential_profile,
            } => Arc::new(super::gdrive::Drive::new(folder_id, credential_profile)?),
        };
        Ok(Self {
            pins: Arc::new(super::pins::PublicationPins::new(backend.clone())),
            backend,
            location: location.clone(),
            publication: Arc::new(std::sync::Mutex::new(())),
        })
    }
    pub(crate) fn publish(
        &self,
        key: &str,
        path: &Path,
        role: ArtifactRole,
    ) -> io::Result<ArtifactRef> {
        let _publication = self
            .publication
            .lock()
            .map_err(|_| io::Error::other("publication lock poisoned"))?;
        validate_key(key)?;
        use std::os::unix::fs::PermissionsExt;
        let executable = path.metadata()?.permissions().mode() & 0o111 != 0;
        let (sha256, bytes) = digest_reader(std::fs::File::open(path)?)?;
        self.pins.pin(&sha256)?;
        let object = format!("objects/{sha256}");
        match self.backend.read(&object) {
            Ok(reader) => {
                if digest_reader(reader)? != (sha256.clone(), bytes) {
                    return Err(io::Error::other(
                        "existing immutable object failed integrity verification",
                    ));
                }
                return Ok(ArtifactRef {
                    key: key.into(),
                    sha256,
                    bytes,
                    role,
                    executable,
                });
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error),
        }
        // Backend create is idempotent only when readback proves identical content.
        let _write = self.backend.write(&object, path, true);
        let verified = self.backend.read(&object).and_then(digest_reader)?;
        if verified != (sha256.clone(), bytes) {
            return Err(io::Error::other("destination readback differs from upload"));
        }

        Ok(ArtifactRef {
            key: key.into(),
            sha256,
            bytes,
            role,
            executable,
        })
    }
    pub(crate) fn copy_reference(
        &self,
        key: &str,
        source: Box<dyn Read + Send>,
        reference: &ArtifactRef,
        role: ArtifactRole,
    ) -> io::Result<ArtifactRef> {
        validate_key(key)?;
        reference.validate()?;
        let _publication = self
            .publication
            .lock()
            .map_err(|_| io::Error::other("publication lock poisoned"))?;
        self.pins.pin(&reference.sha256)?;
        let object = format!("objects/{}", reference.sha256);
        match self.backend.read(&object) {
            Ok(reader) => {
                if digest_reader(reader)? != (reference.sha256.clone(), reference.bytes) {
                    return Err(io::Error::other(
                        "existing immutable object failed integrity verification",
                    ));
                }
                let mut copied = reference.clone();
                copied.key = key.into();
                copied.role = role;
                return Ok(copied);
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error),
        }
        let _write = self
            .backend
            .write_stream(&object, source, reference.bytes, true);
        if digest_reader(self.backend.read(&object)?)?
            != (reference.sha256.clone(), reference.bytes)
        {
            return Err(io::Error::other(
                "streamed destination readback differs from source artifact",
            ));
        }
        let mut copied = reference.clone();
        copied.key = key.into();
        copied.role = role;
        Ok(copied)
    }
    pub(crate) fn read_verified(
        &self,
        reference: &ArtifactRef,
    ) -> io::Result<Box<dyn Read + Send>> {
        reference.validate()?;
        // Verification is performed while streaming by VerifiedReader; EOF is required.
        Ok(Box::new(VerifiedReader {
            inner: self
                .backend
                .read(&format!("objects/{}", reference.sha256))?,
            hash: sha2::Sha256::default(),
            count: 0,
            expected: reference.clone(),
            done: false,
        }))
    }
    pub(crate) fn json<T: serde::de::DeserializeOwned>(&self, key: &str) -> io::Result<T> {
        serde_json::from_reader(self.backend.read(key)?).map_err(io::Error::other)
    }
    pub(crate) fn put_json(
        &self,
        key: &str,
        value: &impl serde::Serialize,
        workspace: &Path,
        create: bool,
    ) -> io::Result<()> {
        validate_key(key)?;
        std::fs::create_dir_all(workspace)?;
        let temp = workspace.join(format!(
            "publish-{}-{}.json",
            std::process::id(),
            super::run_id()
        ));
        super::atomic_json(&temp, value)?;
        let manifest = if key.ends_with("/manifest.json") && key.split('/').count() == 2 {
            let value = serde_json::to_value(value).map_err(io::Error::other)?;
            if value["format"] == "scientific-workflow-run.v1" {
                Some(
                    serde_json::from_value::<crate::artifact::RunManifest>(value)
                        .map_err(io::Error::other)?,
                )
            } else {
                None
            }
        } else {
            None
        };
        if let Some(manifest) = &manifest
            && let Err(error) = self.pins.prepare_manifest(manifest)
        {
            let _ = std::fs::remove_file(&temp);
            return Err(error);
        }
        let expected = digest_reader(std::fs::File::open(&temp)?)?;
        let written = self.backend.write(key, &temp, create);
        let result = if create
            && written
                .as_ref()
                .is_err_and(|e| e.kind() == io::ErrorKind::AlreadyExists)
        {
            written
        } else {
            self.backend
                .read(key)
                .and_then(digest_reader)
                .and_then(|actual| {
                    if actual == expected {
                        Ok(())
                    } else {
                        Err(io::Error::other(
                            "destination JSON readback differs from publication",
                        ))
                    }
                })
        };
        let _ = std::fs::remove_file(temp);
        result?;
        if let Some(manifest) = &manifest {
            self.pins.committed(manifest)?;
        }
        Ok(())
    }
}
struct VerifiedReader {
    inner: Box<dyn Read + Send>,
    hash: sha2::Sha256,
    count: u64,
    expected: ArtifactRef,
    done: bool,
}
impl Read for VerifiedReader {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        use sha2::Digest;
        if buffer.is_empty() {
            return Ok(0);
        }
        let n = self.inner.read(buffer)?;
        if n == 0 && !self.done {
            self.done = true;
            let actual = crate::artifact::hex(&self.hash.clone().finalize());
            if actual != self.expected.sha256 || self.count != self.expected.bytes {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "artifact integrity verification failed",
                ));
            }
        }
        self.hash.update(&buffer[..n]);
        self.count += n as u64;
        if self.count > self.expected.bytes {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "artifact exceeds declared size",
            ));
        }
        Ok(n)
    }
}
