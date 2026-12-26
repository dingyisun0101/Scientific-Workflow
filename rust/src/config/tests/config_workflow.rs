//! Target project-specification and resolved-parameter configuration boundary.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use super::*;
use scientific_workflow::state::schema_from_json_value;
use serde::Deserialize;

static NEXT_PROJECT: AtomicUsize = AtomicUsize::new(0);

#[test]
fn disk_policy_and_npy_resource_limits_are_strict() {
    use crate::test_support::parse_manifest as parse;
    use serde_json::json;
    let base = json!({"workflow_schema":3, "threads":4, "compute":{"mode":"auto"}, "phases":{
        "run":{"tasks":[{"simulation":"unit"}]}, "$npy":{"after":["run"], "threads":2, "mode":"auto"}
    }});
    let parsed = parse(Path::new("wf_configs/study.json"), base.clone()).unwrap();
    assert_eq!(parsed.manifest.disk_pause_at(), Some(95.0));
    assert_eq!(parsed.manifest.precision(), crate::Precision::Double);
    let mut changed = base.clone();
    changed["precision"] = json!("f32");
    assert_eq!(
        parse(Path::new("study.json"), changed.clone())
            .unwrap()
            .manifest
            .precision(),
        crate::Precision::Single
    );
    for invalid in [
        json!("f16"),
        json!("F32"),
        json!(32),
        json!(null),
        json!({"real":"f32"}),
    ] {
        changed["precision"] = invalid;
        assert!(parse(Path::new("study.json"), changed.clone()).is_err());
    }
    let mut defaults = base.clone();
    defaults["phases"]["$npy"]
        .as_object_mut()
        .unwrap()
        .remove("threads");
    defaults["phases"]["$npy"]
        .as_object_mut()
        .unwrap()
        .remove("mode");
    let default_phase = parse(Path::new("study.json"), defaults).unwrap();
    assert!(matches!(
        &default_phase.phases[1].tasks[0],
        crate::config::manifest::ParsedTask::Npy {
            threads: 4,
            auto: true,
            ..
        }
    ));
    assert!(matches!(
        &parsed.phases[1].tasks[0],
        crate::config::manifest::ParsedTask::Npy {
            threads: 2,
            auto: true,
            ..
        }
    ));
    for value in [json!(null), json!(90), json!(99.5)] {
        let mut changed = base.clone();
        changed["disk"] = json!({"pause_at_percent":value});
        assert!(parse(Path::new("study.json"), changed).is_ok());
    }
    for value in [json!(0), json!(-1), json!(101), json!("95")] {
        let mut changed = base.clone();
        changed["disk"] = json!({"pause_at_percent":value});
        assert!(parse(Path::new("study.json"), changed).is_err());
    }
    for value in [json!(0), json!(5), json!(1.5)] {
        let mut changed = base.clone();
        changed["phases"]["$npy"]["threads"] = value;
        assert!(parse(Path::new("study.json"), changed).is_err());
    }
    let mut changed = base;
    changed["phases"]["run"]["threads"] = json!(2);
    assert!(parse(Path::new("study.json"), changed).is_err());
}

struct TestProject(PathBuf);

impl TestProject {
    fn new(study: &str, parameter_sections: &[(&str, &str)]) -> Self {
        let mut study: serde_json::Value = serde_json::from_str(study).unwrap();
        let root = study.as_object_mut().unwrap();
        root.entry("workflow_schema").or_insert(3.into());
        root.entry("threads").or_insert(2.into());
        root.entry("compute")
            .or_insert_with(|| serde_json::json!({"mode": "auto"}));
        let phase_count = root
            .get("phases")
            .and_then(serde_json::Value::as_object)
            .map_or(0, |p| p.len());
        root.entry("active_phases")
            .or_insert_with(|| serde_json::json!((0..phase_count).collect::<Vec<_>>()));
        root.entry("paths").or_insert_with(
            || serde_json::json!({"states":{"default":"wf_configs/states/default.json"}}),
        );
        if let Some(phases) = root
            .get_mut("phases")
            .and_then(serde_json::Value::as_object_mut)
        {
            for phase in phases.values_mut() {
                if let Some(tasks) = phase
                    .get_mut("tasks")
                    .and_then(serde_json::Value::as_array_mut)
                {
                    for task in tasks {
                        if task.get("simulation").is_some() && task.get("state").is_none() {
                            task.as_object_mut()
                                .unwrap()
                                .insert("state".to_owned(), "default".into());
                        }
                    }
                }
            }
        }
        Self::write(
            &serde_json::to_string_pretty(&study).unwrap(),
            parameter_sections,
        )
    }

    fn new_raw(study: &str, parameter_sections: &[(&str, &str)]) -> Self {
        let Ok(mut document) = serde_json::from_str::<serde_json::Value>(study) else {
            return Self::write(study, parameter_sections);
        };
        if let Some(root) = document.as_object_mut() {
            root.entry("compute")
                .or_insert_with(|| serde_json::json!({"mode": "auto"}));
        }
        Self::write(
            &serde_json::to_string_pretty(&document).unwrap(),
            parameter_sections,
        )
    }

    fn write(study: &str, parameter_sections: &[(&str, &str)]) -> Self {
        let sequence = NEXT_PROJECT.fetch_add(1, Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!(
            "scientific-workflow-config-{sequence}-{}",
            std::process::id()
        ));
        fs::create_dir_all(root.join("wf_configs/states")).unwrap();
        crate::test_support::write_fixture(root.join("wf_configs/study.json"), study).unwrap();
        fs::write(
            root.join("wf_configs/states/default.json"),
            r#"{
              "fields": [
                {"name": "population"},
                {"name": "energy", "description": "Current energy"}
              ]
            }"#,
        )
        .unwrap();
        let parameters = parameter_sections
            .iter()
            .map(|(name, source)| format!("{name:?}:{source}"))
            .collect::<Vec<_>>()
            .join(",");
        fs::write(
            root.join("wf_configs/parameters.json"),
            format!("{{{parameters}}}"),
        )
        .unwrap();
        Self(root)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TestProject {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

fn manifest() -> &'static str {
    r#"{ "active_phases": [0,1],
      "seed": 8675309,
      "replicates": {
        "count": 3,
        "scheduling": "parallel",
        "failure_policy": "finish_all"
      },
      "persistence": {
        "chunk_target_mb": 2,
        "queue_capacity_mb": 3
      },
      "phases": {
        "simulate": {
          "tasks": [{
            "simulation": "unit",
            "timeout_ms": 250
          }],
          "max_concurrency": 2,
          "start_interval_ms": 10000
        },
        "analyze": {
          "after": ["simulate"],
          "tasks": [{
            "simulation": "analysis"
          }],
          "timeout_ms": 500,
          "failure_policy": "finish_all"
        }
      }
    }"#
}

fn execution_unit_task(task: &ResolvedTask) -> &ResolvedExecutionUnitParameters {
    match task {
        ResolvedTask::ExecutionUnit { parameters, .. } => parameters,
        ResolvedTask::Program { .. } => panic!("expected a unit task"),
    }
}

fn execution_unit_state(task: &ResolvedTask) -> &str {
    match task {
        ResolvedTask::ExecutionUnit { state, .. } => state
            .as_deref()
            .expect("test helper expects an explicit project state"),
        ResolvedTask::Program { .. } => panic!("expected a unit task"),
    }
}

fn program_task(task: &ResolvedTask) -> &ResolvedProgramTask {
    match task {
        ResolvedTask::ExecutionUnit { .. } => panic!("expected a program task"),
        ResolvedTask::Program { program, .. } => program,
    }
}

#[test]
fn execution_unit_state_and_state_paths_may_be_omitted_for_later_provider_resolution() {
    let project = TestProject::new_raw(
        r#"{ "active_phases": [0],
          "workflow_schema": 3,
          "threads": 2,
          "phases": {
            "simulate": {
              "tasks": [{"simulation":"unit"}]
            }
          }
        }"#,
        &[("unit", r#"{"steps":1}"#)],
    );

    let specification = ProjectSpecification::load(project.path()).unwrap();
    assert!(specification.state_schemas().is_empty());
    assert!(matches!(
        &specification.phases()[0].tasks()[0],
        ResolvedTask::ExecutionUnit { state: None, .. }
    ));
}

#[test]
fn one_project_root_compiles_every_document_into_a_resolved_specification() {
    let project = TestProject::new(
        manifest(),
        &[
            (
                "unit",
                r#"{
                  "shape": [64, 64],
                  "temperature": {"$sweep": [280.0, 300.0]},
                  "solver": {"method": {"$sweep": ["rk4", "euler"]}}
                }"#,
            ),
            ("analysis", r#"{"minimum": 0.25}"#),
        ],
    );

    let specification = ProjectSpecification::load(project.path()).unwrap();
    assert!(specification.project_root().is_absolute());
    assert_eq!(specification.phases().len(), 2);
    assert_eq!(specification.manifest().master_seed(), Some(8_675_309));
    assert_eq!(specification.manifest().threads(), 2);

    let replicates = specification.manifest().replicate_policy();
    assert_eq!(replicates.count(), 3);
    assert_eq!(replicates.scheduling(), ReplicateScheduling::Parallel);
    assert_eq!(replicates.failure_policy(), FailurePolicy::FinishAll);
    let persistence = specification.manifest().persistence();
    assert_eq!(persistence.chunk_target_bytes().get(), 2_000_000);
    assert_eq!(persistence.queue_capacity_bytes().get(), 3_000_000);

    let simulation = &specification.phases()[0];
    assert_eq!(simulation.name(), "simulate");
    assert_eq!(simulation.tasks().len(), 4);
    assert_eq!(simulation.max_concurrency(), 2);
    assert_eq!(simulation.start_interval(), Duration::from_secs(10));
    assert_eq!(simulation.failure_policy(), FailurePolicy::FailFast);

    #[derive(Debug, Deserialize, PartialEq)]
    struct Solver {
        method: String,
    }
    #[derive(Debug, Deserialize, PartialEq)]
    struct Constants {
        shape: Vec<usize>,
        temperature: f64,
        solver: Solver,
    }

    let decoded = simulation
        .tasks()
        .iter()
        .map(execution_unit_task)
        .map(ResolvedExecutionUnitParameters::decode::<Constants>)
        .collect::<Result<Vec<_>, _>>()
        .unwrap();
    assert_eq!(
        decoded,
        [
            Constants {
                shape: vec![64, 64],
                temperature: 280.0,
                solver: Solver {
                    method: "rk4".to_owned()
                }
            },
            Constants {
                shape: vec![64, 64],
                temperature: 280.0,
                solver: Solver {
                    method: "euler".to_owned()
                }
            },
            Constants {
                shape: vec![64, 64],
                temperature: 300.0,
                solver: Solver {
                    method: "rk4".to_owned()
                }
            },
            Constants {
                shape: vec![64, 64],
                temperature: 300.0,
                solver: Solver {
                    method: "euler".to_owned()
                }
            },
        ]
    );
    assert_eq!(
        execution_unit_task(&simulation.tasks()[3]).execution_unit(),
        "unit"
    );
    assert_eq!(execution_unit_task(&simulation.tasks()[3]).ordinal(), 3);
    assert_eq!(
        execution_unit_task(&simulation.tasks()[3]).timeout(),
        Some(Duration::from_millis(250))
    );
    assert_eq!(
        execution_unit_task(&simulation.tasks()[3]).resolved_value(),
        &serde_json::json!({
            "shape": [64, 64],
            "temperature": 300.0,
            "solver": {"method": "euler"}
        })
    );

    let analysis = &specification.phases()[1];
    assert_eq!(analysis.dependencies().collect::<Vec<_>>(), ["simulate"]);
    assert_eq!(analysis.timeout(), Some(Duration::from_millis(500)));
    assert_eq!(analysis.failure_policy(), FailurePolicy::FinishAll);
}

#[test]
fn top_level_sweeps_expand_every_task_while_execution_unit_sweeps_remain_local() {
    let project = TestProject::new(
        r#"{ "active_phases": [0],
          "phases": {
            "simulate": {
              "tasks": [{"simulation":"unit"}]
            }
          }
        }"#,
        &[
            ("species", r#"{"$sweep":[200,400]}"#),
            ("shared", r#"{"scale":0.3}"#),
            ("unit", r#"{"steps":{"$sweep":[1,2]}}"#),
        ],
    );

    let specification = ProjectSpecification::load(project.path()).unwrap();
    let tasks = specification.phases()[0].tasks();
    assert_eq!(tasks.len(), 4);
    assert_eq!(
        tasks
            .iter()
            .map(ResolvedTask::configuration)
            .collect::<Vec<_>>(),
        [0, 0, 1, 1]
    );

    let resolved = tasks
        .iter()
        .map(|task| {
            let snapshot: serde_json::Value =
                serde_json::from_slice(task.snapshot().bytes()).unwrap();
            (
                snapshot["config"]["parameters.json"]["species"]
                    .as_u64()
                    .unwrap(),
                execution_unit_task(task)
                    .decode::<serde_json::Value>()
                    .unwrap()["steps"]
                    .as_u64()
                    .unwrap(),
            )
        })
        .collect::<Vec<_>>();
    assert_eq!(resolved, [(200, 1), (200, 2), (400, 1), (400, 2)]);
}

#[test]
fn nested_local_axes_preserve_one_initialization_per_global_configuration() {
    let project = TestProject::new(
        r#"{ "active_phases": [0,1],"phases": {
            "init": {"tasks": [{"simulation": "initialize"}]},
            "evolve": {"after": ["init"], "start_interval_ms": 60000,
                       "tasks": [{"simulation": "unit"}]}
        }}"#,
        &[
            ("scenario", r#"{"$sweep": [10, 20]}"#),
            ("initialize", "{}"),
            (
                "unit",
                r#"{"steps": 3, "noise": {"$sweep": [null, {
                "size": {"$sweep": [2, 4]}, "strength": {"$sweep": [0.1, 0.8]}
            }]}}"#,
            ),
        ],
    );
    let first = ProjectSpecification::load(project.path()).unwrap();
    let second = ProjectSpecification::load(project.path()).unwrap();
    let init = first
        .phases()
        .iter()
        .find(|phase| phase.name() == "init")
        .unwrap();
    assert_eq!(
        init.tasks()
            .iter()
            .map(ResolvedTask::configuration)
            .collect::<Vec<_>>(),
        [0, 1]
    );
    let evolve = first
        .phases()
        .iter()
        .find(|phase| phase.name() == "evolve")
        .unwrap();
    assert_eq!(evolve.start_interval(), Duration::from_secs(60));
    let values = |specification: &ProjectSpecification| {
        specification
            .phases()
            .iter()
            .find(|phase| phase.name() == "evolve")
            .unwrap()
            .tasks()
            .iter()
            .map(|task| {
                (
                    task.configuration(),
                    execution_unit_task(task)
                        .decode::<serde_json::Value>()
                        .unwrap(),
                )
            })
            .collect::<Vec<_>>()
    };
    let actual = values(&first);
    assert_eq!(actual, values(&second));
    assert_eq!(actual.len(), 10);
    for (configuration, group) in actual.as_chunks::<5>().0.iter().enumerate() {
        assert!(group.iter().all(|(index, _)| *index == configuration));
        assert_eq!(group[0].1, serde_json::json!({"steps": 3, "noise": null}));
        for (case, (size, strength)) in [(2, 0.1), (2, 0.8), (4, 0.1), (4, 0.8)]
            .into_iter()
            .enumerate()
        {
            assert_eq!(
                group[case + 1].1,
                serde_json::json!({
                    "steps": 3, "noise": {"size": size, "strength": strength}
                })
            );
        }
    }
}

#[test]
fn reserved_npy_phase_synthesizes_one_aggregate_task() {
    let project = TestProject::new(
        r#"{ "active_phases": [0,1],
          "phases": {
            "simulate": {"tasks": [{"simulation":"unit"}]},
            "$npy": {"after": ["simulate"]}
          }
        }"#,
        &[
            ("species", r#"{"$sweep":[100,200]}"#),
            ("unit", r#"{"steps":1}"#),
        ],
    );

    let specification = ProjectSpecification::load(project.path()).unwrap();
    let npy = &specification.phases()[1];
    assert_eq!(npy.name(), "$npy");
    assert_eq!(npy.dependencies().collect::<Vec<_>>(), ["simulate"]);
    assert_eq!(npy.tasks().len(), 1);
    assert_eq!(
        npy.tasks()
            .iter()
            .map(ResolvedTask::configuration)
            .collect::<Vec<_>>(),
        [0]
    );
    assert!(
        npy.tasks()
            .iter()
            .map(program_task)
            .all(|task| task.is_npy())
    );
}

#[test]
fn reserved_npy_phase_rejects_authored_tasks_and_missing_prerequisites() {
    for phase in [
        r#""$npy":{"tasks":[{"program":"/bin/true"}]}"#,
        r#""$npy":{}"#,
    ] {
        let source = format!(
            r#"{{
              "workflow_schema":3, "active_phases":[0],
              "threads":2,
              "phases":{{{phase}}}
            }}"#
        );
        let project = TestProject::new_raw(&source, &[]);
        assert!(matches!(
            ProjectSpecification::load(project.path()),
            Err(ConfigError::InvalidDocument { pointer, .. })
                if pointer.starts_with("/phases/$npy/")
        ));
    }
}

#[test]
fn study_threads_are_required_and_positive() {
    let missing = TestProject::new_raw(
        r#"{ "active_phases": [0],"workflow_schema":3,"phases":{"only":{"tasks":[{"simulation":"unit"}]}}}"#,
        &[("unit", "{}")],
    );
    assert!(matches!(
        ProjectSpecification::load(missing.path()),
        Err(ConfigError::InvalidDocument { reason, .. })
            if reason.contains("missing field `threads`")
    ));

    let zero = TestProject::new_raw(
        r#"{ "active_phases": [0],"workflow_schema":3,"threads":0,"phases":{"only":{"tasks":[{"simulation":"unit"}]}}}"#,
        &[("unit", "{}")],
    );
    assert!(matches!(
        ProjectSpecification::load(zero.path()),
        Err(ConfigError::InvalidDocument { pointer, .. }) if pointer == "/threads"
    ));
}

#[test]
fn compute_mode_is_required_and_controls_execution_unit_thread_declarations() {
    let missing = TestProject::write(
        r#"{"workflow_schema":3,"threads":2,"active_phases":[0],"phases":{"only":{"tasks":[{"simulation":"unit"}]}}}"#,
        &[("unit", "{}")],
    );
    assert!(matches!(
        ProjectSpecification::load(missing.path()),
        Err(ConfigError::InvalidDocument { reason, .. })
            if reason.contains("missing field `compute`")
    ));

    let missing_isolated_threads = TestProject::new_raw(
        r#"{"workflow_schema":3,"threads":2,"compute":{"mode":"isolated"},"active_phases":[0],"phases":{"only":{"tasks":[{"simulation":"unit"}]}}}"#,
        &[("unit", "{}")],
    );
    assert!(matches!(
        ProjectSpecification::load(missing_isolated_threads.path()),
        Err(ConfigError::InvalidDocument { pointer, reason, .. })
            if pointer == "/phases/only/tasks/0/resources"
                && reason.contains("isolated compute allocation requires")
    ));

    let isolated = TestProject::new_raw(
        r#"{"workflow_schema":3,"threads":4,"compute":{"mode":"isolated"},"active_phases":[0],"phases":{"only":{"tasks":[{"simulation":"unit","resources":{"threads":3}}]}}}"#,
        &[("unit", "{}")],
    );
    let specification = ProjectSpecification::load(isolated.path()).unwrap();
    assert_eq!(
        specification.manifest().compute_mode(),
        ComputeMode::Isolated
    );
    assert!(matches!(
        &specification.phases()[0].tasks()[0],
        ResolvedTask::ExecutionUnit {
            threads: Some(3),
            ..
        }
    ));
}

#[test]
fn workflow_configuration_schema_is_required_and_rejects_unknown_generations() {
    let missing = TestProject::new_raw(
        r#"{ "active_phases": [0],"threads":2,"phases":{"only":{"tasks":[{"simulation":"unit"}]}}}"#,
        &[("unit", "{}")],
    );
    assert!(matches!(
        ProjectSpecification::load(missing.path()),
        Err(ConfigError::InvalidDocument { reason, .. })
            if reason.contains("missing field `workflow_schema`")
    ));

    let future = TestProject::new_raw(
        r#"{ "active_phases": [0],"workflow_schema":4,"threads":2,"phases":{"only":{"tasks":[{"simulation":"unit"}]}}}"#,
        &[("unit", "{}")],
    );
    assert!(matches!(
        ProjectSpecification::load(future.path()),
        Err(ConfigError::InvalidDocument { pointer, reason, .. })
            if pointer == "/workflow_schema"
                && reason.contains("requires schema 3")
    ));
}

#[test]
fn state_schema_is_parsed_once_by_config_then_semantically_validated_by_state() {
    let project = TestProject::new(
        r#"{ "active_phases": [0],"phases":{"only":{"tasks":[{"simulation":"unit"}]}}}"#,
        &[("unit", "{}")],
    );
    let specification = ProjectSpecification::load(project.path()).unwrap();
    let document = &specification.state_schemas()["default"];
    let schema = schema_from_json_value(document.path(), document.json_value()).unwrap();

    assert_eq!(schema.field_schemas().len(), 2);
    assert_eq!(schema.template_path(), document.path());
}

#[test]
fn named_state_paths_are_resolved_once_and_selected_explicitly_by_execution_unit_tasks() {
    let project = TestProject::new(
        r#"{ "active_phases": [0],
          "paths": {
            "states": {
              "population": "wf_configs/population.json",
              "energy": "wf_configs/states/energy.json"
            }
          },
          "phases": {
            "only": {
              "tasks": [
                {"simulation":"unit", "state":"population"},
                {"simulation":"analysis", "state":"energy"}
              ]
            }
          }
        }"#,
        &[("unit", "{}"), ("analysis", "{}")],
    );
    fs::write(
        project.path().join("wf_configs/population.json"),
        r#"{"fields":[{"name":"population"}]}"#,
    )
    .unwrap();
    fs::write(
        project.path().join("wf_configs/states/energy.json"),
        r#"{"fields":[{"name":"energy"}]}"#,
    )
    .unwrap();

    let specification = ProjectSpecification::load(project.path()).unwrap();
    assert_eq!(specification.state_schemas().len(), 2);
    assert!(
        specification.state_schemas()["population"]
            .path()
            .ends_with("wf_configs/population.json")
    );
    assert!(
        specification.state_schemas()["energy"]
            .path()
            .ends_with("wf_configs/states/energy.json")
    );
    assert_eq!(
        execution_unit_state(&specification.phases()[0].tasks()[0]),
        "population"
    );
    assert_eq!(
        execution_unit_state(&specification.phases()[0].tasks()[1]),
        "energy"
    );

    let unknown = TestProject::new(
        r#"{ "active_phases": [0],
          "paths":{"states":{"known":"wf_configs/states/default.json"}},
          "phases":{"only":{"tasks":[{"simulation":"unit","state":"missing"}]}}
        }"#,
        &[("unit", "{}")],
    );
    assert!(matches!(
        ProjectSpecification::load(unknown.path()),
        Err(ConfigError::UnknownState { phase, execution_unit, state })
            if phase == "only" && execution_unit == "unit" && state == "missing"
    ));

    let missing_selector = TestProject::new_raw(
        r#"{ "active_phases": [0],
          "workflow_schema": 3,
          "threads": 2,
          "paths":{"states":{"known":"wf_configs/states/default.json"}},
          "phases":{"only":{"tasks":[{"simulation":"unit"}]}}
        }"#,
        &[("unit", "{}")],
    );
    let specification = ProjectSpecification::load(missing_selector.path()).unwrap();
    assert!(matches!(
        &specification.phases()[0].tasks()[0],
        ResolvedTask::ExecutionUnit { state: None, .. }
    ));
}

#[test]
fn correlated_cases_become_complete_typed_constant_values() {
    let project = TestProject::new(
        r#"{ "active_phases": [0],"phases":{"only":{"tasks":[{"simulation":"unit"}]}}}"#,
        &[(
            "unit",
            r#"{
              "shape": [64],
              "$cases": [
                {"temperature": 280.0, "step": 0.02},
                {"temperature": 300.0, "step": 0.01}
              ]
            }"#,
        )],
    );
    let specification = ProjectSpecification::load(project.path()).unwrap();
    #[derive(Deserialize)]
    struct Constants {
        shape: Vec<usize>,
        temperature: f64,
        step: f64,
    }
    let values = specification.phases()[0]
        .tasks()
        .iter()
        .map(execution_unit_task)
        .map(|parameters| parameters.decode::<Constants>().unwrap())
        .collect::<Vec<_>>();
    assert_eq!(values.len(), 2);
    assert_eq!(values[0].shape, [64]);
    assert_eq!((values[0].temperature, values[0].step), (280.0, 0.02));
    assert_eq!((values[1].temperature, values[1].step), (300.0, 0.01));
}

#[test]
fn project_documents_are_strict_and_workflow_owned_objects_reject_unknown_fields() {
    let duplicate = TestProject::write(
        r#"{ "workflow_schema":3,"threads":2,"compute":{"mode":"auto"},"active_phases": [0],"paths":{"states":{}},"phases":{"one":{"tasks":[],"tasks":[]}}}"#,
        &[],
    );
    assert!(matches!(
        ProjectSpecification::load(duplicate.path()),
        Err(ConfigError::DuplicateKey { key, .. }) if key == "tasks"
    ));

    let unknown = TestProject::new(
        r#"{ "active_phases": [0],"phases":{"one":{"tasks":[{"simulation":"x","mystery":true}]}}}"#,
        &[("x", "{}")],
    );
    assert!(matches!(
        ProjectSpecification::load(unknown.path()),
        Err(ConfigError::InvalidDocument { pointer, .. }) if pointer == "/phases/one"
    ));

    let removed_model_field = TestProject::new_raw(
        r#"{ "active_phases": [0],
          "workflow_schema": 3,
          "threads": 2,
          "paths":{"states":{"default":"wf_configs/states/default.json"}},
          "phases":{"one":{"tasks":[{"model":"x","state":"default"}]}}
        }"#,
        &[("x", "{}")],
    );
    assert!(matches!(
        ProjectSpecification::load(removed_model_field.path()),
        Err(ConfigError::InvalidDocument { reason, .. })
            if reason.contains("unknown field `model`")
    ));

    let invalid_persistence = TestProject::new(
        r#"{ "active_phases": [0],"persistence":{"chunk_target_mb":0},"phases":{"one":{"tasks":[{"simulation":"x"}]}}}"#,
        &[("x", "{}")],
    );
    assert!(matches!(
        ProjectSpecification::load(invalid_persistence.path()),
        Err(ConfigError::InvalidDocument { pointer, .. }) if pointer == "/"
    ));

    let legacy_chunk_bytes = TestProject::new(
        r#"{ "active_phases": [0],"persistence":{"chunk_target_bytes":1048576},"phases":{"one":{"tasks":[{"simulation":"x"}]}}}"#,
        &[("x", "{}")],
    );
    assert!(matches!(
        ProjectSpecification::load(legacy_chunk_bytes.path()),
        Err(ConfigError::InvalidDocument { .. })
    ));

    let legacy_queue_bytes = TestProject::new(
        r#"{ "active_phases": [0],"persistence":{"queue_capacity_bytes":1048576},"phases":{"one":{"tasks":[{"simulation":"x"}]}}}"#,
        &[("x", "{}")],
    );
    assert!(matches!(
        ProjectSpecification::load(legacy_queue_bytes.path()),
        Err(ConfigError::InvalidDocument { .. })
    ));

    let overflowing_chunk_mb = TestProject::new(
        r#"{ "active_phases": [0],"persistence":{"chunk_target_mb":18446744073709551615},"phases":{"one":{"tasks":[{"simulation":"x"}]}}}"#,
        &[("x", "{}")],
    );
    assert!(matches!(
        ProjectSpecification::load(overflowing_chunk_mb.path()),
        Err(ConfigError::InvalidDocument { pointer, .. })
            if pointer == "/persistence/chunk_target_mb"
    ));

    let duplicate_parameters = TestProject::new(
        r#"{ "active_phases": [0],"phases":{"one":{"tasks":[{"simulation":"x"}]}}}"#,
        &[("x", r#"{"value":1,"value":2}"#)],
    );
    assert!(matches!(
        ProjectSpecification::load(duplicate_parameters.path()),
        Err(ConfigError::DuplicateKey { key, .. }) if key == "value"
    ));
}

#[test]
fn workflow_project_root_requires_reserved_wf_configs_documents() {
    let legacy_layout = TestProject::new(
        r#"{ "active_phases": [0],"phases":{"only":{"tasks":[{"simulation":"unit"}]}}}"#,
        &[("unit", "{}")],
    );
    fs::rename(
        legacy_layout.path().join("wf_configs"),
        legacy_layout.path().join("config"),
    )
    .unwrap();
    assert!(matches!(
        ProjectSpecification::load(legacy_layout.path()),
        Err(ConfigError::Read { path, .. }) if path.ends_with("wf_configs")
    ));

    let missing_study = TestProject::new(
        r#"{ "active_phases": [0],"phases":{"only":{"tasks":[{"simulation":"unit"}]}}}"#,
        &[("unit", "{}")],
    );
    fs::rename(
        missing_study.path().join("wf_configs/study.json"),
        missing_study.path().join("study.json"),
    )
    .unwrap();
    assert!(matches!(
        ProjectSpecification::load(missing_study.path()),
        Err(ConfigError::Read { path, .. }) if path.ends_with("wf_configs/study.json")
    ));

    let missing_parameters = TestProject::new(
        r#"{ "active_phases": [0],"phases":{"only":{"tasks":[{"simulation":"unit"}]}}}"#,
        &[("unit", "{}")],
    );
    fs::remove_file(missing_parameters.path().join("wf_configs/parameters.json")).unwrap();
    assert!(matches!(
        ProjectSpecification::load(missing_parameters.path()),
        Err(ConfigError::Read { path, .. }) if path.ends_with("wf_configs/parameters.json")
    ));
}

#[test]
fn state_documents_may_be_anywhere_beneath_wf_configs_but_not_outside_it() {
    let project = TestProject::new_raw(
        r#"{ "active_phases": [0],
          "workflow_schema": 3,
          "threads": 2,
          "paths":{"states":{"outside":"state.json"}},
          "phases":{"only":{"tasks":[{"simulation":"unit","state":"outside"}]}}
        }"#,
        &[("unit", "{}")],
    );
    fs::write(
        project.path().join("state.json"),
        r#"{"fields":[{"name":"population"}]}"#,
    )
    .unwrap();
    assert!(matches!(
        ProjectSpecification::load(project.path()),
        Err(ConfigError::PathOutsideConfig { path, config_root })
            if path.ends_with("state.json") && config_root.ends_with("wf_configs")
    ));

    let absolute = TestProject::new(
        r#"{ "active_phases": [0],"phases":{"only":{"tasks":[{"simulation":"unit"}]}}}"#,
        &[("unit", "{}")],
    );
    let manifest_path = absolute.path().join("wf_configs/study.json");
    let mut manifest: serde_json::Value =
        serde_json::from_slice(&fs::read(&manifest_path).unwrap()).unwrap();
    manifest["paths"]["states"]["default"] = absolute
        .path()
        .join("wf_configs/states/default.json")
        .to_string_lossy()
        .into_owned()
        .into();
    fs::write(manifest_path, serde_json::to_vec_pretty(&manifest).unwrap()).unwrap();
    assert!(matches!(
        ProjectSpecification::load(absolute.path()),
        Err(ConfigError::InvalidDocument { pointer, reason, .. })
            if pointer == "/paths/states/default" && reason.contains("project root")
    ));
}

#[test]
fn removed_per_task_input_paths_are_rejected() {
    let project = TestProject::new(
        r#"{ "active_phases": [0],"phases":{"one":{"tasks":[{"simulation":"x","input":"inputs/x.json"}]}}}"#,
        &[("x", "{}")],
    );
    assert!(matches!(
        ProjectSpecification::load(project.path()),
        Err(ConfigError::InvalidDocument { .. })
    ));
}

#[test]
fn every_execution_unit_key_requires_its_canonical_parameter_section() {
    let project = TestProject::new(
        r#"{ "active_phases": [0],"phases":{"one":{"tasks":[{"simulation":"missing"}]}}}"#,
        &[("another_unit", "{}")],
    );
    assert!(matches!(
        ProjectSpecification::load(project.path()),
        Err(ConfigError::InvalidDocument { pointer, reason, .. })
            if pointer == "/missing" && reason.contains("no parameter section")
    ));
}

#[test]
fn dependency_and_selection_grammar_fail_before_a_specification_is_published() {
    let missing = TestProject::new(
        r#"{ "active_phases": [0],"phases":{"one":{"after":["absent"],"tasks":[{"simulation":"x"}]}}}"#,
        &[("x", "{}")],
    );
    assert!(matches!(
        ProjectSpecification::load(missing.path()),
        Err(ConfigError::UnknownDependency { .. })
    ));

    let cycle = TestProject::new(
        r#"{ "active_phases": [0,1],
          "phases": {
            "one": {"after":["two"],"tasks":[{"simulation":"x"}]},
            "two": {"after":["one"],"tasks":[{"simulation":"x"}]}
          }
        }"#,
        &[("x", "{}")],
    );
    assert!(matches!(
        ProjectSpecification::load(cycle.path()),
        Err(ConfigError::InvalidDocument { .. })
    ));

    let mixed = TestProject::new(
        r#"{ "active_phases": [0],"phases":{"one":{"tasks":[{"simulation":"x"}]}}}"#,
        &[(
            "x",
            r#"{"choice":{"$sweep":[1,2]},"$cases":[{"value":1},{"value":2}]}"#,
        )],
    );
    assert!(matches!(
        ProjectSpecification::load(mixed.path()),
        Err(ConfigError::InvalidDocument { .. })
    ));
}

#[test]
fn typed_decode_errors_retain_execution_unit_source_and_combination() {
    let project = TestProject::new(
        r#"{ "active_phases": [0],"phases":{"one":{"tasks":[{"simulation":"unit"}]}}}"#,
        &[("unit", r#"{"steps":"wrong"}"#)],
    );
    let specification = ProjectSpecification::load(project.path()).unwrap();
    #[derive(Deserialize)]
    struct Constants {
        #[allow(dead_code)]
        steps: u64,
    }
    assert!(matches!(
        execution_unit_task(&specification.phases()[0].tasks()[0]).decode::<Constants>(),
        Err(ConfigError::DecodeExecutionUnitConstants {
            execution_unit,
            ordinal: 0,
            ..
        }) if execution_unit == "unit"
    ));
}

#[test]
fn central_config_captures_all_project_parameters_in_one_namespace() {
    let project = TestProject::new(
        r#"{ "active_phases": [0],"phases":{"only":{"tasks":[{"simulation":"unit"}]}}}"#,
        &[
            ("unit", r#"{"steps":1}"#),
            ("plot", r#"{"title":"Captured configuration","dpi":160}"#),
        ],
    );

    let specification = ProjectSpecification::load(project.path()).unwrap();
    let snapshot: serde_json::Value =
        serde_json::from_slice(specification.phases()[0].tasks()[0].snapshot().bytes()).unwrap();
    assert_eq!(
        snapshot["study"]["phases"]["only"]["tasks"][0]["simulation"],
        "unit"
    );
    assert_eq!(
        snapshot["config"]["states/default.json"]["fields"][0]["name"],
        "population"
    );
    assert_eq!(
        snapshot["config"]["parameters.json"]["plot"]["title"],
        "Captured configuration"
    );
}

#[test]
fn invalid_unreferenced_json_is_rejected_because_config_manages_all_documents() {
    let project = TestProject::new(
        r#"{ "active_phases": [0],"phases":{"only":{"tasks":[{"simulation":"unit"}]}}}"#,
        &[("unit", "{}")],
    );
    fs::write(
        project.path().join("wf_configs/unreferenced.json"),
        r#"{"duplicate":1,"duplicate":2}"#,
    )
    .unwrap();
    assert!(matches!(
        ProjectSpecification::load(project.path()),
        Err(ConfigError::DuplicateKey { key, .. }) if key == "duplicate"
    ));
}

#[test]
fn diagnostics_escape_authored_json_pointer_keys() {
    let phase = TestProject::new(
        r#"{ "active_phases": [0],"phases":{"bad/name~":{"tasks":[]}}}"#,
        &[],
    );
    assert!(matches!(
        ProjectSpecification::load(phase.path()),
        Err(ConfigError::InvalidDocument { pointer, .. })
            if pointer == "/phases/bad~1name~0/tasks"
    ));

    let parameters = TestProject::new(
        r#"{ "active_phases": [0],"phases":{"only":{"tasks":[{"simulation":"a/b~c"}]}}}"#,
        &[("different", "{}")],
    );
    assert!(matches!(
        ProjectSpecification::load(parameters.path()),
        Err(ConfigError::InvalidDocument { pointer, .. }) if pointer == "/a~1b~0c"
    ));
}

#[test]
fn empty_and_overlapping_expansion_markers_are_rejected() {
    for source in [
        r#"{"choice":{"$sweep":[]}}"#,
        r#"{"$cases":[]}"#,
        r#"{"$cases":[{"x":1},{"y":2}]}"#,
        r#"{"$unknown":[1,2]}"#,
    ] {
        let project = TestProject::new(
            r#"{ "active_phases": [0],"phases":{"only":{"tasks":[{"simulation":"unit"}]}}}"#,
            &[("unit", source)],
        );
        assert!(matches!(
            ProjectSpecification::load(project.path()),
            Err(ConfigError::InvalidDocument { .. })
        ));
    }
}

#[test]
fn correlated_case_paths_preserve_literal_key_segments() {
    for source in [
        r#"{"$cases":[{"a/b":1},{"a":{"b":2}}]}"#,
        r#"{"$cases":[{"":{"a":1}},{"a":2}]}"#,
        r#"{"$cases":[{"a~1b":1},{"a/b":2}]}"#,
    ] {
        let project = TestProject::new(
            r#"{"phases":{"only":{"tasks":[{"simulation":"unit"}]}}}"#,
            &[("unit", source)],
        );
        assert!(matches!(
            ProjectSpecification::load(project.path()),
            Err(ConfigError::InvalidDocument { reason, .. })
                if reason.contains("same flattened field set")
        ));
    }
    let project = TestProject::new(
        r#"{"phases":{"only":{"tasks":[{"simulation":"unit"}]}}}"#,
        &[("unit", r#"{"$cases":[{"a/b":{"~":1}},{"a/b":{"~":2}}]}"#)],
    );
    assert_eq!(
        ProjectSpecification::load(project.path()).unwrap().phases()[0]
            .tasks()
            .len(),
        2
    );
}

#[test]
fn reused_local_expansions_preserve_order_ordinals_and_global_correlation() {
    let project = TestProject::new(
        r#"{"phases":{"first":{"tasks":[{"simulation":"unit"}]},"second":{"after":["first"],"tasks":[{"simulation":"unit"}]}}}"#,
        &[
            ("global", r#"{"$sweep":[10,20]}"#),
            ("unit", r#"{"local":{"$sweep":[1,2]}}"#),
        ],
    );
    let specification = ProjectSpecification::load(project.path()).unwrap();
    for phase in specification.phases() {
        let observed = phase
            .tasks()
            .iter()
            .map(|task| {
                let parameters = execution_unit_task(task);
                (
                    task.configuration(),
                    parameters.ordinal(),
                    parameters.resolved_value()["local"].as_u64().unwrap(),
                )
            })
            .collect::<Vec<_>>();
        assert_eq!(observed, [(0, 0, 1), (0, 1, 2), (1, 0, 1), (1, 1, 2)]);
        for task in phase.tasks() {
            let stored: serde_json::Value =
                serde_json::from_slice(task.snapshot().bytes()).unwrap();
            let parameters = &stored["config"]["parameters.json"];
            assert_eq!(
                parameters["unit"],
                execution_unit_task(task).resolved_value().clone()
            );
            assert_eq!(parameters["global"], [10, 20][task.configuration()]);
        }
    }
}

#[cfg(unix)]
#[test]
fn json_file_symlinks_preserve_authored_keys_and_enforce_containment() {
    use std::os::unix::fs::symlink;

    let contained = TestProject::new(
        r#"{ "active_phases": [0],
          "paths":{"states":{"alias":"wf_configs/alias.json"}},
          "phases":{"only":{"tasks":[{"simulation":"unit","state":"alias"}]}}
        }"#,
        &[("unit", "{}")],
    );
    symlink(
        "states/default.json",
        contained.path().join("wf_configs/alias.json"),
    )
    .unwrap();
    let specification = ProjectSpecification::load(contained.path()).unwrap();
    let snapshot: serde_json::Value =
        serde_json::from_slice(specification.phases()[0].tasks()[0].snapshot().bytes()).unwrap();
    assert_eq!(
        snapshot["config"]["alias.json"],
        snapshot["config"]["states/default.json"]
    );
    assert!(
        specification.state_schemas()["alias"]
            .path()
            .ends_with("wf_configs/states/default.json")
    );

    let escaping = TestProject::new(
        r#"{ "active_phases": [0],"phases":{"only":{"tasks":[{"program":"missing"}]}}}"#,
        &[],
    );
    fs::write(escaping.path().join("outside.json"), "{}").unwrap();
    symlink(
        "../outside.json",
        escaping.path().join("wf_configs/escape.json"),
    )
    .unwrap();
    assert!(matches!(
        ProjectSpecification::load(escaping.path()),
        Err(ConfigError::PathOutsideConfig { .. })
    ));
}

#[cfg(unix)]
#[test]
fn non_utf8_config_document_paths_are_rejected_without_lossy_snapshot_keys() {
    use std::os::unix::ffi::OsStringExt as _;

    let project = TestProject::new(
        r#"{ "active_phases": [0],"phases":{"only":{"tasks":[{"program":"missing"}]}}}"#,
        &[],
    );
    let name = std::ffi::OsString::from_vec(b"invalid-\xff.json".to_vec());
    fs::write(project.path().join("wf_configs").join(name), "{}").unwrap();
    assert!(matches!(
        ProjectSpecification::load(project.path()),
        Err(ConfigError::NonUtf8Path { context, .. }) if context == "configuration document"
    ));
}

#[cfg(unix)]
#[test]
fn non_utf8_project_roots_are_rejected_before_json_provenance_is_built() {
    use std::os::unix::ffi::{OsStrExt as _, OsStringExt as _};

    let mut project = TestProject::new(
        r#"{ "active_phases": [0],"phases":{"only":{"tasks":[{"program":"missing"}]}}}"#,
        &[],
    );
    let mut renamed = project.path().as_os_str().as_bytes().to_vec();
    renamed.extend_from_slice(b"-\xff");
    let renamed = PathBuf::from(std::ffi::OsString::from_vec(renamed));
    fs::rename(project.path(), &renamed).unwrap();
    project.0 = renamed;

    assert!(matches!(
        ProjectSpecification::load(project.path()),
        Err(ConfigError::NonUtf8Path { context, .. }) if context == "project root"
    ));
}

#[cfg(unix)]
#[test]
fn program_resolution_rejects_a_regular_file_without_execute_permission() {
    use std::os::unix::fs::PermissionsExt as _;

    let project = TestProject::new(
        r#"{ "active_phases": [0],"phases":{"only":{"tasks":[{"program":"scripts/analyze"}]}}}"#,
        &[],
    );
    fs::create_dir_all(project.path().join("scripts")).unwrap();
    let program = project.path().join("scripts/analyze");
    fs::write(&program, "#!/bin/sh\n").unwrap();
    fs::set_permissions(&program, fs::Permissions::from_mode(0o644)).unwrap();

    assert!(matches!(
        ProjectSpecification::load(project.path()),
        Err(ConfigError::InvalidProgram { path, reason })
            if path == Path::new("scripts/analyze") && reason.contains("executable")
    ));
}

#[cfg(unix)]
#[test]
fn program_seed_requests_require_the_master_seed_and_are_retained_semantically() {
    let project = TestProject::new_raw(
        r#"{ "active_phases": [0],
          "workflow_schema": 3,
          "threads": 2,
          "seed": 42,
          "phases":{"only":{"tasks":[{
            "program":"/bin/true",
            "seed":{"purpose":"target-initial-conditions"}
          }]}}
        }"#,
        &[],
    );
    let specification = ProjectSpecification::load(project.path()).unwrap();
    assert_eq!(
        program_task(&specification.phases()[0].tasks()[0]).seed_purpose(),
        Some("target-initial-conditions")
    );

    let missing_master = TestProject::new_raw(
        r#"{ "active_phases": [0],
          "workflow_schema": 3,
          "threads": 2,
          "phases":{"only":{"tasks":[{
            "program":"/bin/true",
            "seed":{"purpose":"target-initial-conditions"}
          }]}}
        }"#,
        &[],
    );
    assert!(matches!(
        ProjectSpecification::load(missing_master.path()),
        Err(ConfigError::InvalidDocument { pointer, reason, .. })
            if pointer == "/phases/only/tasks/0/seed"
                && reason.contains("top-level `seed`")
    ));

    let invalid_purpose = TestProject::new_raw(
        r#"{ "active_phases": [0],
          "workflow_schema": 3,
          "threads": 2,
          "seed": 42,
          "phases":{"only":{"tasks":[{
            "program":"/bin/true",
            "seed":{"purpose":" "}
          }]}}
        }"#,
        &[],
    );
    assert!(matches!(
        ProjectSpecification::load(invalid_purpose.path()),
        Err(ConfigError::InvalidDocument { pointer, .. })
            if pointer == "/phases/only/tasks/0/seed/purpose"
    ));
}

#[cfg(unix)]
#[test]
fn external_thread_requests_are_validated_and_retained() {
    let project = TestProject::new_raw(
        r#"{ "active_phases": [0],
          "workflow_schema": 3,
          "threads": 4,
          "phases":{"only":{"tasks":[
            {"program":"/bin/true"},
            {"program":"/bin/true","resources":{"threads":3}}
          ]}}
        }"#,
        &[],
    );
    let specification = ProjectSpecification::load(project.path()).unwrap();
    let tasks = specification.phases()[0].tasks();
    assert_eq!(program_task(&tasks[0]).threads(), 1);
    assert_eq!(program_task(&tasks[1]).threads(), 3);

    for (resources, expected_pointer) in [
        (r#"{"threads":0}"#, "/phases/only"),
        (r#"{"threads":3}"#, "/phases/only/tasks/0/resources/threads"),
    ] {
        let source = format!(
            r#"{{
              "workflow_schema": 3,
              "threads": 2,
              "active_phases": [0],
              "phases":{{"only":{{"tasks":[{{
                "program":"/bin/true","resources":{resources}
              }}]}}}}
            }}"#
        );
        let invalid = TestProject::new_raw(&source, &[]);
        assert!(matches!(
            ProjectSpecification::load(invalid.path()),
            Err(ConfigError::InvalidDocument { pointer, .. }) if pointer == expected_pointer
        ));
    }

    let execution_unit = TestProject::new_raw(
        r#"{ "active_phases": [0],
          "workflow_schema": 3,
          "threads": 2,
          "phases":{"only":{"tasks":[{
            "simulation":"unit","resources":{"threads":1}
          }]}}
        }"#,
        &[("unit", "{}")],
    );
    // Only Study has the registration needed to distinguish a fixed native
    // backend from a resizable pool. Config must preserve this request.
    let parsed = ProjectSpecification::load(execution_unit.path()).unwrap();
    assert!(matches!(
        parsed.phases()[0].tasks(),
        [ResolvedTask::ExecutionUnit {
            threads: Some(1),
            ..
        }]
    ));
}

#[cfg(unix)]
#[test]
fn nested_python_task_resolves_its_mamba_environment_during_loading() {
    use std::os::unix::fs::PermissionsExt as _;

    let project = TestProject::new(
        r#"{ "active_phases": [0],
          "phases": {
            "analyze": {
              "tasks": [{
                "python": {
                  "script": "scripts/analyze.py",
                  "environment": {
                    "manager": "mamba",
                    "name": "DSES",
                    "executable": "tools/mamba"
                  },
                  "args": ["--publication"]
                },
                "timeout_ms": 9000
              }]
            }
          }
        }"#,
        &[],
    );
    fs::create_dir_all(project.path().join("scripts")).unwrap();
    fs::create_dir_all(project.path().join("tools")).unwrap();
    let script = project.path().join("scripts/analyze.py");
    fs::write(&script, "print('analysis')\n").unwrap();
    let manager = project.path().join("tools/mamba");
    fs::write(&manager, "#!/bin/sh\n").unwrap();
    fs::set_permissions(&manager, fs::Permissions::from_mode(0o755)).unwrap();

    let specification = ProjectSpecification::load(project.path()).unwrap();
    let program = program_task(&specification.phases()[0].tasks()[0]);
    let script = fs::canonicalize(script).unwrap();
    assert_eq!(program.program(), fs::canonicalize(manager).unwrap());
    assert_eq!(program.kind_name(), "python");
    assert_eq!(program.subject(), "analyze.py");
    assert_eq!(program.python_script(), Some(script.as_path()));
    assert_eq!(program.python_environment_manager(), Some("mamba"));
    assert_eq!(program.timeout(), Some(Duration::from_millis(9000)));
    assert_eq!(
        program
            .args()
            .iter()
            .map(|argument| argument.to_str().unwrap())
            .collect::<Vec<_>>(),
        [
            "run",
            "-n",
            "DSES",
            "python",
            script.to_str().unwrap(),
            "--publication"
        ]
    );
}

#[cfg(unix)]
#[test]
fn every_supported_explicit_python_environment_is_lowered_during_loading() {
    use std::os::unix::fs::PermissionsExt as _;

    let project = TestProject::new(
        r#"{ "active_phases": [0],
          "phases":{"analyze":{"tasks":[
            {"python":{"script":"scripts/analyze.py","environment":{"manager":"venv","path":"env"}}},
            {"python":{"script":"scripts/analyze.py","environment":{"manager":"conda","name":"DSES","executable":"tools/conda"}}},
            {"python":{"script":"scripts/analyze.py","environment":{"manager":"uv","project":"uv-project","executable":"tools/uv"}}},
            {"python":{"script":"scripts/analyze.py","environment":{"manager":"poetry","project":"poetry-project","executable":"tools/poetry"}}}
          ]}}
        }"#,
        &[],
    );
    for directory in [
        "scripts",
        "env/bin",
        "tools",
        "uv-project",
        "poetry-project",
    ] {
        fs::create_dir_all(project.path().join(directory)).unwrap();
    }
    fs::write(project.path().join("scripts/analyze.py"), "print('ok')\n").unwrap();
    for executable in ["env/bin/python", "tools/conda", "tools/uv", "tools/poetry"] {
        let path = project.path().join(executable);
        fs::write(&path, "#!/bin/sh\n").unwrap();
        fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
    }

    let specification = ProjectSpecification::load(project.path()).unwrap();
    let programs = specification.phases()[0]
        .tasks()
        .iter()
        .map(program_task)
        .collect::<Vec<_>>();
    assert_eq!(
        programs
            .iter()
            .map(|program| program.python_environment_manager().unwrap())
            .collect::<Vec<_>>(),
        ["venv", "conda", "uv", "poetry"]
    );
    assert_eq!(programs[1].args()[0..4], ["run", "-n", "DSES", "python"]);
    assert_eq!(programs[2].args()[0], "run");
    assert_eq!(programs[2].args()[1], "--project");
    assert_eq!(programs[3].args()[0], "--directory");
    assert_eq!(programs[3].args()[2], "run");
}

#[test]
fn active_phase_indices_default_to_all_phases_and_remain_bounded() {
    let project = TestProject::new_raw(
        r#"{"workflow_schema":3,"threads":2,"phases":{"prepare":{"tasks":[{"simulation":"unit"}]},"simulate":{"after":["prepare"],"tasks":[{"simulation":"unit"}]}}}"#,
        &[("unit", "{}")],
    );
    let specification = ProjectSpecification::load(project.path()).unwrap();
    assert_eq!(specification.manifest().active_phases(), [0, 1]);

    for (selection, reason) in [
        ("\"active_phases\":[0,0],", "distinct"),
        ("\"active_phases\":[1],", "phase count"),
        ("\"active_phases\":[-1],", "invalid"),
        ("\"active_phases\":[\"simulate\"],", "invalid"),
    ] {
        let source = format!(
            r#"{{"workflow_schema":3,"threads":2,{selection}"phases":{{"simulate":{{"tasks":[{{"simulation":"unit"}}]}}}}}}"#
        );
        let project = TestProject::new_raw(&source, &[("unit", "{}")]);
        let error = ProjectSpecification::load(project.path())
            .unwrap_err()
            .to_string();
        assert!(error.contains(reason), "{error}");
    }
}

#[test]
fn active_is_an_optional_execution_unit_only_switch() {
    let project = TestProject::new_raw(
        r#"{"workflow_schema":3,"threads":2,"phases":{"simulate":{"tasks":[{"simulation":"unit","active":false},{"simulation":"unit"}]}}}"#,
        &[("unit", "{}")],
    );
    let specification = ProjectSpecification::load(project.path()).unwrap();
    assert!(matches!(
        &specification.phases()[0].tasks(),
        [
            ResolvedTask::ExecutionUnit { active: false, .. },
            ResolvedTask::ExecutionUnit { active: true, .. }
        ]
    ));

    for declaration in [
        r#"{"program":"/bin/true","active":false}"#,
        r#"{"python":{"script":"scripts/analyze.py","environment":{"manager":"venv","path":"env"}},"active":false}"#,
    ] {
        let source = format!(
            r#"{{"workflow_schema":3,"threads":2,"phases":{{"simulate":{{"tasks":[{declaration}]}}}}}}"#
        );
        let project = TestProject::new_raw(&source, &[]);
        let error = ProjectSpecification::load(project.path())
            .unwrap_err()
            .to_string();
        assert!(error.contains("choose exactly one simulation"), "{error}");
    }
}

#[test]
fn reserved_npy_stream_exclusions_are_lowered_without_shell_interpretation() {
    let project = TestProject::new(
        r#"{"phases":{"simulate":{"tasks":[{"simulation":"unit"}]},"$npy":{"after":["simulate"],"exclude_streams":["checkpoint","--literal"]}}}"#,
        &[("unit", "{}")],
    );
    let specification = ProjectSpecification::load(project.path()).unwrap();
    let task = program_task(&specification.phases()[1].tasks()[0]);
    let args = task
        .args()
        .iter()
        .map(|arg| arg.to_str().unwrap())
        .collect::<Vec<_>>();
    assert_eq!(
        args,
        [
            "-m",
            "scientific_workflow.npy",
            "--workflow-dependencies",
            "--worker-mode=auto",
            "--exclude-stream=checkpoint",
            "--exclude-stream=--literal"
        ]
    );
}

#[test]
fn stream_exclusions_require_a_valid_list_on_the_reserved_npy_phase() {
    for exclusions in [
        serde_json::json!([""]),
        serde_json::json!([" checkpoint"]),
        serde_json::json!(["checkpoint", "checkpoint"]),
        serde_json::json!([1]),
        serde_json::Value::Null,
        serde_json::json!("checkpoint"),
    ] {
        let study = serde_json::json!({"phases":{
            "simulate":{"tasks":[{"simulation":"unit"}]},
            "$npy":{"after":["simulate"],"exclude_streams":exclusions}
        }});
        let project = TestProject::new(&study.to_string(), &[("unit", "{}")]);
        assert!(ProjectSpecification::load(project.path()).is_err());
    }
    let project = TestProject::new(
        r#"{"phases":{"simulate":{"tasks":[{"simulation":"unit"}],"exclude_streams":[]}}}"#,
        &[("unit", "{}")],
    );
    assert!(ProjectSpecification::load(project.path()).is_err());
}
