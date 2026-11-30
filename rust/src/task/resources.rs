//! Backend-independent compute admission requested by application units.

mod allocation;
mod backend;
#[cfg(test)]
mod tests;

pub use allocation::{ComputeRequirement, CpuAllocation};
pub use backend::{BackendEnvironment, BackendOptions, GpuAllocation};
