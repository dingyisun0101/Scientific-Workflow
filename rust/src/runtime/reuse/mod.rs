//! Selects complete prerequisite phases and preserves their existing output references.

use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

use serde::Deserialize;

mod receipt;

use crate::study::{StudyPhase, StudyPlan};
use receipt::TaskReuseExpectation;

use super::RuntimeError;
use super::execution::dependency_workload;
use super::summary::{MemberRunSummary, PhaseRunSummary, TaskRunKind, TaskRunSummary};

pub(super) type ReusedPhases = BTreeMap<(u64, usize), PhaseRunSummary>;

fn ancestors<'a>(phase: &'a StudyPhase, study: &'a StudyPlan, found: &mut HashSet<&'a str>) {
    for name in phase.dependencies() {
        if found.insert(name) {
            let dependency = study
                .phases()
                .iter()
                .find(|phase| phase.name() == name)
                .expect("Config validates dependency names");
            ancestors(dependency, study, found);
        }
    }
}

pub(super) fn prepare(study: &StudyPlan) -> Result<ReusedPhases, RuntimeError> {
    let mut needed = HashSet::new();
    let active = study
        .phase_order()
        .iter()
        .enumerate()
        .filter(|(index, _)| study.phase_is_active(*index))
        .map(|(_, &position)| study.phases()[position].name())
        .collect::<HashSet<_>>();
    for phase in study
        .phases()
        .iter()
        .filter(|phase| active.contains(phase.name()))
    {
        ancestors(phase, study, &mut needed);
    }
    let skipped = study
        .phase_order()
        .iter()
        .enumerate()
        .filter(|(index, position)| {
            !study.phase_is_active(*index) && needed.contains(study.phases()[**position].name())
        })
        .collect::<Vec<_>>();
    if skipped.is_empty() {
        return Ok(ReusedPhases::new());
    }
    let source = study.reuse_from().ok_or_else(|| RuntimeError::Reuse {
        phase: study.phases()[*skipped[0].1].name().to_owned(),
        path: study.project_root().to_path_buf(),
        reason: "inactive prerequisite phases require an explicit reuse_from execution directory"
            .into(),
    })?;
    for &(_, &position) in &skipped {
        let phase = &study.phases()[position];
        let mut predecessors = HashSet::new();
        ancestors(phase, study, &mut predecessors);
        if predecessors.iter().any(|name| active.contains(name)) {
            return Err(RuntimeError::Reuse {
                phase: phase.name().to_owned(),
                path: source.to_path_buf(),
                reason: "cannot reuse a phase whose prerequisite is selected to run again".into(),
            });
        }
    }
    let mut reused = ReusedPhases::new();
    for replicate in 0..study.replicate_policy().count() {
        let directory = source.join(format!("replicate-{replicate:06}"));
        for &(index, &position) in &skipped {
            let phase = &study.phases()[position];
            let mut predecessors = HashSet::new();
            ancestors(phase, study, &mut predecessors);
            let npy_filter_is_input = phase.name() == "$npy" || predecessors.contains("$npy");
            let active_tasks = phase.tasks().iter().filter(|task| task.is_active());
            let mut tasks = Vec::new();
            for task in active_tasks {
                let path = directory.join(format!("task-{:06}", task.output_ordinal()));
                let snapshot = task.config_snapshot();
                let provenance = task.execution_unit_provenance();
                let mut parameters = snapshot.parameters().clone();
                if let Some(provenance) = &provenance {
                    parameters[provenance.execution_unit()] = provenance.constants().clone();
                }
                let expected = TaskReuseExpectation {
                    identity: task.identity(),
                    configuration: task.configuration(),
                    snapshot: snapshot.bytes(),
                    execution_unit: task.execution_unit(),
                    executable: task.program_path(),
                    python_script: task.python_script(),
                    constants: provenance.as_ref().map(|p| p.constants()),
                    state: provenance.as_ref().and_then(|p| p.state()),
                    parameter_ordinal: provenance.as_ref().map(|p| p.parameter_ordinal()),
                    parameters,
                    python_environment: task.program_declaration().map(|p| p.environment()),
                    npy_filter_is_input,
                    kind: if task.is_npy() {
                        "npy"
                    } else {
                        task.kind_name()
                    },
                };
                let result = receipt::load_result(&path, &expected)
                    .and_then(|result| {
                        let workload: StoredWorkload = serde_json::from_value(result.workload)?;
                        Ok(TaskRunSummary {
                            identity: result.identity,
                            configuration: result.configuration,
                            output_directory: result.output_directory,
                            kind: workload.into(),
                        })
                    })
                    .map_err(|error| RuntimeError::Reuse {
                        phase: phase.name().to_owned(),
                        path: path.clone(),
                        reason: error.to_string(),
                    })?;
                tasks.push(result);
            }
            reused.insert(
                (replicate, index),
                PhaseRunSummary {
                    name: phase.name().into(),
                    tasks: tasks.into_boxed_slice(),
                    reused: true,
                },
            );
        }
    }
    Ok(reused)
}

pub(super) fn persist_task(
    task: &crate::study::StudyTask,
    result: &TaskRunSummary,
    replicate: &Path,
) -> Result<(), RuntimeError> {
    let directory = replicate.join(format!("task-{:06}", task.output_ordinal()));
    let processed = match result.kind() {
        TaskRunKind::Npy {
            processed_directory,
            ..
        } => Some(processed_directory.as_path()),
        _ => None,
    };
    crate::workspace::commit_task(result.output_directory(), processed, &task.artifacts).map_err(
        |source| RuntimeError::Task {
            task: task.identity().into(),
            source: Box::new(source),
        },
    )?;
    receipt::write_result(
        &directory,
        task.identity(),
        task.configuration(),
        result.output_directory(),
        dependency_workload(result.kind()),
    )
    .map_err(|source| RuntimeError::Task {
        task: task.identity().into(),
        source,
    })?;
    crate::workspace::commit_task(&directory, processed, &task.artifacts).map_err(|source| {
        RuntimeError::Task {
            task: task.identity().into(),
            source: Box::new(source),
        }
    })?;
    Ok(())
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum StoredWorkload {
    Calculation {
        execution_unit: Box<str>,
        members: Box<[super::summary::CalculationMember]>,
    },
    ExecutionUnit {
        execution_unit: Box<str>,
        members: Vec<StoredMember>,
    },
    Program {
        executable: PathBuf,
        python_script: Option<PathBuf>,
    },
    Python {
        executable: PathBuf,
        python_script: Option<PathBuf>,
    },
    Npy {
        launcher: PathBuf,
        processed_directory: PathBuf,
    },
}

#[derive(Deserialize)]
struct StoredMember {
    identity: Box<str>,
    final_iteration: u64,
    output_directory: PathBuf,
}

impl From<StoredWorkload> for TaskRunKind {
    fn from(value: StoredWorkload) -> Self {
        match value {
            StoredWorkload::Calculation {
                execution_unit,
                members,
            } => Self::Calculation {
                execution_unit,
                members,
            },
            StoredWorkload::ExecutionUnit {
                execution_unit,
                members,
            } => Self::ExecutionUnit {
                execution_unit,
                members: members
                    .into_iter()
                    .map(|member| MemberRunSummary {
                        identity: member.identity,
                        final_iteration: member.final_iteration,
                        output_directory: member.output_directory,
                    })
                    .collect(),
            },
            StoredWorkload::Program {
                executable,
                python_script,
            }
            | StoredWorkload::Python {
                executable,
                python_script,
            } => Self::Program {
                executable,
                python_script,
            },
            StoredWorkload::Npy {
                launcher,
                processed_directory,
            } => Self::Npy {
                launcher,
                processed_directory,
            },
        }
    }
}

/// Reuse is decided per completed task, even when its former phase failed.
/// Incompatible or incomplete active tasks restart in the new execution.
pub(super) fn recover_task(
    study: &StudyPlan,
    phase: &StudyPhase,
    task: &crate::study::StudyTask,
    replicate: u64,
) -> Option<TaskRunSummary> {
    let source = study.reuse_from()?;
    let path = source.join(format!(
        "replicate-{replicate:06}/task-{:06}",
        task.output_ordinal()
    ));
    let snapshot = task.config_snapshot();
    let provenance = task.execution_unit_provenance();
    let mut parameters = snapshot.parameters().clone();
    if let Some(p) = &provenance {
        parameters[p.execution_unit()] = p.constants().clone();
    }
    let mut predecessors = HashSet::new();
    ancestors(phase, study, &mut predecessors);
    let expected = TaskReuseExpectation {
        identity: task.identity(),
        configuration: task.configuration(),
        snapshot: snapshot.bytes(),
        execution_unit: task.execution_unit(),
        executable: task.program_path(),
        python_script: task.python_script(),
        constants: provenance.as_ref().map(|p| p.constants()),
        state: provenance.as_ref().and_then(|p| p.state()),
        parameter_ordinal: provenance.as_ref().map(|p| p.parameter_ordinal()),
        parameters,
        kind: if task.is_npy() {
            "npy"
        } else {
            task.kind_name()
        },
        python_environment: task.program_declaration().map(|p| p.environment()),
        npy_filter_is_input: phase.name() == "$npy" || predecessors.contains("$npy"),
    };
    let result = receipt::load_result(&path, &expected).ok()?;
    let workload: StoredWorkload = serde_json::from_value(result.workload).ok()?;
    Some(TaskRunSummary {
        identity: result.identity,
        configuration: result.configuration,
        output_directory: result.output_directory,
        kind: workload.into(),
    })
}

pub(super) fn persist_reused_phase(
    phase: &StudyPhase,
    summary: &PhaseRunSummary,
    replicate: &Path,
) -> Result<(), RuntimeError> {
    for (task, result) in phase
        .tasks()
        .iter()
        .filter(|t| t.is_active())
        .zip(summary.tasks())
    {
        persist_reused_task(task, result, replicate)?;
    }
    Ok(())
}
pub(super) fn persist_reused_task(
    task: &crate::study::StudyTask,
    result: &TaskRunSummary,
    replicate: &Path,
) -> Result<(), RuntimeError> {
    let directory = replicate.join(format!("task-{:06}", task.output_ordinal()));
    receipt::write_result(
        &directory,
        task.identity(),
        task.configuration(),
        result.output_directory(),
        dependency_workload(result.kind()),
    )
    .map_err(|source| RuntimeError::Task {
        task: task.identity().into(),
        source,
    })?;
    crate::workspace::commit_task(&directory, None, &Default::default()).map_err(|source| {
        RuntimeError::Task {
            task: task.identity().into(),
            source: Box::new(source),
        }
    })
}
