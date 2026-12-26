//! Validated Workflow-owned study manifest declarations.

use std::collections::{BTreeMap, HashSet};
use std::num::{NonZeroU64, NonZeroUsize};
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::Deserialize;
use serde_json::{Map, Value};

use super::document::child_pointer;
use super::error::ConfigError;
use super::python::PythonTaskDeclaration;

pub(crate) const WORKFLOW_SCHEMA_VERSION: u64 = 3;
pub(crate) const NPY_PHASE_NAME: &str = "$npy";

/// Effective allocation policy for linked execution-unit compute.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ComputeMode {
    /// Rebalance the study-wide budget equally across working invariant units.
    Auto,
    /// Give every working unit its authored fixed thread allocation.
    Isolated,
}

/// Effective policy for isolated study replicates.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct ReplicatePolicy {
    count: u64,
    scheduling: ReplicateScheduling,
    failure_policy: FailurePolicy,
}

impl ReplicatePolicy {
    /// Returns the positive number of replicate executions.
    pub(crate) const fn count(self) -> u64 {
        self.count
    }

    /// Returns the effective replicate scheduling policy.
    pub(crate) const fn scheduling(self) -> ReplicateScheduling {
        self.scheduling
    }

    /// Returns the effective response to a failed replicate.
    pub(crate) const fn failure_policy(self) -> FailurePolicy {
        self.failure_policy
    }
}

/// Effective scheduling mode for isolated replicates.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ReplicateScheduling {
    /// Complete one replicate before launching the next.
    Sequential,
    /// Launch eligible replicates concurrently.
    Parallel,
}

/// Effective failure propagation policy.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum FailurePolicy {
    /// Prevent further admission after the first failure.
    FailFast,
    /// Allow already-declared sibling work to finish.
    FinishAll,
}

/// The validated Workflow-owned portion of `wf_configs/study.json`.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct StudyManifest {
    precision: crate::Precision,
    disk_pause_at: Option<f64>,
    workflow_schema: u64,
    active_phases: Box<[usize]>,
    reuse_from: Option<PathBuf>,
    threads: usize,
    compute_mode: ComputeMode,
    master_seed: Option<u64>,
    replicates: ReplicatePolicy,
    persistence: PersistenceSpecification,
    reproduction: ReproductionSpecification,
    verification: Option<super::VerificationSpecification>,
}

impl StudyManifest {
    pub(crate) fn precision(&self) -> crate::Precision {
        self.precision
    }
    pub(crate) fn verification(&self) -> Option<&super::VerificationSpecification> {
        self.verification.as_ref()
    }
    pub(crate) fn reproduction(&self) -> &ReproductionSpecification {
        &self.reproduction
    }
    pub(crate) const fn disk_pause_at(&self) -> Option<f64> {
        self.disk_pause_at
    }
    /// Returns effective zero-based dependency-order phase indices.
    pub(crate) fn active_phases(&self) -> &[usize] {
        &self.active_phases
    }

    /// Returns the optional canonical source execution for completed prerequisites.
    pub(crate) fn reuse_from(&self) -> Option<&Path> {
        self.reuse_from.as_deref()
    }

    /// Returns the validated project-configuration schema generation.
    pub(crate) const fn workflow_schema(&self) -> u64 {
        self.workflow_schema
    }

    /// Returns the required study-wide global compute budget.
    pub(crate) const fn threads(&self) -> usize {
        self.threads
    }

    /// Returns the execution-unit compute allocation policy.
    pub(crate) const fn compute_mode(&self) -> ComputeMode {
        self.compute_mode
    }

    /// Returns the optional deterministic seed for the complete study.
    pub(crate) const fn master_seed(&self) -> Option<u64> {
        self.master_seed
    }

    /// Returns the complete effective replicate policy.
    pub(crate) const fn replicate_policy(&self) -> ReplicatePolicy {
        self.replicates
    }

    /// Returns the complete effective local-persistence settings.
    pub(crate) const fn persistence(&self) -> PersistenceSpecification {
        self.persistence
    }
}

/// Effective persistence settings parsed from the study manifest.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct PersistenceSpecification {
    chunk_target_bytes: NonZeroU64,
    queue_capacity_bytes: NonZeroU64,
}

impl PersistenceSpecification {
    /// Returns the positive approximate local chunk rollover target.
    pub(crate) const fn chunk_target_bytes(self) -> NonZeroU64 {
        self.chunk_target_bytes
    }

    /// Returns the positive per-stream backpressure capacity.
    pub(crate) const fn queue_capacity_bytes(self) -> NonZeroU64 {
        self.queue_capacity_bytes
    }
}

pub(crate) struct ParsedManifest {
    pub(crate) manifest: StudyManifest,
    pub(crate) state_paths: BTreeMap<Box<str>, PathBuf>,
    pub(crate) phases: Vec<ParsedPhase>,
}

#[derive(Clone)]
pub(crate) struct ParsedPhase {
    pub(crate) artifact_roles: Vec<crate::artifact::ArtifactDeclarations>,
    pub(crate) auto_name_prefix: Option<Box<str>>,
    pub(crate) name: Box<str>,
    pub(crate) dependencies: Box<[Box<str>]>,
    pub(crate) tasks: Vec<ParsedTask>,
    pub(crate) max_concurrency: usize,
    pub(crate) start_interval: Duration,
    pub(crate) timeout: Option<Duration>,
    pub(crate) failure_policy: FailurePolicy,
}

#[derive(Clone)]
pub(crate) enum ParsedTask {
    ExecutionUnit {
        execution_unit: Box<str>,
        simulation: Option<super::SimulationPlan>,
        calculation: bool,
        placement: crate::Placement,
        active: bool,
        state: Option<Box<str>>,
        timeout: Option<Duration>,
        threads: Option<usize>,
    },
    Program {
        program: PathBuf,
        args: Box<[Box<str>]>,
        seed_purpose: Option<Box<str>>,
        timeout: Option<Duration>,
        threads: usize,
    },
    Python {
        declaration: PythonTaskDeclaration,
        seed_purpose: Option<Box<str>>,
        timeout: Option<Duration>,
        threads: usize,
    },
    Npy {
        exclude_streams: Box<[Box<str>]>,
        threads: usize,
        auto: bool,
    },
}

pub(crate) fn parse(
    path: &Path,
    value: Value,
    runtime: &super::RuntimeSettings,
) -> Result<ParsedManifest, ConfigError> {
    let raw: RawStudy = serde_json::from_value(value)
        .map_err(|error| ConfigError::invalid(path, "/", error.to_string()))?;
    if raw.workflow_schema != WORKFLOW_SCHEMA_VERSION {
        return Err(ConfigError::invalid(
            path,
            "/workflow_schema",
            format!(
                "unsupported Workflow configuration schema {}; this release requires schema {}",
                raw.workflow_schema, WORKFLOW_SCHEMA_VERSION
            ),
        ));
    }
    for (name, source) in raw
        .reproduction
        .inputs
        .iter()
        .map(|(n, p)| (Some(n), p))
        .chain(raw.reproduction.software.iter().map(|p| (None, p)))
    {
        if let Some(name) = name {
            crate::artifact::validate_key(name)
                .map_err(|e| ConfigError::invalid(path, "/reproduction/inputs", e.to_string()))?;
            if let Some(locator) = runtime.input_bindings.get(name) {
                crate::artifact::validate_key(&locator.prefix).map_err(|e| {
                    ConfigError::invalid(path, "/reproduction/inputs", e.to_string())
                })?;
                let _: crate::protocol::RunId = locator
                    .run_id
                    .clone()
                    .try_into()
                    .map_err(|e| ConfigError::invalid(path, "/reproduction/inputs", e))?;
                continue;
            }
        }
        let source = if source.is_absolute() {
            source.clone()
        } else {
            path.parent()
                .and_then(Path::parent)
                .unwrap_or(Path::new("."))
                .join(source)
        };
        let metadata = std::fs::metadata(&source).map_err(|e| {
            ConfigError::invalid(path, "/reproduction", format!("{}: {e}", source.display()))
        })?;
        if !metadata.is_file() && !metadata.is_dir() {
            return Err(ConfigError::invalid(
                path,
                "/reproduction",
                "reproduction sources must be ordinary files or folders",
            ));
        }
    }
    for name in &raw.reproduction.environment {
        super::validate_environment_name(name)
            .map_err(|e| ConfigError::invalid(path, "/reproduction/environment", e.to_string()))?;
    }
    if let Some(verification) = &raw.verification {
        verification.resolve(
            path.parent()
                .and_then(Path::parent)
                .unwrap_or(Path::new(".")),
        )?;
    }
    if raw.phases.is_empty() {
        return Err(ConfigError::invalid(
            path,
            "/phases",
            "at least one phase must be declared",
        ));
    }
    let active_phases = runtime
        .active_phases
        .clone()
        .unwrap_or_else(|| (0..raw.phases.len()).collect());
    let mut selected = HashSet::new();
    for &index in &active_phases {
        if index >= raw.phases.len() || !selected.insert(index) {
            return Err(ConfigError::invalid(
                path,
                "/active_phases",
                "phase indices must be distinct zero-based integers smaller than the phase count",
            ));
        }
    }
    let reuse_from = runtime
        .reuse_from
        .clone()
        .and_then(|source| match source {
            super::ReuseSource::Local { execution } => Some(execution),
            super::ReuseSource::Run { .. } => None,
        })
        .map(|authored| {
            if authored.as_os_str().is_empty() {
                return Err(ConfigError::invalid(
                    path,
                    "/reuse_from",
                    "source execution must be nonempty",
                ));
            }
            let source = if authored.is_absolute() {
                authored
            } else {
                path.parent()
                    .and_then(Path::parent)
                    .expect("study.json is inside wf_configs")
                    .join(authored)
            };
            let source = std::fs::canonicalize(&source)
                .map_err(|error| ConfigError::invalid(path, "/reuse_from", error.to_string()))?;
            if !source.is_dir() || source.to_str().is_none() {
                return Err(ConfigError::invalid(
                    path,
                    "/reuse_from",
                    "source must be a UTF-8 execution directory",
                ));
            }
            Ok(source)
        })
        .transpose()?;
    if runtime.threads == 0 {
        return Err(ConfigError::invalid(
            path,
            "/threads",
            "study thread count must be positive",
        ));
    }
    if raw.replicates == 0 {
        return Err(ConfigError::invalid(
            path,
            "/replicates/count",
            "replicate count must be positive",
        ));
    }
    let chunk_target_bytes = megabytes_to_bytes(
        path,
        "/persistence/chunk_target_mb",
        runtime.persistence.chunk_target_mb,
    )?;
    let queue_capacity_bytes = megabytes_to_bytes(
        path,
        "/persistence/queue_capacity_mb",
        runtime.persistence.queue_capacity_mb,
    )?;

    if runtime
        .disk
        .pause_at_percent
        .is_some_and(|value| !value.is_finite() || value <= 0.0 || value > 100.0)
    {
        return Err(ConfigError::invalid(
            path,
            "/disk/pause_at_percent",
            "disk pause threshold must be greater than 0 and at most 100, or null to bypass",
        ));
    }
    let manifest = StudyManifest {
        precision: raw.precision,
        disk_pause_at: runtime.disk.pause_at_percent,
        workflow_schema: raw.workflow_schema,
        active_phases: active_phases.into_boxed_slice(),
        reuse_from,
        threads: runtime.threads,
        compute_mode: match runtime.compute.mode {
            super::runtime::ComputePolicy::Auto => ComputeMode::Auto,
            super::runtime::ComputePolicy::Isolated => ComputeMode::Isolated,
        },
        master_seed: raw.seed,
        replicates: ReplicatePolicy {
            count: raw.replicates,
            scheduling: runtime.replicate_scheduling.into(),
            failure_policy: runtime.replicate_failure_policy.into(),
        },
        reproduction: raw.reproduction,
        verification: raw.verification,
        persistence: PersistenceSpecification {
            chunk_target_bytes,
            queue_capacity_bytes,
        },
    };

    let mut state_paths = BTreeMap::new();
    for (name, state_path) in raw.paths.states {
        let pointer = child_pointer("/paths/states", &name);
        validate_identifier(path, &pointer, &name, "state")?;
        if state_path.as_os_str().is_empty() {
            return Err(ConfigError::invalid(
                path,
                &pointer,
                "state schema path must be nonempty",
            ));
        }
        if state_path.is_absolute() {
            return Err(ConfigError::invalid(
                path,
                &pointer,
                "state schema path must be relative to the project root",
            ));
        }
        if state_path.extension().and_then(std::ffi::OsStr::to_str) != Some("json") {
            return Err(ConfigError::invalid(
                path,
                pointer,
                "state schema path must use the `.json` extension",
            ));
        }
        state_paths.insert(name.into_boxed_str(), state_path);
    }

    let declared_names = raw.phases.keys().cloned().collect::<HashSet<_>>();
    let mut phases = Vec::with_capacity(raw.phases.len());
    for (name, value) in raw.phases {
        let phase_pointer = child_pointer("/phases", &name);
        validate_identifier(path, &phase_pointer, &name, "phase")?;
        let exclusions_authored = value.get("exclude_streams").is_some();
        let npy_resources_authored = value.get("threads").is_some() || value.get("mode").is_some();
        let raw: RawPhase = serde_json::from_value(value)
            .map_err(|error| ConfigError::invalid(path, &phase_pointer, error.to_string()))?;
        let npy_phase = name == NPY_PHASE_NAME;
        if npy_resources_authored && !npy_phase {
            return Err(ConfigError::invalid(
                path,
                &phase_pointer,
                "phase threads and mode are valid only on `$npy`",
            ));
        }
        let npy_threads = raw.threads.map_or(manifest.threads(), NonZeroUsize::get);
        if npy_threads > manifest.threads() {
            return Err(ConfigError::invalid(
                path,
                format!("{phase_pointer}/threads"),
                "NPY thread limit must not exceed study threads",
            ));
        }
        if exclusions_authored && !npy_phase {
            return Err(ConfigError::invalid(
                path,
                format!("{phase_pointer}/exclude_streams"),
                "exclude_streams is valid only on the reserved `$npy` phase",
            ));
        }
        let mut excluded = HashSet::new();
        for stream in &raw.exclude_streams {
            validate_identifier(
                path,
                &format!("{phase_pointer}/exclude_streams"),
                stream,
                "excluded stream",
            )?;
            if !excluded.insert(stream) {
                return Err(ConfigError::invalid(
                    path,
                    format!("{phase_pointer}/exclude_streams"),
                    "excluded stream names must be distinct",
                ));
            }
        }
        if !npy_phase && raw.tasks.is_empty() {
            return Err(ConfigError::invalid(
                path,
                format!("{phase_pointer}/tasks"),
                "a phase must declare at least one task",
            ));
        }
        if npy_phase && !raw.tasks.is_empty() {
            return Err(ConfigError::invalid(
                path,
                format!("{phase_pointer}/tasks"),
                "the reserved `$npy` phase synthesizes its task and must not declare `tasks`",
            ));
        }
        if npy_phase && raw.after.is_empty() {
            return Err(ConfigError::invalid(
                path,
                format!("{phase_pointer}/after"),
                "the reserved `$npy` phase requires at least one prerequisite phase",
            ));
        }
        if raw.max_concurrency == 0 {
            return Err(ConfigError::invalid(
                path,
                format!("{phase_pointer}/max_concurrency"),
                "maximum concurrency must be positive",
            ));
        }

        let mut dependencies = Vec::with_capacity(raw.after.len());
        let mut seen_dependencies = HashSet::with_capacity(raw.after.len());
        for dependency in raw.after {
            validate_identifier(
                path,
                &format!("{phase_pointer}/after"),
                &dependency,
                "phase dependency",
            )?;
            if dependency == name {
                return Err(ConfigError::invalid(
                    path,
                    format!("{phase_pointer}/after"),
                    "a phase cannot depend on itself",
                ));
            }
            if !declared_names.contains(&dependency) {
                return Err(ConfigError::UnknownDependency {
                    phase: name.clone(),
                    dependency,
                });
            }
            if !seen_dependencies.insert(dependency.clone()) {
                return Err(ConfigError::invalid(
                    path,
                    format!("{phase_pointer}/after"),
                    format!("dependency `{dependency}` is repeated"),
                ));
            }
            dependencies.push(dependency.into_boxed_str());
        }

        let mut tasks = Vec::with_capacity(raw.tasks.len());
        let mut artifact_roles = Vec::new();
        for (index, task) in raw.tasks.into_iter().enumerate() {
            let pointer = format!("{phase_pointer}/tasks/{index}");
            task.artifacts
                .validate()
                .map_err(|e| ConfigError::invalid(path, &pointer, e.to_string()))?;
            artifact_roles.push(task.artifacts.clone());
            let timeout = task.timeout_ms.map(Duration::from_millis);
            let requested_threads = task
                .resources
                .as_ref()
                .map_or(1, |resources| resources.threads.get());
            let seed_purpose = task
                .seed
                .map(|seed| {
                    validate_identifier(
                        path,
                        &format!("{pointer}/seed/purpose"),
                        &seed.purpose,
                        "seed purpose",
                    )?;
                    if manifest.master_seed().is_none() {
                        return Err(ConfigError::invalid(
                            path,
                            format!("{pointer}/seed"),
                            "a program seed request requires top-level `seed`",
                        ));
                    }
                    Ok(seed.purpose.into_boxed_str())
                })
                .transpose()?;
            let calculation = task.calculation.is_some();
            let (execution_unit, simulation_plan) = match (
                task.simulation,
                task.calculation,
                task.run_until,
                task.record,
            ) {
                (Some(key), None, Some(run_until), Some(record)) if task.state.is_none() => {
                    (Some(key), Some(super::SimulationPlan { run_until, record }))
                }
                (Some(key), None, None, None) => (Some(key), None),
                (None, Some(key), None, None) if task.state.is_none() => (Some(key), None),
                (None, None, None, None) if task.placement.is_none() => (None, None),
                _ => {
                    return Err(ConfigError::invalid(
                        path,
                        &pointer,
                        "choose one simulation or calculation. Only deferred simulations accept run_until and record together",
                    ));
                }
            };
            match (execution_unit, task.program, task.python) {
                (Some(execution_unit), None, None)
                    if task.args.is_empty() && seed_purpose.is_none() =>
                {
                    validate_identifier(
                        path,
                        &format!(
                            "{pointer}/{}",
                            if calculation {
                                "calculation"
                            } else {
                                "simulation"
                            }
                        ),
                        &execution_unit,
                        "execution unit",
                    )?;
                    if let Some(state) = task.state.as_deref() {
                        validate_identifier(path, &format!("{pointer}/state"), state, "state")?;
                    }
                    let threads = task.resources.map(|resources| resources.threads.get());
                    match manifest.compute_mode() {
                        ComputeMode::Isolated if threads.is_none() => {
                            return Err(ConfigError::invalid(
                                path,
                                format!("{pointer}/resources"),
                                "isolated compute allocation requires resources.threads on every execution-unit task",
                            ));
                        }
                        ComputeMode::Isolated => validate_task_threads(
                            path,
                            &pointer,
                            threads.expect("checked isolated allocation"),
                            manifest.threads(),
                        )?,
                        ComputeMode::Auto => {
                            // Study knows the registered compute owner. Fixed
                            // requests are valid for native backend admission;
                            // Workflow-pool tasks are rejected at that boundary.
                            if let Some(threads) = threads {
                                validate_task_threads(path, &pointer, threads, manifest.threads())?;
                            }
                        }
                    }
                    tasks.push(ParsedTask::ExecutionUnit {
                        execution_unit: execution_unit.into_boxed_str(),
                        simulation: simulation_plan,
                        calculation,
                        placement: task.placement.unwrap_or_default(),
                        active: task.active.unwrap_or(true),
                        state: task.state.map(String::into_boxed_str),
                        timeout,
                        threads,
                    });
                }
                (None, Some(program), None) if task.state.is_none() && task.active.is_none() => {
                    validate_task_threads(path, &pointer, requested_threads, manifest.threads())?;
                    if program.as_os_str().is_empty() {
                        return Err(ConfigError::invalid(
                            path,
                            format!("{pointer}/program"),
                            "program path must be nonempty",
                        ));
                    }
                    tasks.push(ParsedTask::Program {
                        program,
                        args: task.args.into_iter().map(String::into_boxed_str).collect(),
                        seed_purpose,
                        timeout,
                        threads: requested_threads,
                    });
                }
                (None, None, Some(declaration))
                    if task.state.is_none() && task.args.is_empty() && task.active.is_none() =>
                {
                    validate_task_threads(path, &pointer, requested_threads, manifest.threads())?;
                    tasks.push(ParsedTask::Python {
                        declaration,
                        seed_purpose,
                        timeout,
                        threads: requested_threads,
                    });
                }
                _ => {
                    return Err(ConfigError::invalid(
                        path,
                        pointer,
                        "choose exactly one simulation, calculation, program or python task with valid options",
                    ));
                }
            }
        }
        if npy_phase {
            artifact_roles.push(Default::default());
            tasks.push(ParsedTask::Npy {
                threads: npy_threads,
                auto: matches!(raw.mode, RawNpyMode::Auto),
                exclude_streams: raw
                    .exclude_streams
                    .into_iter()
                    .map(String::into_boxed_str)
                    .collect(),
            });
        }

        if let Some(naming) = &raw.task_names
            && naming.prefix.chars().any(char::is_control)
        {
            return Err(ConfigError::invalid(
                path,
                format!("{phase_pointer}/task_names/prefix"),
                "task name prefix must not contain control characters",
            ));
        }
        phases.push(ParsedPhase {
            artifact_roles,
            auto_name_prefix: raw.task_names.map(|naming| {
                let RawTaskNameMode::Auto = naming.mode;
                naming.prefix.trim().into()
            }),
            name: name.into_boxed_str(),
            dependencies: dependencies.into_boxed_slice(),
            tasks,
            max_concurrency: raw.max_concurrency,
            start_interval: Duration::from_millis(raw.start_interval_ms),
            timeout: raw.timeout_ms.map(Duration::from_millis),
            failure_policy: raw.failure_policy.into(),
        });
    }

    validate_acyclic(path, &phases)?;
    Ok(ParsedManifest {
        manifest,
        state_paths,
        phases,
    })
}

fn validate_task_threads(
    path: &Path,
    pointer: &str,
    requested: usize,
    available: usize,
) -> Result<(), ConfigError> {
    if requested > available {
        return Err(ConfigError::invalid(
            path,
            format!("{pointer}/resources/threads"),
            format!(
                "task thread request {requested} exceeds the study-wide thread budget {available}"
            ),
        ));
    }
    Ok(())
}

fn megabytes_to_bytes(
    path: &Path,
    pointer: &'static str,
    megabytes: NonZeroU64,
) -> Result<NonZeroU64, ConfigError> {
    megabytes
        .get()
        .checked_mul(BYTES_PER_MEGABYTE)
        .and_then(NonZeroU64::new)
        .ok_or_else(|| {
            ConfigError::invalid(
                path,
                pointer,
                "persistence size is too large to represent as a byte count",
            )
        })
}

fn validate_identifier(
    path: &Path,
    pointer: &str,
    value: &str,
    kind: &str,
) -> Result<(), ConfigError> {
    if value.is_empty() || value.trim() != value {
        return Err(ConfigError::invalid(
            path,
            pointer,
            format!("{kind} must be nonempty and contain no surrounding whitespace"),
        ));
    }
    Ok(())
}

fn validate_acyclic(path: &Path, phases: &[ParsedPhase]) -> Result<(), ConfigError> {
    fn visit(
        index: usize,
        phases: &[ParsedPhase],
        by_name: &std::collections::HashMap<&str, usize>,
        states: &mut [u8],
    ) -> Option<String> {
        if states[index] == 1 {
            return Some(phases[index].name.to_string());
        }
        if states[index] == 2 {
            return None;
        }
        states[index] = 1;
        for dependency in &phases[index].dependencies {
            let dependency = by_name[dependency.as_ref()];
            if let Some(phase) = visit(dependency, phases, by_name, states) {
                return Some(phase);
            }
        }
        states[index] = 2;
        None
    }

    let by_name = phases
        .iter()
        .enumerate()
        .map(|(index, phase)| (phase.name.as_ref(), index))
        .collect::<std::collections::HashMap<_, _>>();
    let mut states = vec![0_u8; phases.len()];
    for index in 0..phases.len() {
        if let Some(phase) = visit(index, phases, &by_name, &mut states) {
            return Err(ConfigError::invalid(
                path,
                "/phases",
                format!("phase dependency cycle includes `{phase}`"),
            ));
        }
    }
    Ok(())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawStudy {
    #[serde(default)]
    precision: crate::Precision,
    workflow_schema: u64,
    #[serde(default)]
    paths: RawPaths,
    #[serde(default)]
    seed: Option<u64>,
    #[serde(default = "one_replicate")]
    replicates: u64,
    #[serde(default)]
    reproduction: ReproductionSpecification,
    #[serde(default)]
    verification: Option<super::VerificationSpecification>,
    phases: Map<String, Value>,
}

fn one_replicate() -> u64 {
    1
}

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawPaths {
    #[serde(default)]
    states: BTreeMap<String, PathBuf>,
}

const BYTES_PER_MEGABYTE: u64 = 1_000_000;
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawPhase {
    #[serde(default)]
    task_names: Option<RawTaskNames>,
    #[serde(default)]
    threads: Option<NonZeroUsize>,
    #[serde(default)]
    mode: RawNpyMode,
    #[serde(default)]
    exclude_streams: Vec<String>,
    #[serde(default)]
    after: Vec<String>,
    #[serde(default)]
    tasks: Vec<RawTask>,
    #[serde(default = "default_max_concurrency")]
    max_concurrency: usize,
    #[serde(default)]
    start_interval_ms: u64,
    #[serde(default)]
    timeout_ms: Option<u64>,
    #[serde(default)]
    failure_policy: RawFailurePolicy,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawTaskNames {
    mode: RawTaskNameMode,
    #[serde(default)]
    prefix: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum RawTaskNameMode {
    Auto,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "snake_case")]
enum RawNpyMode {
    Fixed,
    #[default]
    Auto,
}

const fn default_max_concurrency() -> usize {
    1
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawTask {
    #[serde(default)]
    artifacts: crate::artifact::ArtifactDeclarations,
    #[serde(default)]
    calculation: Option<String>,
    #[serde(default)]
    placement: Option<crate::Placement>,
    #[serde(default)]
    simulation: Option<String>,
    #[serde(default)]
    run_until: Option<super::RunUntil>,
    #[serde(default)]
    record: Option<BTreeMap<String, super::RecordingSchedule>>,
    #[serde(default)]
    active: Option<bool>,
    #[serde(default)]
    state: Option<String>,
    #[serde(default)]
    program: Option<PathBuf>,
    #[serde(default)]
    python: Option<PythonTaskDeclaration>,
    #[serde(default)]
    args: Vec<String>,
    #[serde(default)]
    timeout_ms: Option<u64>,
    #[serde(default)]
    seed: Option<RawProgramSeed>,
    #[serde(default)]
    resources: Option<RawTaskResources>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawTaskResources {
    threads: NonZeroUsize,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawProgramSeed {
    purpose: String,
}

#[derive(Clone, Copy, Debug, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum RawReplicateScheduling {
    #[default]
    Sequential,
    Parallel,
}

impl From<RawReplicateScheduling> for ReplicateScheduling {
    fn from(value: RawReplicateScheduling) -> Self {
        match value {
            RawReplicateScheduling::Sequential => Self::Sequential,
            RawReplicateScheduling::Parallel => Self::Parallel,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum RawFailurePolicy {
    #[default]
    FailFast,
    FinishAll,
}

impl From<RawFailurePolicy> for FailurePolicy {
    fn from(value: RawFailurePolicy) -> Self {
        match value {
            RawFailurePolicy::FailFast => Self::FailFast,
            RawFailurePolicy::FinishAll => Self::FinishAll,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct ReproductionSpecification {
    pub(crate) inputs: BTreeMap<String, PathBuf>,
    pub(crate) software: Vec<PathBuf>,
    pub(crate) environment: Vec<String>,
}
