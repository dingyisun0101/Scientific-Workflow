//! Config-owned operational backend grammar; no Task or numerical imports.
use serde::Deserialize;
use std::num::NonZeroUsize;

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "mode", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum BackendExecution {
    // Empty struct variants enforce unknown-field rejection, unlike unit variants.
    Cpu {},
    Mixed {
        #[serde(default)]
        gpu_device: Option<String>,
        #[serde(default)]
        gpu_memory_limit_bytes: Option<NonZeroUsize>,
        #[serde(default)]
        require_gpu: bool,
    },
}

impl Default for BackendExecution {
    fn default() -> Self {
        Self::Cpu {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn backend_policy_rejects_ignored_fields_and_zero_budgets() {
        for invalid in [
            serde_json::json!({"mode":"cpu","require_gpu":true}),
            serde_json::json!({"mode":"mixed","gpu_memory_limit_bytes":0}),
            serde_json::json!({"mode":"mixed","unexpected":true}),
        ] {
            assert!(serde_json::from_value::<BackendExecution>(invalid).is_err());
        }
        assert!(
            serde_json::from_value::<BackendExecution>(serde_json::json!({"mode":"cpu"})).is_ok()
        );
        assert!(
            serde_json::from_value::<BackendExecution>(
                serde_json::json!({"mode":"mixed","require_gpu":true})
            )
            .is_ok()
        );
    }
}
