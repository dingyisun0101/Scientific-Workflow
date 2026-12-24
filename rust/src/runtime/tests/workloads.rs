//! Executable small scientific workload cases using the public model contracts.
use super::{Project, execute, select_phases};
use crate::{prelude::*, simulation::Measurement, state::StateSchemaProvider, study::StudyPlan};
use serde_json::{Value, json};
use std::fs;

struct Solve(u64);
#[crate::calculation("solve")]
impl Calculation for Solve {
    type Parameters = u64;
    type Output = u64;
    fn define(n: u64) -> UnitResult<Self> {
        Ok(Self(n))
    }
    fn calculate(&mut self, ctx: &InitializationContext) -> UnitResult<u64> {
        ctx.shared_seed("preparation")?;
        Ok(self.0 * self.0)
    }
}

struct Consume;
#[crate::calculation("consume")]
impl Calculation for Consume {
    type Parameters = Value;
    type Output = u64;
    fn define(_: Value) -> UnitResult<Self> {
        Ok(Self)
    }
    fn calculate(&mut self, ctx: &InitializationContext) -> UnitResult<u64> {
        let input = ctx
            .dependencies()
            .calculations()
            .execution_unit("solve")
            .one()?
            .result::<u64>()?;
        assert!(ctx.dependencies().recordings().one().is_err());
        Ok(input + 1)
    }
}

#[test]
fn calculation_verifies_typed_handoff_reuse_and_corruption() {
    let project = Project::new(
        json!({"threads":1,"seed":42,"phases":{
            "prepare":{"tasks":[{"calculation":"solve","placement":{"prefer":"gpu"}}]},
            "consume":{"after":["prepare"],"tasks":[{"calculation":"consume"}]}
        }}),
        json!({"solve":7,"consume":{}}),
    );
    let run = || execute(StudyPlan::load(project.path()).unwrap());
    let first = run().unwrap();
    let phases = first.replicates()[0].phases();
    let root = phases[0].tasks()[0].output_directory();
    let path = root.join("result.json");
    let read =
        |path: &std::path::Path| serde_json::from_slice::<Value>(&fs::read(path).unwrap()).unwrap();
    let value = read(&path);
    assert_eq!(value["value"], 49);
    assert!(value["compute"]["fallback"].is_string());
    assert_eq!(value["seeds"]["master_seed"], 42);
    assert!(!root.join("metadata.json").exists());
    let receipt = read(&root.join("workflow-result.json"));
    assert_eq!(receipt["workload"]["kind"], "calculation");
    assert!(
        receipt["workload"]["members"][0]
            .get("final_iteration")
            .is_none()
    );
    assert_eq!(
        read(&phases[1].tasks()[0].output_directory().join("result.json"))["value"],
        50
    );
    select_phases(&project, &[1], Some(first.output_directory()));
    let second = run().unwrap();
    assert!(second.replicates()[0].phases()[0].was_reused());
    fs::write(path, b"{}").unwrap();
    assert!(run().is_err());
}

#[test]
fn reject_conflicting_old_or_mismatched_workloads_before_start() {
    for task in [
        json!({"simulation":"solve"}),
        json!({"execution_unit":"solve"}),
        json!({"calculation":"solve","simulation":"solve"}),
        json!({"calculation":"solve","placement":{"require":"gpu"}}),
        json!({"calculation":"solve","run_until":{"iteration":0}}),
        json!({"calculation":"solve","program":"/bin/true"}),
    ] {
        let project = Project::new(
            json!({"threads":1,"phases":{"s":{"tasks":[task.clone()]}}}),
            json!({"solve":7}),
        );
        assert!(StudyPlan::load(project.path()).is_err(), "{task}");
    }
}

struct Pair([u64; 2], [serde_json::Map<String, Value>; 2]);
#[cfg_attr(feature = "staged-suite", crate::simulation("pair", staged))]
#[cfg_attr(not(feature = "staged-suite"), crate::simulation("pair"))]
impl Simulation for Pair {
    type Parameters = Value;
    type Running = Self;
    fn define(_: Value) -> UnitResult<Self> {
        Ok(Self(
            [0, 0],
            ["absorbed", "limit"].map(|kind| {
                serde_json::from_value(json!({"kind":kind,"handoff":{"geometry":42}})).unwrap()
            }),
        ))
    }
    fn observation_schema() -> StateSchemaProvider {
        StateSchemaProvider::new(
            "pair.v1",
            br#"{"fields":[{"name":"events"},{"name":"value"}]}"#,
        )
    }
    fn start(self, ctx: &InitializationContext) -> UnitResult<Self> {
        ctx.shared_seed("pairing")?;
        assert_ne!(
            ctx.member_seed("short", "replacement")?,
            ctx.member_seed("long", "replacement")?
        );
        Ok(self)
    }
}
impl RunningSimulation for Pair {
    fn member_count(&self) -> usize {
        2
    }
    fn member_identity(&self, index: usize) -> Option<&str> {
        ["short", "long"].get(index).copied()
    }
    fn member_time(&self, index: usize) -> StateTime {
        StateTime::from_iteration(self.0[index])
    }
    fn time(&self) -> StateTime {
        self.member_time(1)
    }
    fn member_target_iteration(&self, index: usize) -> Option<u64> {
        Some([4, 2][index])
    }
    fn completion_reason(&self, index: usize) -> Option<&serde_json::Map<String, Value>> {
        assert_eq!(self.0[index], index as u64 + 1);
        Some(&self.1[index])
    }
    fn finished(&self, index: usize) -> bool {
        index == 0 && self.0[index] == 1
    }
    fn advance(&mut self) -> UnitResult {
        for index in 0..2 {
            if !self.finished(index) {
                self.0[index] += 1;
            }
        }
        Ok(())
    }
    fn observe(&self, name: &str) -> UnitResult<Measurement> {
        Ok(if name == "events" {
            Measurement::new(Vec::<u64>::new())
        } else {
            Measurement::new(self.0[1])
        })
    }
}

#[test]
fn ensemble_records_short_and_long_once_and_preserves_empty_events() {
    let project = Project::new(
        json!({"threads":1,"seed":42,"phases":{"evolve":{"tasks":[{
            "simulation":"pair","run_until":{"iteration":10},
            "record":{"events":{"every_iterations":1},"value":{"every_iterations":3}}
        }]}}}),
        json!({"pair":{}}),
    );
    let result = execute(StudyPlan::load(project.path()).unwrap()).unwrap();
    let report = result.report();
    let deps = crate::task::dependencies::Dependencies::from_json(
        json!([{"phase":"evolve","tasks":report["replicates"][0]["phases"][0]["tasks"]}]),
    )
    .unwrap();
    assert!(deps.recordings().one().is_err());
    for (member, last) in [("short", 1), ("long", 2)] {
        let entry = deps.recordings().member(member).one().unwrap();
        assert_eq!(entry.final_iteration(), last);
        let metadata: Value =
            serde_json::from_slice(&fs::read(entry.directory().join("metadata.json")).unwrap())
                .unwrap();
        let expected = if member == "short" {
            "absorbed"
        } else {
            "limit"
        };
        assert_eq!(
            metadata["terminal_metadata"]["completion_reason"],
            json!({"kind":expected,"handoff":{"geometry":42}})
        );
        assert_eq!(entry.latest::<u64>("value", "value").unwrap(), last);
        let mut steps = vec![];
        entry
            .visit::<Vec<u64>>("events", "events", |time, events| {
                assert!(events.is_empty());
                steps.push(time.iteration());
                Ok(())
            })
            .unwrap();
        assert_eq!(steps, (0..=last).collect::<Vec<_>>());
        let mut snapshots = vec![];
        entry
            .visit::<u64>("value", "value", |time, _| {
                snapshots.push(time.iteration());
                Ok(())
            })
            .unwrap();
        assert_eq!(snapshots, vec![0, last]);
        // Corrupt the event stream only. No record from this chunk may escape.
        let events = entry.directory().join("stream_0000/chunk-000000.jsonl");
        assert!(events.is_file());
        fs::write(events, b"{}").unwrap();
        let mut delivered = false;
        assert!(
            entry
                .visit::<Vec<u64>>("events", "events", |_, _| {
                    delivered = true;
                    Ok(())
                })
                .is_err()
        );
        assert!(!delivered);
        assert_eq!(entry.latest::<u64>("value", "value").unwrap(), last);
    }
}

struct Sweep {
    rounds: u64,
    stalled: bool,
}
#[crate::calculation("sweep")]
impl Calculation for Sweep {
    type Parameters = bool;
    type Output = u64;
    fn define(stalled: bool) -> UnitResult<Self> {
        Ok(Self { rounds: 0, stalled })
    }
    fn members(&self) -> Vec<String> {
        vec!["left".into(), "right".into()]
    }
    fn poll(&mut self, ctx: &InitializationContext, id: &str) -> UnitResult<CalculationStep<u64>> {
        ctx.member_seed(id, "input")?;
        self.rounds += 1;
        Ok(match (id, self.rounds) {
            ("left", 1) => CalculationStep::Progress(1),
            ("right", 2) => CalculationStep::Complete(2),
            ("left", 3) if self.stalled => CalculationStep::Progress(1),
            ("left", 3) => CalculationStep::Complete(3),
            _ => panic!("completed or unknown member was polled"),
        })
    }
}

#[test]
fn calculation_ensemble_freezes_completed_members_and_rejects_stalls() {
    for stalled in [false, true] {
        let project = Project::new(
            json!({"threads":1,"seed":42,"phases":{"solve":{"tasks":[{"calculation":"sweep"}]}}}),
            json!({"sweep":stalled}),
        );
        let run = execute(StudyPlan::load(project.path()).unwrap());
        if stalled {
            assert!(run.is_err());
            let root = project
                .execution_directory()
                .join("replicate-000000/task-000000");
            assert!(root.join("members/member-000001/result.json").is_file());
            assert!(!root.join("workflow-result.json").exists());
        } else {
            let report = run.unwrap().report();
            let deps = crate::task::dependencies::Dependencies::from_json(
                json!([{"phase":"solve","tasks":report["replicates"][0]["phases"][0]["tasks"]}]),
            )
            .unwrap();
            assert!(deps.calculations().one().is_err());
            for (id, value) in [("left", 3), ("right", 2)] {
                let member = deps.calculations().member(id).one().unwrap();
                assert_eq!(member.result::<u64>().unwrap(), value);
                fs::write(member.directory().join("result.json"), b"{}").unwrap();
                assert!(member.result::<u64>().is_err());
            }
        }
    }
}
