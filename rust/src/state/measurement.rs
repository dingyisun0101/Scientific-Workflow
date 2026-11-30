use serde::Serialize;

use super::value::StateValue;

/// One independent scientific result handed to Workflow without encoding it.
///
/// Construction moves the supplied owner; it neither clones numerical storage nor
/// builds a JSON tree. Workflow retains the concrete type and serializes only at
/// its normal recording boundary. Supplied clone semantics must preserve the
/// independent-observation contract if that payload is explicitly cloned later.
pub struct Measurement {
    pub(super) value: StateValue,
}

impl Measurement {
    /// Takes ownership of one typed observation without copying its data.
    pub fn new<T: Serialize + Clone + Send + 'static>(value: T) -> Self {
        Self {
            value: StateValue::new(value),
        }
    }
}
