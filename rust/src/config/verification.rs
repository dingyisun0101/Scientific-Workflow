//! Study-owned scientific comparisons for explicitly requested full reproduction.
use super::{ConfigError, ResolvedProgramTask};
use serde::Deserialize;
use serde_json::Value;
use std::path::{Path, PathBuf};
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct VerificationSpecification {
    #[serde(default)]
    pub(crate) program: Option<PathBuf>,
    #[serde(default)]
    pub(crate) python: Option<super::python::PythonTaskDeclaration>,
    #[serde(default)]
    pub(crate) args: Vec<String>,
    pub(crate) criteria: Value,
}
impl VerificationSpecification {
    pub(crate) fn resolve(&self, root: &Path) -> Result<ResolvedProgramTask, ConfigError> {
        if !self.criteria.is_object() || self.criteria.as_object().is_some_and(|m| m.is_empty()) {
            return Err(ConfigError::invalid(
                &root.join("wf_configs/study.json"),
                "/verification/criteria",
                "scientific comparison criteria must be an explicit nonempty object",
            ));
        }
        match (&self.program, &self.python) {
            (Some(program), None) => Ok(ResolvedProgramTask::new(
                super::program::resolve_executable(root, program)?,
                self.args
                    .iter()
                    .cloned()
                    .map(String::into_boxed_str)
                    .collect(),
                None,
                None,
                1,
            )),
            (None, Some(python)) if self.args.is_empty() => {
                super::python::resolve(root, python.clone(), None, None, 1)
            }
            _ => Err(ConfigError::invalid(
                &root.join("wf_configs/study.json"),
                "/verification",
                "declare exactly program (with optional args) or python; criteria are study-owned",
            )),
        }
    }
}
pub(crate) fn load_verification(
    input: &Path,
) -> Result<(VerificationSpecification, ResolvedProgramTask), ConfigError> {
    let config = super::Config::load(input)?;
    let value=config.study_value().get("verification").ok_or_else(||ConfigError::invalid(config.study_path(),"/verification","full reproduction requires a study-defined verification program and comparison criteria"))?;
    let declaration: VerificationSpecification = serde_json::from_value(value.clone())
        .map_err(|e| ConfigError::invalid(config.study_path(), "/verification", e.to_string()))?;
    let program = declaration.resolve(input)?;
    Ok((declaration, program))
}
