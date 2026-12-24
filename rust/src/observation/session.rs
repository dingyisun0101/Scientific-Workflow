//! Private observation sampling and encoding session state.

use super::error::ObservationError;
use super::plan::BoundObservationPlan;
use crate::state::StateTime;
use std::io::Write;

/// Persistence supplies bounded staging; Observation supplies canonical encoding.
/// A sink must retain staged records privately until the entire batch succeeds.
pub(crate) trait ObservationSink {
    type Error;
    fn observation_error(error: ObservationError) -> Self::Error;
    fn stage(
        &mut self,
        stream: &str,
        time: StateTime,
        encode: impl FnOnce(&mut dyn Write) -> Result<(), ObservationError>,
    ) -> Result<(), Self::Error>;
}

/// Marker changes published only after the owner accepts a complete encoded batch.
pub(crate) struct ObservationBatch {
    iteration: u64,
    selected: Vec<usize>,
}

/// Applies one bound observation plan across an ordered state sequence.
pub(crate) struct ObservationSession {
    descriptor: BoundObservationPlan,
    last_iterations: Vec<Option<u64>>,
}

impl ObservationSession {
    pub(crate) fn new(descriptor: BoundObservationPlan) -> Self {
        let last_iterations = vec![None; descriptor.streams().len()];
        Self {
            descriptor,
            last_iterations,
        }
    }

    #[cfg(test)]
    pub(crate) fn observe(
        &mut self,
        state: &crate::state::SystemState,
    ) -> Result<Vec<super::encoding::EncodedObservation>, ObservationError> {
        self.collect_for_test(state, false)
    }

    #[cfg(test)]
    pub(crate) fn observe_final(
        &mut self,
        state: &crate::state::SystemState,
    ) -> Result<Vec<super::encoding::EncodedObservation>, ObservationError> {
        self.collect_for_test(state, true)
    }

    /// Encodes due streams without advancing markers or owning encoded payloads.
    pub(crate) fn stage<S: ObservationSink>(
        &self,
        state: &crate::state::SystemState,
        terminal: bool,
        sink: &mut S,
    ) -> Result<ObservationBatch, S::Error> {
        let iteration = state.time().iteration();
        for (stream, previous) in self.descriptor.streams().iter().zip(&self.last_iterations) {
            if let Some(previous) = previous
                && iteration < *previous
            {
                return Err(S::observation_error(
                    ObservationError::NonIncreasingObservation {
                        stream: stream.name().to_owned(),
                        previous: *previous,
                        next: iteration,
                    },
                ));
            }
        }

        if !self
            .descriptor
            .schema()
            .shares_schema_instance(state.schema())
        {
            return Err(S::observation_error(ObservationError::SchemaMismatch {
                iteration,
            }));
        }
        let selected = self
            .descriptor
            .streams()
            .iter()
            .enumerate()
            .filter(|(index, _)| {
                self.last_iterations[*index] != Some(iteration)
                    && self.descriptor.selected(
                        state,
                        *index,
                        self.last_iterations[*index].is_none(),
                        terminal,
                    )
            })
            .map(|(index, _)| index)
            .collect::<Vec<_>>();
        for &index in &selected {
            let stream = &self.descriptor.streams()[index];
            sink.stage(stream.name(), state.time(), |output| {
                super::encoding::encode_to(state, stream, output)
            })?;
        }
        Ok(ObservationBatch {
            iteration,
            selected,
        })
    }

    /// Commits a successfully accepted batch; failed staging leaves every marker intact.
    pub(crate) fn commit(&mut self, batch: ObservationBatch) {
        for index in batch.selected {
            self.last_iterations[index] = Some(batch.iteration);
        }
    }

    /// Small fixtures collect bytes only in tests; production staging belongs to Persistence.
    #[cfg(test)]
    fn collect_for_test(
        &mut self,
        state: &crate::state::SystemState,
        terminal: bool,
    ) -> Result<Vec<super::encoding::EncodedObservation>, ObservationError> {
        struct Collect(Vec<super::encoding::EncodedObservation>);
        impl ObservationSink for Collect {
            type Error = ObservationError;
            fn observation_error(error: ObservationError) -> Self::Error {
                error
            }
            fn stage(
                &mut self,
                stream: &str,
                time: StateTime,
                encode: impl FnOnce(&mut dyn Write) -> Result<(), ObservationError>,
            ) -> Result<(), Self::Error> {
                let mut bytes = Vec::new();
                encode(&mut bytes)?;
                self.0.push(super::encoding::EncodedObservation::new(
                    stream.to_owned(),
                    time,
                    bytes,
                ));
                Ok(())
            }
        }
        let mut sink = Collect(Vec::new());
        let batch = self.stage(state, terminal, &mut sink)?;
        self.commit(batch);
        Ok(sink.0)
    }
}
