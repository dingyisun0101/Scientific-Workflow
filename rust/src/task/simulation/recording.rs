//! Binds Config's declaration to Observation-owned stream selection semantics.
use crate::{
    UnitResult,
    config::{Boundary, RecordingSchedule, SimulationPlan},
    observation::{BoundObservationPlan, ObservationPlan, ObservationStream},
    state::SystemStateSchema,
};

/// Shared scientific recording intent, with no persistence or backend ownership.
pub(super) struct RecordingPlan {
    /// Absolute scientific iteration at which this run is complete.
    pub(super) target_iteration: u64,
    /// Schema-bound stream names, fields and sampling rules.
    pub(super) observations: BoundObservationPlan,
}

impl RecordingPlan {
    /// Validates observable names and supported boundary schedules before filling.
    pub(super) fn bind(
        declaration: &SimulationPlan,
        schema: &SystemStateSchema,
    ) -> UnitResult<Self> {
        if declaration.record.is_empty() {
            return Err("a simulation must declare at least one recorded observable".into());
        }
        let mut streams = Vec::with_capacity(declaration.record.len());
        for (observable, schedule) in &declaration.record {
            if observable.is_empty()
                || observable.trim() != observable
                || schema.field_schema(observable).is_none()
            {
                return Err(
                    format!("unknown or invalid simulation observable `{observable}`").into(),
                );
            }
            let stream = ObservationStream::fields(observable, [observable.as_str()])?;
            streams.push(match schedule {
                RecordingSchedule::Every(interval) => {
                    stream.every_iterations(interval.every_iterations.get())?
                }
                RecordingSchedule::Boundaries(boundaries) => {
                    if boundaries.at.len() != 2
                        || !boundaries.at.contains(&Boundary::Initial)
                        || !boundaries.at.contains(&Boundary::Final)
                    {
                        return Err(format!(
                            "observable `{observable}` requires exactly [\"initial\", \"final\"]"
                        )
                        .into());
                    }
                    stream.initial_and_final()
                }
            });
        }
        Ok(Self {
            target_iteration: declaration.run_until.iteration,
            observations: BoundObservationPlan::bind(ObservationPlan::streams(streams)?, schema)?
                .projected(),
        })
    }

    pub(super) fn limit(&self, now: u64) -> u64 {
        self.observations
            .streams()
            .iter()
            .filter_map(|stream| stream.every_iterations())
            .fold(self.target_iteration - now, |limit, n| {
                limit.min(n - now % n)
            })
    }

    /// Uses Observation's bound cadence rather than maintaining a second sampler.
    pub(super) fn due_observables(
        &self,
        iteration: u64,
        initial: bool,
        terminal: bool,
    ) -> impl Iterator<Item = &str> {
        self.observations
            .streams()
            .iter()
            .filter(move |stream| stream.due(iteration, initial, terminal))
            .map(|stream| stream.name())
    }
}
