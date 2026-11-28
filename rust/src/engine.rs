//! Detached process composition and socket service.
mod bootstrap;
mod campaign;
mod journal;
mod launch;
mod reproduction;
mod server;
pub(crate) use bootstrap::application;
pub(crate) use journal::EngineJournal;
pub use launch::RunHandle;
pub(crate) use launch::start;
pub(crate) use reproduction::CapturedReproducer;
