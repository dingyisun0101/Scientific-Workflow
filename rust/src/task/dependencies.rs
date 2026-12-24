//! Typed, immutable results supplied to a task by its declared dependencies.
//!
//! Selectors preserve snapshot order and never read scientific files. Runtime
//! owns dependency scope; this API cannot discover unrelated output directories.

use serde::Deserialize;
use serde_json::Value;
use std::path::{Path, PathBuf};
use thiserror::Error;

/// Invalid input or a dependency selection with unexpected cardinality.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum DependencyError {
    /// An environment variable required by the standard launch contract is absent.
    #[error("missing {variable}; run this program through Workflow's standard study layout")]
    MissingEnvironment {
        /// Required variable name.
        variable: &'static str,
    },
    /// A snapshot could not be read.
    #[error("cannot read dependency snapshot `{path}`")]
    Io {
        /// Expected snapshot path.
        path: PathBuf,
        /// Underlying filesystem failure.
        #[source]
        source: std::io::Error,
    },
    /// A known result or the snapshot structure is malformed.
    #[error("invalid dependency snapshot: {0}")]
    Invalid(String),
    /// No result satisfies the selection.
    #[error("no dependency matches {selection}")]
    Missing {
        /// Applied filters.
        selection: String,
    },
    /// Several results satisfy a selection requiring at most one.
    #[error("ambiguous dependency selection {selection}: {matches:?}; select a phase or task")]
    Ambiguous {
        /// Applied filters.
        selection: String,
        /// Candidate source identifiers in snapshot order.
        matches: Vec<String>,
    },
}

/// One validated dependency snapshot. Unknown workload kinds remain in raw JSON.
#[derive(Clone, Debug)]
pub struct Dependencies {
    raw: Value,
    recordings: Vec<RecordingDependency>,
    calculations: Vec<CalculationDependency>,
    programs: Vec<ProgramDependency>,
    npy_batches: Vec<NpyDependency>,
}

#[derive(Deserialize)]
struct Phase {
    phase: String,
    tasks: Vec<Task>,
}
#[derive(Deserialize)]
struct Task {
    #[serde(default)]
    artifacts: Option<crate::artifact::ArtifactLocator>,
    identity: String,
    output_directory: PathBuf,
    workload: Value,
}
#[derive(Deserialize)]
struct Member {
    #[serde(default)]
    artifacts: Option<crate::artifact::ArtifactLocator>,
    identity: String,
    final_iteration: Option<u64>,
    sha256: Option<String>,
    output_directory: PathBuf,
}
#[derive(Deserialize)]
struct Unit {
    execution_unit: String,
    members: Vec<Member>,
}
#[derive(Deserialize)]
struct Program {
    executable: PathBuf,
    python_script: Option<PathBuf>,
}
#[derive(Deserialize)]
struct Npy {
    #[serde(default)]
    artifacts: Option<crate::artifact::ArtifactLocator>,
    processed_directory: PathBuf,
}

impl Dependencies {
    /// Validates an owned JSON snapshot without opening its referenced files.
    pub fn from_json(raw: Value) -> Result<Self, DependencyError> {
        let phases: Vec<Phase> = decode(raw.clone())?;
        let mut result = Self {
            raw,
            recordings: Vec::new(),
            calculations: Vec::new(),
            programs: Vec::new(),
            npy_batches: Vec::new(),
        };
        let mut phases_seen = std::collections::HashSet::new();
        for phase in phases {
            name(&phase.phase)?;
            if !phases_seen.insert(phase.phase.clone()) {
                return Err(DependencyError::Invalid("duplicate phase identity".into()));
            }
            let mut tasks_seen = std::collections::HashSet::new();
            for task in phase.tasks {
                name(&task.identity)?;
                path(&task.output_directory)?;
                if !tasks_seen.insert(task.identity.clone()) {
                    return Err(DependencyError::Invalid(
                        "duplicate task identity in phase".into(),
                    ));
                }
                let source = Source {
                    phase: phase.phase.clone(),
                    task: task.identity,
                };
                let kind = task
                    .workload
                    .get("kind")
                    .and_then(Value::as_str)
                    .ok_or_else(|| {
                        DependencyError::Invalid("workload.kind must be a nonempty string".into())
                    })?;
                name(kind)?;
                match kind {
                    "execution_unit" | "calculation" => {
                        let calculation = kind == "calculation";
                        if calculation
                            && task.workload["members"].as_array().is_some_and(|items| {
                                items.iter().any(|m| m.get("final_iteration").is_some())
                            })
                        {
                            return Err(DependencyError::Invalid(
                                "calculation has a final iteration".into(),
                            ));
                        }
                        let unit: Unit = decode(task.workload)?;
                        name(&unit.execution_unit)?;
                        let mut members_seen = std::collections::HashSet::new();
                        if unit.members.is_empty() {
                            return Err(DependencyError::Invalid(
                                "execution unit has no members".into(),
                            ));
                        }
                        for (index, member) in unit.members.into_iter().enumerate() {
                            name(&member.identity)?;
                            path(&member.output_directory)?;
                            if !members_seen.insert(member.identity.clone()) {
                                return Err(DependencyError::Invalid(
                                    "duplicate member identity".into(),
                                ));
                            }
                            if calculation {
                                let sha256 = member
                                    .sha256
                                    .filter(|s| {
                                        s.len() == 64 && s.bytes().all(|c| c.is_ascii_hexdigit())
                                    })
                                    .ok_or_else(|| {
                                        DependencyError::Invalid(
                                            "missing calculation digest".into(),
                                        )
                                    })?;
                                result.calculations.push(CalculationDependency {
                                    source: source.clone(),
                                    execution_unit: unit.execution_unit.clone(),
                                    member: member.identity,
                                    index,
                                    sha256,
                                    artifacts: member.artifacts,
                                    directory: member.output_directory,
                                });
                                continue;
                            }
                            result.recordings.push(RecordingDependency {
                                source: source.clone(),
                                execution_unit: unit.execution_unit.clone(),
                                member: member.identity,
                                final_iteration: member.final_iteration.ok_or_else(|| {
                                    DependencyError::Invalid("missing final iteration".into())
                                })?,
                                artifacts: member.artifacts,
                                directory: member.output_directory,
                            });
                        }
                    }
                    "program" | "python" => {
                        let program: Program = decode(task.workload.clone())?;
                        path(&program.executable)?;
                        if kind == "python" && program.python_script.is_none() {
                            return Err(DependencyError::Invalid(
                                "python workload requires python_script".into(),
                            ));
                        }
                        if let Some(script) = &program.python_script {
                            path(script)?;
                        }
                        result.programs.push(ProgramDependency {
                            source,
                            artifacts: task.artifacts,
                            directory: task.output_directory.join("artifacts"),
                            executable: program.executable,
                            python_script: program.python_script,
                        });
                    }
                    "npy" => {
                        let npy: Npy = decode(task.workload)?;
                        path(&npy.processed_directory)?;
                        result.npy_batches.push(NpyDependency {
                            source,
                            artifacts: npy.artifacts,
                            directory: npy.processed_directory,
                        });
                    }
                    _ => {} // Forward-compatible raw access; known kinds are always validated.
                }
            }
        }
        Ok(result)
    }

    /// Verifies both task input files and loads a canonical dependency snapshot.
    ///
    /// Requires sibling `workflow-inputs.json` checksum evidence; current
    /// program/receipt references, when present, must agree with that evidence.
    pub fn load(path: &Path) -> Result<Self, DependencyError> {
        if path
            .file_name()
            .is_none_or(|name| name != "workflow-dependencies.json")
        {
            return Err(DependencyError::Invalid(
                "expected canonical workflow-dependencies.json snapshot path".into(),
            ));
        }
        let directory = path
            .parent()
            .ok_or_else(|| DependencyError::Invalid("snapshot path has no parent".into()))?;
        let inputs =
            crate::persistence::TaskInputSnapshots::open(directory).map_err(snapshot_error)?;
        let [_, bytes] = inputs.read_verified().map_err(snapshot_error)?;
        Self::from_json(
            serde_json::from_slice(&bytes)
                .map_err(|error| DependencyError::Invalid(error.to_string()))?,
        )
    }

    /// Loads `WORKFLOW_DEPENDENCIES_PATH`, supplied by a Workflow program launch.
    pub fn from_env() -> Result<Self, DependencyError> {
        let path = std::env::var_os("WORKFLOW_DEPENDENCIES_PATH").ok_or(
            DependencyError::MissingEnvironment {
                variable: "WORKFLOW_DEPENDENCIES_PATH",
            },
        )?;
        Self::load(Path::new(&path))
    }

    /// Borrows the original snapshot, including unknown extension fields/kinds.
    pub const fn raw_json(&self) -> &Value {
        &self.raw
    }
    /// Selects calculation results without admitting them as trajectories.
    pub fn calculations(&self) -> Selection<'_, CalculationDependency> {
        Selection::new(&self.calculations)
    }

    /// Selects completed member recordings in deterministic snapshot order.
    pub fn recordings(&self) -> Selection<'_, RecordingDependency> {
        Selection::new(&self.recordings)
    }
    /// Selects program and Python task artifact directories.
    pub fn programs(&self) -> Selection<'_, ProgramDependency> {
        Selection::new(&self.programs)
    }
    /// Selects aggregate NPY batches; this does not filter members within a batch.
    pub fn npy_batches(&self) -> Selection<'_, NpyDependency> {
        Selection::new(&self.npy_batches)
    }
}

fn snapshot_error(error: crate::persistence::PersistenceError) -> DependencyError {
    match error {
        crate::persistence::PersistenceError::Io { path, source, .. } => {
            DependencyError::Io { path, source }
        }
        other => DependencyError::Invalid(other.to_string()),
    }
}

fn decode<T: serde::de::DeserializeOwned>(value: Value) -> Result<T, DependencyError> {
    serde_json::from_value(value).map_err(|error| DependencyError::Invalid(error.to_string()))
}
fn name(value: &str) -> Result<(), DependencyError> {
    if value.is_empty() || value.trim() != value {
        return Err(DependencyError::Invalid(
            "identifiers must be nonempty without surrounding whitespace".into(),
        ));
    }
    Ok(())
}
fn path(value: &Path) -> Result<(), DependencyError> {
    if !value.is_absolute() {
        return Err(DependencyError::Invalid(format!(
            "expected absolute path, got {}",
            value.display()
        )));
    }
    Ok(())
}

#[derive(Clone, Debug)]
struct Source {
    phase: String,
    task: String,
}

mod sealed {
    pub trait Sealed {}
}
/// Shared identity access for Workflow-owned dependency result types.
///
/// This trait is sealed; downstream implementations are not supported.
pub trait Dependency: sealed::Sealed {
    /// Declared phase key.
    fn phase(&self) -> &str;
    /// Runtime-generated task identity.
    fn task(&self) -> &str;
    /// Human-readable source used in ambiguity diagnostics.
    fn description(&self) -> String;
}

/// Borrowed, filtered dependency results. Filters combine by intersection.
#[derive(Clone, Debug)]
pub struct Selection<'a, T> {
    entries: Vec<&'a T>,
    filters: Vec<String>,
}
impl<'a, T: Dependency> Selection<'a, T> {
    fn new(entries: &'a [T]) -> Self {
        Self {
            entries: entries.iter().collect(),
            filters: Vec::new(),
        }
    }
    fn filter(mut self, label: String, predicate: impl Fn(&T) -> bool) -> Self {
        self.entries.retain(|entry| predicate(entry));
        self.filters.push(label);
        self
    }
    /// Restricts matches to a declared phase key.
    pub fn in_phase(self, phase: &str) -> Self {
        self.filter(format!("phase={phase:?}"), |entry| entry.phase() == phase)
    }
    /// Restricts matches to an exact runtime task identity.
    pub fn task(self, task: &str) -> Self {
        self.filter(format!("task={task:?}"), |entry| entry.task() == task)
    }
    /// Returns exactly one result, reporting missing or ambiguous matches.
    pub fn one(&self) -> Result<&'a T, DependencyError> {
        self.optional()?.ok_or_else(|| DependencyError::Missing {
            selection: self.label(),
        })
    }
    /// Returns zero or one result; several matches produce an ambiguity error.
    pub fn optional(&self) -> Result<Option<&'a T>, DependencyError> {
        match self.entries.as_slice() {
            [] => Ok(None),
            [entry] => Ok(Some(*entry)),
            _ => Err(DependencyError::Ambiguous {
                selection: self.label(),
                matches: self
                    .entries
                    .iter()
                    .map(|entry| entry.description())
                    .collect(),
            }),
        }
    }
    /// Iterates all matching results in snapshot order, including zero matches.
    pub fn iter(&self) -> impl ExactSizeIterator<Item = &'a T> + '_ {
        self.entries.iter().copied()
    }
    fn label(&self) -> String {
        format!(
            "{} [{}]",
            std::any::type_name::<T>(),
            self.filters.join(", ")
        )
    }
}

impl Selection<'_, RecordingDependency> {
    /// Restricts recordings to an exact execution-unit registration key.
    pub fn execution_unit(self, key: &str) -> Self {
        self.filter(format!("execution_unit={key:?}"), |entry| {
            entry.execution_unit == key
        })
    }
    /// Restricts recordings to an exact member identity.
    pub fn member(self, member: &str) -> Self {
        self.filter(format!("member={member:?}"), |entry| entry.member == member)
    }
}

/// A completed member recording.
#[derive(Clone, Debug)]
pub struct RecordingDependency {
    artifacts: Option<crate::artifact::ArtifactLocator>,
    source: Source,
    execution_unit: String,
    member: String,
    final_iteration: u64,
    directory: PathBuf,
}
impl RecordingDependency {
    fn reader<T>(
        &self,
        field: &str,
    ) -> crate::UnitResult<crate::persistence::StoredStateSeriesReader>
    where
        T: serde::de::DeserializeOwned + serde::Serialize + Clone + Send + 'static,
    {
        use crate::persistence::{JsonPayloadDecoderRegistry, StoredStateSeriesReader};
        let decoders = JsonPayloadDecoderRegistry::new().with_json_field::<T>(field)?;
        Ok(if self.artifacts.is_some() {
            StoredStateSeriesReader::from_artifacts(self.artifacts()?, decoders)?
        } else {
            StoredStateSeriesReader::open_completed_recording(&self.directory, decoders)?
        })
    }

    /// Verify the latest chunk and take its last value from a single-field stream.
    pub fn latest<T>(&self, stream: &str, field: &str) -> crate::UnitResult<T>
    where
        T: serde::de::DeserializeOwned + serde::Serialize + Clone + Send + 'static,
    {
        Ok(self
            .reader::<T>(field)?
            .read_latest_state_from_stream(stream)?
            .take_payload::<T>(field)?)
    }

    /// Visit a typed single-field series in verified chunks through EOF.
    pub fn visit<T>(
        &self,
        stream: &str,
        field: &str,
        mut visit: impl FnMut(crate::state::StateTime, &T) -> crate::UnitResult,
    ) -> crate::UnitResult
    where
        T: serde::de::DeserializeOwned + serde::Serialize + Clone + Send + 'static,
    {
        self.reader::<T>(field)?.visit_stream(stream, |state| {
            visit(state.time(), state.payload::<T>(field)?)
        })
    }

    /// Opens the committed result as a portable verified artifact selection.
    pub fn artifacts(&self) -> std::io::Result<crate::artifact::ArtifactSet> {
        self.artifacts
            .as_ref()
            .ok_or_else(|| {
                std::io::Error::other(
                    "this snapshot contains only an explicit local workspace view",
                )
            })?
            .open()
    }

    /// Declared phase key.
    pub fn phase(&self) -> &str {
        &self.source.phase
    }
    /// Runtime-generated task identity.
    pub fn task(&self) -> &str {
        &self.source.task
    }
    /// Execution-unit registration key.
    pub fn execution_unit(&self) -> &str {
        &self.execution_unit
    }
    /// Member identity within its execution unit.
    pub fn member(&self) -> &str {
        &self.member
    }
    /// Final scientific iteration.
    pub fn final_iteration(&self) -> u64 {
        self.final_iteration
    }
    /// Completed recording directory.
    pub fn directory(&self) -> &Path {
        &self.directory
    }
}
impl sealed::Sealed for RecordingDependency {}
impl Dependency for RecordingDependency {
    fn phase(&self) -> &str {
        self.phase()
    }
    fn task(&self) -> &str {
        self.task()
    }
    fn description(&self) -> String {
        format!("{}/{}", self.phase(), self.task()) + &format!("/{}", self.member)
    }
}

impl Selection<'_, CalculationDependency> {
    /// Restricts calculation results to an exact execution-unit registration key.
    pub fn execution_unit(self, key: &str) -> Self {
        self.filter(format!("execution_unit={key:?}"), |entry| {
            entry.execution_unit == key
        })
    }
    /// Restricts calculation results to an exact member identity.
    pub fn member(self, member: &str) -> Self {
        self.filter(format!("member={member:?}"), |entry| entry.member == member)
    }
}

/// A completed calculation result.
#[derive(Clone, Debug)]
pub struct CalculationDependency {
    artifacts: Option<crate::artifact::ArtifactLocator>,
    source: Source,
    execution_unit: String,
    member: String,
    sha256: String,
    index: usize,
    directory: PathBuf,
}
impl CalculationDependency {
    /// Opens the committed result as a portable verified artifact selection.
    pub fn artifacts(&self) -> std::io::Result<crate::artifact::ArtifactSet> {
        self.artifacts
            .as_ref()
            .ok_or_else(|| {
                std::io::Error::other(
                    "this snapshot contains only an explicit local workspace view",
                )
            })?
            .open()
    }

    /// Declared phase key.
    pub fn phase(&self) -> &str {
        &self.source.phase
    }
    /// Runtime-generated task identity.
    pub fn task(&self) -> &str {
        &self.source.task
    }
    /// Execution-unit registration key.
    pub fn execution_unit(&self) -> &str {
        &self.execution_unit
    }
    /// Member identity within its execution unit.
    pub fn member(&self) -> &str {
        &self.member
    }
    /// Verify the complete envelope before returning a typed value.
    pub fn result<T: serde::de::DeserializeOwned>(&self) -> crate::UnitResult<T> {
        use std::io::Read;
        #[derive(Deserialize)]
        struct Envelope<T> {
            format: String,
            workload: String,
            task: String,
            index: usize,
            member: String,
            value: T,
        }
        let mut bytes = Vec::new();
        if self.artifacts.is_some() {
            self.artifacts()?
                .reader("result.json")?
                .read_to_end(&mut bytes)?;
        } else {
            crate::workspace::open_file(&self.directory.join("result.json"))?
                .read_to_end(&mut bytes)?;
        }
        if crate::artifact::digest_reader(bytes.as_slice())?.0 != self.sha256 {
            return Err("calculation checksum mismatch".into());
        }
        let envelope: Envelope<T> = serde_json::from_slice(&bytes)?;
        if envelope.format != crate::persistence::RESULT_FORMAT
            || envelope.workload != self.execution_unit
            || envelope.member != self.member
            || envelope.index != self.index
            || envelope.task != self.source.task
        {
            return Err("calculation result identity mismatch".into());
        }
        Ok(envelope.value)
    }
    /// Completed result directory.
    pub fn directory(&self) -> &Path {
        &self.directory
    }
}
impl sealed::Sealed for CalculationDependency {}
impl Dependency for CalculationDependency {
    fn phase(&self) -> &str {
        self.phase()
    }
    fn task(&self) -> &str {
        self.task()
    }
    fn description(&self) -> String {
        format!("{}/{}", self.phase(), self.task()) + &format!("/{}", self.member)
    }
}

/// A completed external executable or Python task.
#[derive(Clone, Debug)]
pub struct ProgramDependency {
    artifacts: Option<crate::artifact::ArtifactLocator>,
    source: Source,
    directory: PathBuf,
    executable: PathBuf,
    python_script: Option<PathBuf>,
}
impl ProgramDependency {
    /// Opens the committed result as a portable verified artifact selection.
    pub fn artifacts(&self) -> std::io::Result<crate::artifact::ArtifactSet> {
        self.artifacts
            .as_ref()
            .ok_or_else(|| {
                std::io::Error::other(
                    "this snapshot contains only an explicit local workspace view",
                )
            })?
            .open()
    }

    /// Declared phase key.
    pub fn phase(&self) -> &str {
        &self.source.phase
    }
    /// Runtime-generated task identity.
    pub fn task(&self) -> &str {
        &self.source.task
    }
    /// Standard artifacts directory, excluding logs and snapshots.
    pub fn directory(&self) -> &Path {
        &self.directory
    }
    /// Resolved launcher executable.
    pub fn executable(&self) -> &Path {
        &self.executable
    }
    /// Canonical Python script when this was a Python task.
    pub fn python_script(&self) -> Option<&Path> {
        self.python_script.as_deref()
    }
}
impl sealed::Sealed for ProgramDependency {}
impl Dependency for ProgramDependency {
    fn phase(&self) -> &str {
        self.phase()
    }
    fn task(&self) -> &str {
        self.task()
    }
    fn description(&self) -> String {
        format!("{}/{}", self.phase(), self.task())
    }
}

/// An aggregate converted NPY batch.
#[derive(Clone, Debug)]
pub struct NpyDependency {
    artifacts: Option<crate::artifact::ArtifactLocator>,
    source: Source,
    directory: PathBuf,
}
impl NpyDependency {
    /// Opens the committed result as a portable verified artifact selection.
    pub fn artifacts(&self) -> std::io::Result<crate::artifact::ArtifactSet> {
        self.artifacts
            .as_ref()
            .ok_or_else(|| {
                std::io::Error::other(
                    "this snapshot contains only an explicit local workspace view",
                )
            })?
            .open()
    }

    /// Declared phase key.
    pub fn phase(&self) -> &str {
        &self.source.phase
    }
    /// Runtime-generated task identity.
    pub fn task(&self) -> &str {
        &self.source.task
    }
    /// Verified-reader entry directory containing the batch manifest.
    pub fn directory(&self) -> &Path {
        &self.directory
    }
}
impl sealed::Sealed for NpyDependency {}
impl Dependency for NpyDependency {
    fn phase(&self) -> &str {
        self.phase()
    }
    fn task(&self) -> &str {
        self.task()
    }
    fn description(&self) -> String {
        format!("{}/{}", self.phase(), self.task())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn snapshot() -> Value {
        serde_json::json!([
            {"phase":"initialize", "tasks":[{"identity":"a", "output_directory":"/run/a", "workload":{"kind":"execution_unit","execution_unit":"init","members":[{"identity":"one","final_iteration":4,"output_directory":"/run/a"}]}}]},
            {"phase":"other", "tasks":[{"identity":"b", "output_directory":"/run/b", "workload":{"kind":"execution_unit","execution_unit":"init","members":[{"identity":"one","final_iteration":5,"output_directory":"/run/b"}]}}]}
        ])
    }
    #[test]
    fn selection_is_explicit_and_preserves_order_and_source() {
        let deps = Dependencies::from_json(snapshot()).unwrap();
        assert!(
            matches!(deps.recordings().execution_unit("init").one(), Err(DependencyError::Ambiguous { matches, .. }) if matches == ["initialize/a/one", "other/b/one"])
        );
        let selected = deps
            .recordings()
            .in_phase("initialize")
            .member("one")
            .one()
            .unwrap();
        assert_eq!(selected.directory(), Path::new("/run/a"));
        assert_eq!(
            deps.recordings()
                .iter()
                .map(|r| r.final_iteration())
                .collect::<Vec<_>>(),
            [4, 5]
        );
        assert!(
            deps.recordings()
                .in_phase("missing")
                .optional()
                .unwrap()
                .is_none()
        );
        assert!(matches!(
            deps.recordings().in_phase("missing").one(),
            Err(DependencyError::Missing { .. })
        ));
        assert_eq!(deps.raw_json(), &snapshot());
    }
    #[test]
    fn malformed_known_results_fail_and_extensions_remain_available() {
        let mut value = snapshot();
        value[0]["tasks"][0]["workload"]["members"][0]["final_iteration"] = "bad".into();
        assert!(Dependencies::from_json(value).is_err());
        let value = serde_json::json!([{"phase":"extension","tasks":[{"identity":"task","output_directory":"/output","workload":{"kind":"future","extra":1}}]}]);
        let deps = Dependencies::from_json(value.clone()).unwrap();
        assert_eq!(deps.raw_json(), &value);
        assert_eq!(deps.recordings().iter().len(), 0);
    }
}
