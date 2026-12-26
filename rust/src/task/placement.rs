//! Workload-scoped eligibility and placement evidence.
use serde::{Deserialize, Serialize};

/// Device class of the recurring numerical work.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Device {
    /// Host execution.
    Cpu,
    /// Device execution.
    Gpu,
    /// Recurring numerical work on both devices.
    Mixed,
}

/// Scoped placement policy within an admitted resource envelope.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Placement {
    /// Let the numerical backend select.
    #[default]
    Auto,
    /// Record why a preference could not be met.
    Prefer(Device),
    /// Fail unless the requested placement is available.
    Require(Device),
}

impl Placement {
    pub(crate) fn check(self, actual: Device) -> super::UnitResult<Option<String>> {
        match self {
            Self::Require(want) if want != actual => {
                Err(format!("required {want:?} placement, selected {actual:?}").into())
            }
            Self::Prefer(want) if want != actual => Ok(Some(format!(
                "{want:?} unavailable for this plan and grant, selected {actual:?}"
            ))),
            _ => Ok(None),
        }
    }
}

/// Study-wide scientific representation. Device selection and available
/// memory cannot lower this precision. Exact labels and counters are unaffected.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
pub enum Precision {
    /// IEEE binary32.
    #[serde(rename = "f32")]
    Single,
    /// IEEE binary64.
    #[default]
    #[serde(rename = "f64")]
    Double,
}
impl Precision {
    /// Canonical study configuration value.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Single => "f32",
            Self::Double => "f64",
        }
    }
}
impl std::str::FromStr for Precision {
    type Err = &'static str;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "f32" => Ok(Self::Single),
            "f64" => Ok(Self::Double),
            _ => Err("precision must be f32 or f64"),
        }
    }
}
