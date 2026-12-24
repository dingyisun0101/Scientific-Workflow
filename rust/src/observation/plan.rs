//! Observation plans and schema-bound plans.

use std::collections::HashSet;

use crate::state::SystemStateSchema;

use super::error::ObservationError;
use super::stream::{BoundObservationStream, ObservationStream};

/// An immutable application definition of scientific observation.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ObservationPlan {
    streams: Box<[ObservationStream]>,
    iteration_unit: Option<Box<str>>,
    physical_time_unit: Option<Box<str>>,
}

impl ObservationPlan {
    /// Defines one inferred stream named `state` containing every state field.
    ///
    /// This declaration is infallible. Binding later rejects an empty state
    /// schema because every observation stream must contain at least one field.
    pub fn all_fields() -> Self {
        Self {
            streams: vec![
                ObservationStream::all_fields("state").expect("the inferred name is valid"),
            ]
            .into_boxed_slice(),
            iteration_unit: None,
            physical_time_unit: None,
        }
    }

    /// Defines one inferred stream named `state` containing selected fields.
    ///
    /// Field names are trimmed and must be nonempty and unique. Their existence
    /// is checked later against the execution unit's state schema.
    ///
    /// # Errors
    ///
    /// Returns [`ObservationError::EmptyFieldName`],
    /// [`ObservationError::EmptyFieldSelection`], or
    /// [`ObservationError::DuplicateField`] for an invalid declaration.
    pub fn fields<I, S>(fields: I) -> Result<Self, ObservationError>
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        Self::streams([ObservationStream::fields("state", fields)?])
    }

    /// Defines several explicitly named scientific streams.
    ///
    /// Definition order is retained. Stream constructors already normalize
    /// names; this operation rejects an empty plan and repeated normalized
    /// names.
    ///
    /// # Errors
    ///
    /// Returns [`ObservationError::EmptyPlan`] or
    /// [`ObservationError::DuplicateStreamName`].
    pub fn streams<I>(streams: I) -> Result<Self, ObservationError>
    where
        I: IntoIterator<Item = ObservationStream>,
    {
        let streams = streams.into_iter().collect::<Vec<_>>();
        if streams.is_empty() {
            return Err(ObservationError::EmptyPlan);
        }
        let mut names = HashSet::with_capacity(streams.len());
        for stream in &streams {
            if !names.insert(stream.name().to_owned()) {
                return Err(ObservationError::DuplicateStreamName {
                    stream: stream.name().to_owned(),
                });
            }
        }
        Ok(Self {
            streams: streams.into_boxed_slice(),
            iteration_unit: None,
            physical_time_unit: None,
        })
    }

    /// Attaches an optional scientific unit to the inferred `iteration` axis.
    ///
    /// Surrounding whitespace is removed.
    ///
    /// # Errors
    ///
    /// Returns [`ObservationError::EmptyAxisUnit`] when the normalized unit is
    /// empty.
    pub fn with_iteration_unit(
        mut self,
        unit: impl Into<String>,
    ) -> Result<Self, ObservationError> {
        self.iteration_unit = Some(normalize_unit("iteration", unit)?);
        Ok(self)
    }

    /// Attaches an optional scientific unit to the inferred `physical_time` axis.
    ///
    /// Surrounding whitespace is removed.
    ///
    /// # Errors
    ///
    /// Returns [`ObservationError::EmptyAxisUnit`] when the normalized unit is
    /// empty.
    pub fn with_physical_time_unit(
        mut self,
        unit: impl Into<String>,
    ) -> Result<Self, ObservationError> {
        self.physical_time_unit = Some(normalize_unit("physical_time", unit)?);
        Ok(self)
    }
}

fn normalize_unit(
    axis: &'static str,
    unit: impl Into<String>,
) -> Result<Box<str>, ObservationError> {
    let unit = unit.into();
    let unit = unit.trim();
    if unit.is_empty() {
        return Err(ObservationError::EmptyAxisUnit { axis });
    }
    Ok(unit.into())
}

/// An observation plan validated against one immutable state schema.
#[derive(Clone, Debug)]
pub(crate) struct BoundObservationPlan {
    projected: bool,
    schema: SystemStateSchema,
    streams: Box<[BoundObservationStream]>,
    iteration_unit: Option<Box<str>>,
    physical_time_unit: Option<Box<str>>,
}

impl BoundObservationPlan {
    /// Validates and binds an observation plan to a state schema.
    pub(crate) fn bind(
        plan: ObservationPlan,
        schema: &SystemStateSchema,
    ) -> Result<Self, ObservationError> {
        let streams = plan
            .streams
            .into_vec()
            .into_iter()
            .map(|stream| stream.bind(schema))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Self {
            schema: schema.clone(),
            projected: false,
            streams: streams.into_boxed_slice(),
            iteration_unit: plan.iteration_unit,
            physical_time_unit: plan.physical_time_unit,
        })
    }

    /// A deferred simulation has one stream per named observable. The adapter
    /// has already selected and validated the values at this boundary.
    pub(crate) fn projected(mut self) -> Self {
        self.projected = true;
        self
    }

    pub(crate) fn selected(
        &self,
        state: &crate::state::SystemState,
        index: usize,
        initial: bool,
        terminal: bool,
    ) -> bool {
        let stream = &self.streams[index];
        if self.projected {
            state
                .contains_payload(stream.name())
                .expect("bound projection field")
        } else {
            stream.due(state.time().iteration(), initial, terminal)
        }
    }

    /// Returns the state schema against which this descriptor was validated.
    pub(crate) fn schema(&self) -> &SystemStateSchema {
        &self.schema
    }

    /// Returns validated streams in deterministic definition order.
    pub(crate) fn streams(&self) -> &[BoundObservationStream] {
        &self.streams
    }

    /// Returns the optional unit of the inferred `iteration` axis.
    pub(crate) fn iteration_unit(&self) -> Option<&str> {
        self.iteration_unit.as_deref()
    }

    /// Returns the optional unit of the inferred `physical_time` axis.
    pub(crate) fn physical_time_unit(&self) -> Option<&str> {
        self.physical_time_unit.as_deref()
    }
}
