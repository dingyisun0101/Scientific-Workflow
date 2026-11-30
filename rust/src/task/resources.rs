//! Backend-independent compute admission requested by application units.

mod allocation;

pub use allocation::{ComputeRequirement, CpuAllocation};
