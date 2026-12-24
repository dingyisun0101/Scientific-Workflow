//! Native authoring. Workflow schedules transferable Rust models in its admitted pool.
pub use crate::simulation::{Measurement, RunningSimulation, Simulation};
pub use crate::{Calculation, CalculationStep, MemberCompletion, MemberView, StateSimulation};

#[doc(hidden)]
pub const ADAPTER: crate::task::Pool = crate::task::Pool { _private: () };
