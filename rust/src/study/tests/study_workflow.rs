use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use super::{StudyError, StudyPlan};
use crate::runtime::runtime_workflow_tests::execute;
use scientific_workflow::prelude::*;
use scientific_workflow::runtime::TaskRunKind;
use scientific_workflow::state::StateSchemaProvider;
use serde::Deserialize;

static TEMP_SEQUENCE: AtomicU64 = AtomicU64::new(0);

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CounterConstants {
    initial: u64,
    steps: u64,
}

struct CounterUnit {
    state: SystemState,
    steps: u64,
}

struct NativeCounterUnit(CounterUnit);

#[scientific_workflow::execution_unit("native-counter")]
impl ExecutionUnit for NativeCounterUnit {
    type Constants = CounterConstants;
    const COMPUTE: ComputeRequirement = ComputeRequirement::BackendManagedNativeCpu;
    fn standard_state_schema() -> Option<StateSchemaProvider> {
        CounterUnit::standard_state_schema()
    }
    fn initialize(
        constants: Self::Constants,
        schema: &SystemStateSchema,
        context: &InitializationContext,
    ) -> UnitResult<Self> {
        Ok(Self(CounterUnit::initialize(constants, schema, context)?))
    }
    fn member_count(&self) -> usize {
        self.0.member_count()
    }
    fn member(&self, index: usize) -> Option<MemberView<'_>> {
        self.0.member(index)
    }
    fn step(&mut self) -> UnitResult {
        self.0.step()
    }
}

#[derive(Deserialize)]
struct EnergyConstants {
    initial: f64,
}

struct EnergyUnit {
    state: SystemState,
}

struct ConflictingProviderUnit {
    state: SystemState,
}

#[scientific_workflow::execution_unit("conflicting-provider")]
impl ExecutionUnit for ConflictingProviderUnit {
    type Constants = CounterConstants;

    fn standard_state_schema() -> Option<StateSchemaProvider> {
        Some(StateSchemaProvider::new(
            "test.counter-state.v1",
            br#"{"fields":[{"name":"different"}]}"#,
        ))
    }

    fn initialize(
        _constants: Self::Constants,
        schema: &SystemStateSchema,
        _context: &InitializationContext,
    ) -> UnitResult<Self> {
        Ok(Self {
            state: schema.create_empty_state(StateTime::from_iteration(0)),
        })
    }

    fn member_count(&self) -> usize {
        1
    }

    fn member(&self, index: usize) -> Option<MemberView<'_>> {
        (index == 0).then(|| {
            MemberView::new(
                "conflicting-provider",
                &self.state,
                Some(MemberCompletion::without_reason()),
                Some(0),
            )
        })
    }

    fn step(&mut self) -> UnitResult {
        Ok(())
    }
}

#[scientific_workflow::execution_unit("energy")]
impl ExecutionUnit for EnergyUnit {
    const THREAD_COUNT_INVARIANT: bool = true;

    type Constants = EnergyConstants;

    fn initialize(
        constants: Self::Constants,
        schema: &SystemStateSchema,
        _context: &InitializationContext,
    ) -> UnitResult<Self> {
        let mut state = schema.create_empty_state(StateTime::from_iteration(0));
        state.initialize_payload("energy", constants.initial)?;
        Ok(Self { state })
    }

    fn member_count(&self) -> usize {
        1
    }

    fn member(&self, index: usize) -> Option<MemberView<'_>> {
        (index == 0).then(|| {
            MemberView::new(
                "energy",
                &self.state,
                (self.state.time().iteration() == 1).then_some(MemberCompletion::without_reason()),
                Some(1),
            )
        })
    }

    fn step(&mut self) -> UnitResult {
        *self.state.payload_mut::<f64>("energy")? *= 0.5;
        self.state.advance_time(None)?;
        Ok(())
    }
}

#[scientific_workflow::execution_unit("counter")]
impl ExecutionUnit for CounterUnit {
    const THREAD_COUNT_INVARIANT: bool = true;

    type Constants = CounterConstants;

    fn standard_state_schema() -> Option<StateSchemaProvider> {
        Some(StateSchemaProvider::new(
            "test.counter-state.v1",
            br#"{"fields":[{"name":"count"}]}"#,
        ))
    }

    fn preflight(
        constants: &Self::Constants,
        _schema: &SystemStateSchema,
    ) -> UnitResult<ObservationPlan> {
        if constants.initial == u64::MAX {
            return Err("counter initial value is reserved".into());
        }
        Ok(ObservationPlan::all_fields())
    }

    fn initialize(
        constants: Self::Constants,
        schema: &SystemStateSchema,
        _context: &InitializationContext,
    ) -> UnitResult<Self> {
        let mut state = schema.create_empty_state(StateTime::from_iteration(0));
        state.initialize_payload("count", constants.initial)?;
        Ok(Self {
            state,
            steps: constants.steps,
        })
    }

    fn member_count(&self) -> usize {
        1
    }

    fn member(&self, index: usize) -> Option<MemberView<'_>> {
        (index == 0).then(|| {
            MemberView::new(
                "counter",
                &self.state,
                (self.state.time().iteration() == self.steps)
                    .then_some(MemberCompletion::without_reason()),
                Some(self.steps),
            )
        })
    }

    fn step(&mut self) -> UnitResult {
        *self.state.payload_mut::<u64>("count")? += 1;
        self.state.advance_time(None)?;
        Ok(())
    }
}

struct Project(PathBuf);

impl Project {
    fn new(study: &str, parameters: &str) -> Self {
        let mut study: serde_json::Value = serde_json::from_str(study).unwrap();
        let root = study.as_object_mut().unwrap();
        root.entry("workflow_schema").or_insert(2.into());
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
                        if task.get("execution_unit").is_some() && task.get("state").is_none() {
                            task.as_object_mut()
                                .unwrap()
                                .insert("state".to_owned(), "default".into());
                        }
                    }
                }
            }
        }
        let sequence = TEMP_SEQUENCE.fetch_add(1, Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!(
            "scientific-workflow-study-{}-{sequence}",
            std::process::id()
        ));
        fs::create_dir_all(root.join("wf_configs/states")).unwrap();
        crate::test_support::write_fixture(
            root.join("wf_configs/study.json"),
            serde_json::to_vec_pretty(&study).unwrap(),
        )
        .unwrap();
        fs::write(
            root.join("wf_configs/states/default.json"),
            r#"{"fields":[{"name":"count"}]}"#,
        )
        .unwrap();
        fs::write(
            root.join("wf_configs/parameters.json"),
            format!(r#"{{"counter":{parameters}}}"#),
        )
        .unwrap();
        Self(root)
    }

    fn new_raw(study: &str, parameters: &str) -> Self {
        let mut study: serde_json::Value = serde_json::from_str(study).unwrap();
        study
            .as_object_mut()
            .unwrap()
            .entry("compute")
            .or_insert_with(|| serde_json::json!({"mode": "auto"}));
        let sequence = TEMP_SEQUENCE.fetch_add(1, Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!(
            "scientific-workflow-study-{}-{sequence}",
            std::process::id()
        ));
        fs::create_dir_all(root.join("wf_configs")).unwrap();
        crate::test_support::write_fixture(
            root.join("wf_configs/study.json"),
            serde_json::to_vec_pretty(&study).unwrap(),
        )
        .unwrap();
        fs::write(root.join("wf_configs/parameters.json"), parameters).unwrap();
        Self(root)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

const STUDY: &str = r#"
{ "active_phases": [0,1],
  "persistence": {
    "chunk_target_mb": 1,
    "queue_capacity_mb": 2
  },
  "phases": {
    "measure": {
      "after": ["simulate"],
      "tasks": [{"execution_unit":"counter"}]
    },
    "simulate": {
      "tasks": [{
        "execution_unit":"counter"
      }],
      "max_concurrency": 2
    }
  }
}
"#;

#[test]
fn study_and_its_error_are_send_and_sync() {
    fn assert_send_sync<T: Send + Sync>() {}

    assert_send_sync::<StudyPlan>();
    assert_send_sync::<StudyError>();
}

#[test]
fn study_binds_registered_units_and_infers_plan_facts_without_output() {
    let project = Project::new(STUDY, r#"{"initial":5,"steps":2}"#);
    let study = StudyPlan::load(project.path()).unwrap();

    assert_eq!(
        study.project_root(),
        fs::canonicalize(project.path()).unwrap()
    );
    assert_eq!(
        study.output_root(),
        study
            .project_root()
            .with_extension("work")
            .join("executions")
    );
    assert!(!study.output_root().exists());
    assert_eq!(study.persistence_plan().chunk_target().get(), 1_000_000);
    assert_eq!(study.persistence_plan().queue_capacity().get(), 2_000_000);
    assert_eq!(study.phases().len(), 2);
    assert_eq!(study.phases()[0].name(), "measure");
    assert_eq!(
        study.phases()[0].dependencies().collect::<Vec<_>>(),
        ["simulate"]
    );
    assert_eq!(
        study.phases()[1].tasks()[0].execution_unit(),
        Some("counter")
    );
    assert_eq!(
        study.phases()[0].tasks()[0].identity(),
        "measure/000000/counter-000000"
    );
    assert_eq!(
        study.phases()[1].tasks()[0].identity(),
        "simulate/000001/counter-000000"
    );

    let plan = study.plan_summary();
    assert_eq!(plan.workflow_schema(), 2);
    assert_eq!(plan.compute_mode(), super::PlanComputeMode::Auto);
    assert_eq!(plan.threads(), 2);
    assert_eq!(plan.replicate_count(), 1);
    assert_eq!(
        plan.replicate_scheduling(),
        super::PlanReplicateScheduling::Sequential
    );
    assert_eq!(
        plan.replicate_failure_policy(),
        super::PlanFailurePolicy::FailFast
    );
    assert!(!plan.has_master_seed());
    assert_eq!(plan.persistence_chunk_target_bytes(), 1_000_000);
    assert_eq!(plan.persistence_queue_capacity_bytes(), 2_000_000);
    let phases = plan.phases().collect::<Vec<_>>();
    assert_eq!(phases.len(), 2);
    assert_eq!(phases[0].name(), "simulate");
    assert_eq!(phases[0].index(), 0);
    assert!(phases[0].is_active());
    assert_eq!(phases[1].name(), "measure");
    assert_eq!(phases[1].index(), 1);
    assert_eq!(phases[1].dependencies().collect::<Vec<_>>(), ["simulate"]);
    let task = phases[1].tasks().next().unwrap();
    assert_eq!(task.identity(), "measure/000000/counter-000000");
    assert_eq!(task.label(), "counter #0");
    assert_eq!(task.output_ordinal(), 0);
    assert_eq!(task.timeout(), None);
    assert_eq!(task.seed_purpose(), None);
    assert!(matches!(
        task.kind(),
        super::PlannedTaskKind::ExecutionUnit {
            execution_unit: "counter",
            state: "default",
            parameter_ordinal: 0,
            parameter_source,
            ..
        } if parameter_source.ends_with("wf_configs/parameters.json")
    ));
}

#[test]
fn omitted_project_state_uses_the_units_standard_provider_and_records_its_identity() {
    let project = Project::new_raw(
        r#"{ "active_phases": [0],
          "workflow_schema": 2,
          "threads": 2,
          "phases": {
            "simulate": {
              "tasks": [{"execution_unit":"counter"}]
            }
          }
        }"#,
        r#"{"counter":{"initial":5,"steps":1}}"#,
    );

    let summary = execute(StudyPlan::load(project.path()).unwrap()).unwrap();
    let task = &summary.replicates()[0].phases()[0].tasks()[0];
    let metadata: serde_json::Value =
        serde_json::from_slice(&fs::read(task.output_directory().join("metadata.json")).unwrap())
            .unwrap();

    assert!(!project.path().join("wf_configs/states").exists());
    assert_eq!(
        metadata["user_metadata"]["workflow"]["state"],
        "test.counter-state.v1"
    );
    assert_eq!(task.final_iteration(), Some(1));
}

#[test]
fn omitted_project_state_without_a_unit_provider_fails_before_output() {
    let project = Project::new_raw(
        r#"{ "active_phases": [0],
          "workflow_schema": 2,
          "threads": 2,
          "phases": {
            "simulate": {
              "tasks": [{"execution_unit":"energy"}]
            }
          }
        }"#,
        r#"{"energy":{"initial":8.0}}"#,
    );

    assert!(matches!(
        StudyPlan::load(project.path()),
        Err(StudyError::MissingStateSchema { phase, execution_unit })
            if phase == "simulate" && execution_unit == "energy"
    ));
    assert!(!project.path().join("output").exists());
}

#[test]
fn one_provider_identity_cannot_resolve_to_different_documents() {
    let project = Project::new_raw(
        r#"{ "active_phases": [0],
          "workflow_schema": 2,
          "threads": 2,
          "compute": {"mode":"isolated"},
          "phases": {
            "simulate": {
              "tasks": [
                {"execution_unit":"counter","resources":{"threads":1}},
                {"execution_unit":"conflicting-provider","resources":{"threads":1}}
              ]
            }
          }
        }"#,
        r#"{
          "counter":{"initial":5,"steps":1},
          "conflicting-provider":{"initial":0,"steps":0}
        }"#,
    );

    assert!(matches!(
        StudyPlan::load(project.path()),
        Err(StudyError::InvalidStateSchemaProvider { provider, reason })
            if provider == "test.counter-state.v1"
                && reason.contains("different JSON documents")
    ));
    assert!(!project.path().join("output").exists());
}

#[test]
fn automatic_compute_rejects_units_without_the_thread_count_invariant_contract() {
    let project = Project::new_raw(
        r#"{ "active_phases": [0],
          "workflow_schema": 2,
          "threads": 2,
          "compute": {"mode":"auto"},
          "phases": {"simulate": {"tasks": [
            {"execution_unit":"conflicting-provider"}
          ]}}
        }"#,
        r#"{"conflicting-provider":{"initial":0,"steps":0}}"#,
    );

    assert!(matches!(
        StudyPlan::load(project.path()),
        Err(StudyError::AutoComputeRequiresInvariantUnit { phase, execution_unit })
            if phase == "simulate" && execution_unit == "conflicting-provider"
    ));
    assert!(!project.path().join("output").exists());
}

#[test]
fn native_backend_preflight_fixes_auto_capacity_and_rejects_overadmission() {
    let manifest = |budget: usize, requested: Option<usize>, unit: &str| {
        let mut task = serde_json::json!({"execution_unit":unit});
        if let Some(threads) = requested {
            task["resources"] = serde_json::json!({"threads":threads});
        }
        serde_json::json!({"workflow_schema":2,"threads":budget,"compute":{"mode":"auto"},"phases":{"simulate":{"tasks":[task]}}}).to_string()
    };
    for request in [None, Some(1)] {
        let project = Project::new_raw(
            &manifest(1, request, "native-counter"),
            r#"{"native-counter":{"initial":0,"steps":0}}"#,
        );
        let study = StudyPlan::load(project.path()).unwrap();
        assert_eq!(
            study.phases()[0].tasks()[0].execution_unit_threads(),
            Some(1)
        );
    }
    let project = Project::new_raw(
        &manifest(1, Some(1), "counter"),
        r#"{"counter":{"initial":0,"steps":0}}"#,
    );
    assert!(matches!(
        StudyPlan::load(project.path()),
        Err(StudyError::AutoComputeFixedThreads { .. })
    ));

    let visible = std::thread::available_parallelism().unwrap().get();
    let project = Project::new_raw(
        &manifest(visible + 1, Some(1), "native-counter"),
        r#"{"native-counter":{"initial":0,"steps":0}}"#,
    );
    assert!(matches!(
        StudyPlan::load(project.path()),
        Err(StudyError::NativeCpuBudget { .. })
    ));
    assert!(!project.path().join("output").exists());
}

#[test]
fn runtime_executes_dependencies_and_records_each_inferred_task() {
    let project = Project::new(STUDY, r#"{"initial":5,"steps":2}"#);
    let summary = execute(StudyPlan::load(project.path()).unwrap()).unwrap();

    assert_eq!(summary.replicates().len(), 1);
    let replicate = &summary.replicates()[0];
    assert_eq!(
        replicate
            .phases()
            .iter()
            .map(|phase| phase.name())
            .collect::<Vec<_>>(),
        ["simulate", "measure"]
    );
    for phase in replicate.phases() {
        assert_eq!(phase.tasks()[0].final_iteration(), Some(2));
        let metadata_path = phase.tasks()[0].output_directory().join("metadata.json");
        assert!(metadata_path.is_file());
        let metadata: serde_json::Value =
            serde_json::from_slice(&fs::read(metadata_path).unwrap()).unwrap();
        assert_eq!(metadata["user_metadata"]["constants"]["initial"], 5);
        assert_eq!(
            metadata["user_metadata"]["workflow"]["execution_unit"],
            "counter"
        );
        assert_eq!(metadata["user_metadata"]["workflow"]["state"], "default");
        assert_eq!(
            metadata["user_metadata"]["workflow"]["parameters"]["counter"],
            serde_json::json!({"initial": 5, "steps": 2})
        );
        assert_eq!(
            metadata["user_metadata"]["workflow"]["parameter_ordinal"],
            0
        );
        let parameter_source = metadata["user_metadata"]["workflow"]["parameter_source"]
            .as_str()
            .unwrap();
        assert!(parameter_source.ends_with("wf_configs/parameters.json"));
        assert!(metadata["user_metadata"]["workflow"]["input_ordinal"].is_null());
        assert!(metadata["user_metadata"]["workflow"]["input_source"].is_null());
        assert_eq!(
            metadata["user_metadata"]["workflow"]["persistence"],
            serde_json::json!({
                "backend": "local",
                "chunk_target_bytes": 1_000_000,
                "queue_capacity_bytes": 2_000_000
            })
        );
        assert_eq!(
            metadata["streams"][0]["storage"]["layout"]["target_bytes"],
            1_000_000
        );
    }
}

#[test]
fn one_study_binds_each_execution_unit_task_to_its_selected_named_state() {
    let project = Project::new(
        r#"{ "active_phases": [0],
          "paths":{"states":{
            "counter-state":"wf_configs/states/default.json",
            "energy-state":"wf_configs/states/energy.json"
          }},
          "phases":{"simulate":{"tasks":[
            {"execution_unit":"counter","state":"counter-state"},
            {"execution_unit":"energy","state":"energy-state"}
          ]}}
        }"#,
        r#"{"initial":2,"steps":1}"#,
    );
    fs::write(
        project.path().join("wf_configs/states/energy.json"),
        r#"{"fields":[{"name":"energy"}]}"#,
    )
    .unwrap();
    fs::write(
        project.path().join("wf_configs/parameters.json"),
        r#"{
          "counter":{"initial":2,"steps":1},
          "energy":{"initial":8.0}
        }"#,
    )
    .unwrap();

    let summary = execute(StudyPlan::load(project.path()).unwrap()).unwrap();
    let tasks = summary.replicates()[0].phases()[0].tasks();
    assert_eq!(tasks.len(), 2);
    for (task, expected) in tasks.iter().zip(["counter", "energy"]) {
        let TaskRunKind::ExecutionUnit {
            execution_unit,
            members,
        } = task.kind()
        else {
            panic!("expected execution-unit summary");
        };
        assert_eq!(execution_unit.as_ref(), expected);
        assert_eq!(members[0].final_iteration(), 1);
    }
}

#[test]
fn validation_requires_no_terminal_and_creates_no_outputs() {
    let project = Project::new(
        r#"{"phases":{"only":{"tasks":[{"execution_unit":"counter"}]}}}"#,
        r#"{"initial":1,"steps":1}"#,
    );
    let report = scientific_workflow::check(project.path()).unwrap();
    assert_eq!(report.tasks, Some(1));
    assert!(!project.path().join("output").exists());
    assert!(!project.path().with_extension("work").exists());
}

#[test]
fn preflight_rejects_invalid_binding_without_output() {
    let missing = Project::new(
        r#"{ "active_phases": [0],"phases":{"only":{"tasks":[{"execution_unit":"absent"}]}}}"#,
        r#"{"initial":1,"steps":1}"#,
    );
    fs::write(
        missing.path().join("wf_configs/parameters.json"),
        r#"{"absent":{"initial":1,"steps":1}}"#,
    )
    .unwrap();
    assert!(matches!(
        StudyPlan::load(missing.path()),
        Err(StudyError::UnknownExecutionUnit { execution_unit, .. }) if execution_unit == "absent"
    ));
    assert!(!missing.path().join("output").exists());

    let bad_constants = Project::new(
        r#"{ "active_phases": [0],"phases":{"only":{"tasks":[{"execution_unit":"counter"}]}}}"#,
        r#"{"initial":"wrong","steps":1}"#,
    );
    assert!(matches!(
        StudyPlan::load(bad_constants.path()),
        Err(StudyError::ExecutionUnitPreflight { execution_unit, .. }) if execution_unit == "counter"
    ));
    assert!(!bad_constants.path().join("output").exists());

    let rejected_by_unit = Project::new(
        r#"{ "active_phases": [0],"phases":{"only":{"tasks":[{"execution_unit":"counter"}]}}}"#,
        &format!(r#"{{"initial":{},"steps":1}}"#, u64::MAX),
    );
    assert!(matches!(
        StudyPlan::load(rejected_by_unit.path()),
        Err(StudyError::ExecutionUnitPreflight { execution_unit, .. }) if execution_unit == "counter"
    ));
    assert!(!rejected_by_unit.path().join("output").exists());

    let bad_state = Project::new(
        r#"{ "active_phases": [0],
          "paths":{"states":{"broken":"wf_configs/states/broken.json"}},
          "phases":{"only":{"tasks":[{"execution_unit":"counter","state":"broken"}]}}
        }"#,
        r#"{"initial":1,"steps":1}"#,
    );
    fs::write(
        bad_state.path().join("wf_configs/states/broken.json"),
        r#"{"fields":[{"name":"count"},{"name":"count"}]}"#,
    )
    .unwrap();
    assert!(matches!(
        StudyPlan::load(bad_state.path()),
        Err(StudyError::State { state, path, source: StateError::DuplicateField { field } })
            if state == "broken"
                && path.ends_with("wf_configs/states/broken.json")
                && field == "count"
    ));
    assert!(!bad_state.path().join("output").exists());
}

#[cfg(unix)]
#[test]
fn generic_program_task_receives_captured_config_and_dependency_outputs() {
    use std::os::unix::fs::PermissionsExt as _;

    let study_document = r#"
    { "active_phases": [0,1],
      "phases": {
        "simulate": {
          "tasks": [{"execution_unit":"counter"}]
        },
        "plot": {
          "after": ["simulate"],
          "tasks": [{"program":"plot.py","resources":{"threads":2}}]
        }
      }
    }
    "#;
    let project = Project::new(study_document, r#"{"initial":2,"steps":1}"#);
    fs::write(
        project.path().join("wf_configs/parameters.json"),
        r#"{"counter":{"initial":2,"steps":1},"plot":{"title":"captured title","dpi":180}}"#,
    )
    .unwrap();
    let program = project.path().join("plot.py");
    fs::write(
        &program,
        r#"#!/usr/bin/env python3
import json
import os
from pathlib import Path

config = json.loads(Path(os.environ["WORKFLOW_CONFIG_PATH"]).read_text())
dependencies = json.loads(Path(os.environ["WORKFLOW_DEPENDENCIES_PATH"]).read_text())
output = Path(os.environ["WORKFLOW_TASK_OUTPUT"])
result = {
    "title": config["config"]["parameters.json"]["plot"]["title"],
    "phase": dependencies[0]["phase"],
    "dependency_kind": dependencies[0]["tasks"][0]["workload"]["kind"],
    "dependency_exists": Path(dependencies[0]["tasks"][0]["output_directory"]).is_dir(),
}

(output / "plot-result.json").write_text(json.dumps(result))
"#,
    )
    .unwrap();
    let mut permissions = fs::metadata(&program).unwrap().permissions();
    permissions.set_mode(0o755);
    fs::set_permissions(&program, permissions).unwrap();

    let study = StudyPlan::load(project.path()).unwrap();
    let planned_program = study
        .plan_summary()
        .phases()
        .nth(1)
        .unwrap()
        .tasks()
        .next()
        .unwrap();
    assert!(matches!(
        planned_program.kind(),
        super::PlannedTaskKind::Program {
            executable,
            threads: 2,
        } if executable == program
    ));
    fs::write(
        project.path().join("wf_configs/parameters.json"),
        r#"{"counter":{"initial":2,"steps":1},"plot":{"title":"changed after StudyPlan load","dpi":72}}"#,
    )
    .unwrap();

    let summary = execute(study).unwrap();
    let replicate = &summary.replicates()[0];
    assert_eq!(replicate.phases()[0].name(), "simulate");
    assert_eq!(replicate.phases()[1].name(), "plot");
    let program_summary = &replicate.phases()[1].tasks()[0];
    let TaskRunKind::Program {
        executable,
        python_script,
    } = program_summary.kind()
    else {
        panic!("expected program summary");
    };
    assert_eq!(executable, &program);
    assert_eq!(python_script, &None);

    let result: serde_json::Value = serde_json::from_slice(
        &fs::read(
            program_summary
                .output_directory()
                .join("artifacts/plot-result.json"),
        )
        .unwrap(),
    )
    .unwrap();
    assert_eq!(result["title"], "captured title");
    assert_eq!(result["phase"], "simulate");
    assert_eq!(result["dependency_kind"], "execution_unit");
    assert_eq!(result["dependency_exists"], true);

    let metadata: serde_json::Value = serde_json::from_slice(
        &fs::read(program_summary.output_directory().join("program.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(metadata["status"], "complete");
    assert!(
        program_summary
            .output_directory()
            .join("stdout.log")
            .is_file()
    );
    assert!(
        program_summary
            .output_directory()
            .join("stderr.log")
            .is_file()
    );
}

#[cfg(unix)]
#[test]
fn global_sweeps_clone_the_phase_graph_and_keep_dependencies_correlated() {
    use std::os::unix::fs::PermissionsExt as _;

    let project = Project::new(
        r#"{ "active_phases": [0,1],
          "phases": {
            "prepare": {"tasks": [{"program":"prepare.py"}]},
            "consume": {
              "after": ["prepare"],
              "tasks": [{"program":"consume.py"}]
            }
          }
        }"#,
        r#"{"initial":0,"steps":0}"#,
    );
    fs::write(
        project.path().join("wf_configs/parameters.json"),
        r#"{"species":{"$sweep":[200,400]},"protocol":{"scale":0.3}}"#,
    )
    .unwrap();
    let prepare = project.path().join("prepare.py");
    fs::write(
        &prepare,
        r#"#!/usr/bin/env python3
import json
import os
from pathlib import Path
config = json.loads(Path(os.environ["WORKFLOW_CONFIG_PATH"]).read_text())
species = config["config"]["parameters.json"]["species"]
Path(os.environ["WORKFLOW_TASK_OUTPUT"]).joinpath("species.json").write_text(json.dumps(species))
"#,
    )
    .unwrap();
    let consume = project.path().join("consume.py");
    fs::write(
        &consume,
        r#"#!/usr/bin/env python3
import json
import os
from pathlib import Path
config = json.loads(Path(os.environ["WORKFLOW_CONFIG_PATH"]).read_text())
dependencies = json.loads(Path(os.environ["WORKFLOW_DEPENDENCIES_PATH"]).read_text())
tasks = dependencies[0]["tasks"]
upstream = Path(tasks[0]["output_directory"]) / "artifacts" / "species.json"
result = {
    "resolved": config["config"]["parameters.json"]["species"],
    "upstream": json.loads(upstream.read_text()),
    "dependency_count": len(tasks),
}
Path(os.environ["WORKFLOW_TASK_OUTPUT"]).joinpath("result.json").write_text(json.dumps(result))
"#,
    )
    .unwrap();
    for program in [&prepare, &consume] {
        fs::set_permissions(program, fs::Permissions::from_mode(0o755)).unwrap();
    }

    let summary = execute(StudyPlan::load(project.path()).unwrap()).unwrap();
    let replicate = &summary.replicates()[0];
    assert_eq!(replicate.phases()[0].tasks().len(), 2);
    assert_eq!(replicate.phases()[1].tasks().len(), 2);
    let results = replicate.phases()[1]
        .tasks()
        .iter()
        .map(|task| {
            serde_json::from_slice::<serde_json::Value>(
                &fs::read(task.output_directory().join("artifacts/result.json")).unwrap(),
            )
            .unwrap()
        })
        .collect::<Vec<_>>();
    assert_eq!(results[0]["resolved"], 200);
    assert_eq!(results[0]["upstream"], 200);
    assert_eq!(results[0]["dependency_count"], 1);
    assert_eq!(results[1]["resolved"], 400);
    assert_eq!(results[1]["upstream"], 400);
    assert_eq!(results[1]["dependency_count"], 1);
}

#[cfg(unix)]
#[test]
fn nested_python_task_runs_without_a_rust_wrapper_or_executable_script() {
    use std::os::unix::fs::PermissionsExt as _;

    let study_document = r#"
    { "active_phases": [0],
      "phases": {
        "analyze": {
          "tasks": [{
            "python": {
              "script": "analyze.py",
              "environment": {"manager": "system"}
            }
          }]
        }
      }
    }
    "#;
    let project = Project::new(study_document, r#"{"initial":0,"steps":0}"#);
    fs::write(
        project.path().join("wf_configs/parameters.json"),
        r#"{"counter":{"initial":0,"steps":0},"analysis":{"title":"direct Python task"}}"#,
    )
    .unwrap();
    let script = project.path().join("analyze.py");
    fs::write(
        &script,
        r#"import json
import os
from pathlib import Path

config = json.loads(Path(os.environ["WORKFLOW_CONFIG_PATH"]).read_text())
output = Path(os.environ["WORKFLOW_TASK_OUTPUT"])
(output / "analysis.json").write_text(json.dumps({
    "title": config["config"]["parameters.json"]["analysis"]["title"]
}))
"#,
    )
    .unwrap();
    fs::set_permissions(&script, fs::Permissions::from_mode(0o644)).unwrap();

    let summary = execute(StudyPlan::load(project.path()).unwrap()).unwrap();
    let task = &summary.replicates()[0].phases()[0].tasks()[0];
    assert_eq!(task.identity(), "analyze/000000/python-analyze.py");
    let TaskRunKind::Program {
        executable,
        python_script,
    } = task.kind()
    else {
        panic!("expected program summary");
    };
    assert_eq!(python_script.as_deref(), Some(script.as_path()));
    assert!(executable.is_absolute());
    let result: serde_json::Value = serde_json::from_slice(
        &fs::read(task.output_directory().join("artifacts/analysis.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(result["title"], "direct Python task");

    let metadata: serde_json::Value =
        serde_json::from_slice(&fs::read(task.output_directory().join("program.json")).unwrap())
            .unwrap();
    assert_eq!(metadata["kind"], "python");
    assert_eq!(metadata["python_environment_manager"], "system");
    assert_eq!(
        Path::new(metadata["python_script"].as_str().unwrap()),
        fs::canonicalize(script).unwrap()
    );
}

#[test]
fn automatic_labels_omit_shared_parameters_and_preserve_task_identities() {
    let parameters =
        r#"{"temperature":{"$sweep":[10,20]}, "counter":{"initial":{"$sweep":[1,2]}, "steps":3}}"#;
    let manifest = serde_json::json!({"workflow_schema":2, "threads":2, "compute":{"mode":"auto"}, "phases":{
        "simulate":{"tasks":[{"execution_unit":"counter"}]},
        "other":{"after":["simulate"], "tasks":[{"execution_unit":"counter"}]}
    }});
    let baseline_project = Project::new_raw(&manifest.to_string(), parameters);
    let baseline = StudyPlan::load(baseline_project.path()).unwrap();
    let mut automatic = manifest;
    automatic["phases"]["simulate"]["task_names"] =
        serde_json::json!({"mode":"auto", "prefix":"run"});
    let project = Project::new_raw(&automatic.to_string(), parameters);
    let study = StudyPlan::load(project.path()).unwrap();
    let tasks = study.phases()[0].tasks();
    assert_eq!(
        tasks.iter().map(|task| task.label()).collect::<Vec<_>>(),
        [
            "run initial=1 temperature=10",
            "run initial=2 temperature=10",
            "run initial=1 temperature=20",
            "run initial=2 temperature=20"
        ]
    );
    assert_eq!(
        tasks.iter().map(|task| task.identity()).collect::<Vec<_>>(),
        baseline.phases()[0]
            .tasks()
            .iter()
            .map(|task| task.identity())
            .collect::<Vec<_>>()
    );
    assert_eq!(
        study.phases()[1].tasks()[0].label(),
        baseline.phases()[1].tasks()[0].label()
    );
}

#[test]
fn automatic_labels_distinguish_duplicate_configurations_and_reject_invalid_settings() {
    let mut manifest = serde_json::json!({"workflow_schema":2,"threads":1,"compute":{"mode":"auto"},"phases":{
        "simulate":{"task_names":{"mode":"auto"},"tasks":[{"execution_unit":"counter"}]}
    }});
    let parameters = r#"{"counter":{"initial":{"$sweep":[1,1]},"steps":2}}"#;
    let project = Project::new_raw(&manifest.to_string(), parameters);
    let study = StudyPlan::load(project.path()).unwrap();
    assert_eq!(
        study.phases()[0]
            .tasks()
            .iter()
            .map(|task| task.label())
            .collect::<Vec<_>>(),
        ["task 1", "task 2"]
    );
    for setting in [
        serde_json::json!({"mode":"typo"}),
        serde_json::json!({"mode":"auto","prefix":"bad\nname"}),
        serde_json::json!({"mode":"auto","typo":true}),
    ] {
        manifest["phases"]["simulate"]["task_names"] = setting;
        let project = Project::new_raw(&manifest.to_string(), parameters);
        assert!(StudyPlan::load(project.path()).is_err());
        assert!(!project.path().join("output").exists());
    }
}
