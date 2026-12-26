//! Immutable artifact references and verified local materialization.
mod access;
mod lease;
mod reference;
mod results;
pub use access::{ArtifactSet, MaterializationLease, RunArchive, RunManifest, open_reference};
pub(crate) use lease::MaintenanceLease;
pub use reference::{
    ArtifactDeclarations, ArtifactLocator, ArtifactRef, ArtifactRole, StorageLocation,
};
pub(crate) use reference::{digest_bytes, digest_reader, hex, validate_key};
pub use results::{Results, TaskResult};
