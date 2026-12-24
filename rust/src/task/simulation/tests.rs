//! The generic adapter observes only requested boundaries and never fills at preflight.
use std::sync::{
    Mutex,
    atomic::{AtomicUsize, Ordering},
};

use serde::Deserialize;
use serde_json::json;

use super::{RunningSimulation, Simulation};
use crate::{
    ComputeRequirement, InitializationContext, UnitResult,
    config::{ResolvedExecutionUnitParameters, SimulationPlan},
    state::{StateSchemaProvider, StateTime, schema_from_json_value},
    task::execution::LiveSimulation,
};

static STARTS: AtomicUsize = AtomicUsize::new(0);
static MEASUREMENTS: Mutex<Vec<(u64, String)>> = Mutex::new(Vec::new());

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CounterParameters {
    initial: u64,
}
struct CounterSimulation {
    initial: u64,
}
struct RunningCounter {
    iteration: u64,
    value: u64,
}

impl Simulation for CounterSimulation {
    type Parameters = CounterParameters;
    type Running = RunningCounter;
    const COMPUTE: ComputeRequirement = ComputeRequirement::WorkflowPool;
    const THREAD_COUNT_INVARIANT: bool = true;
    fn observation_schema() -> StateSchemaProvider {
        StateSchemaProvider::new(
            "counter.observations.v1",
            br#"{"fields":[{"name":"value"},{"name":"snapshot"}]}"#,
        )
    }
    fn define(parameters: CounterParameters) -> UnitResult<Self> {
        Ok(Self {
            initial: parameters.initial,
        })
    }
    fn start(self, _: &InitializationContext) -> UnitResult<RunningCounter> {
        STARTS.fetch_add(1, Ordering::SeqCst);
        Ok(RunningCounter {
            iteration: 0,
            value: self.initial,
        })
    }
}

impl RunningSimulation for RunningCounter {
    fn time(&self) -> StateTime {
        StateTime::from_iteration(self.iteration)
    }
    fn advance(&mut self) -> UnitResult {
        self.iteration += 1;
        self.value += 1;
        Ok(())
    }
    fn observe(&self, observable: &str) -> UnitResult<super::Measurement> {
        MEASUREMENTS
            .lock()
            .unwrap()
            .push((self.iteration, observable.to_owned()));
        Ok(super::Measurement::new(self.value))
    }
}

fn recording_plan(record: serde_json::Value) -> SimulationPlan {
    SimulationPlan {
        run_until: serde_json::from_value(json!({"iteration":5})).unwrap(),
        record: serde_json::from_value(record).unwrap(),
    }
}

#[test]
fn deferred_preflight_and_sparse_observations_share_the_uniform_task_contract() {
    STARTS.store(0, Ordering::SeqCst);
    MEASUREMENTS.lock().unwrap().clear();
    let schema = schema_from_json_value(
        std::path::Path::new("counter.json"),
        &json!({"fields":[{"name":"value"},{"name":"snapshot"}]}),
    )
    .unwrap();
    let parameters = ResolvedExecutionUnitParameters::new(
        "counter".into(),
        "parameters.json".into(),
        0,
        json!({"initial":7}),
        None,
    )
    .with_simulation_plan(Some(recording_plan(
        json!({"value":{"every_iterations":2},"snapshot":{"at":["initial","final"]}}),
    )));
    super::preflight_simulation::<CounterSimulation>(&parameters, &schema).unwrap();
    assert_eq!(STARTS.load(Ordering::SeqCst), 0);
    assert!(MEASUREMENTS.lock().unwrap().is_empty());
    let initialization = InitializationContext::new(None, 0, "phase/counter", "counter");
    let mut execution = super::initialize_simulation::<CounterSimulation>(
        parameters.decode().unwrap(),
        &schema,
        &initialization,
        &parameters,
    )
    .unwrap();
    for _ in 0..5 {
        execution.step().unwrap();
    }
    assert_eq!(STARTS.load(Ordering::SeqCst), 1);
    assert_eq!(
        *MEASUREMENTS.lock().unwrap(),
        vec![
            (0, "snapshot".into()),
            (0, "value".into()),
            (2, "value".into()),
            (4, "value".into()),
            (5, "snapshot".into()),
            (5, "value".into()),
        ]
    );
    assert!(execution.member(0).unwrap().completion().is_some());
    assert!(execution.member(1).is_none());
}

#[test]
fn unsupported_observables_and_ambiguous_boundaries_fail_before_start() {
    let schema = schema_from_json_value(
        std::path::Path::new("counter.json"),
        &json!({"fields":[{"name":"value"}]}),
    )
    .unwrap();
    for record in [
        json!({}),
        json!({"missing":{"every_iterations":1}}),
        json!({"value":{"at":["initial"]}}),
        json!({"value":{"at":["final","final"]}}),
    ] {
        assert!(super::recording::RecordingPlan::bind(&recording_plan(record), &schema).is_err());
    }
    for invalid in [
        json!({"every_iterations":0}),
        json!({"every_iterations":2,"at":["initial","final"]}),
        json!({"at":["initial","unknown"]}),
        json!({"every_iterations":1,"unknown":true}),
    ] {
        assert!(serde_json::from_value::<crate::config::RecordingSchedule>(invalid).is_err());
    }
}

#[test]
fn observation_handoff_moves_payload_and_rejects_type_changes() {
    let schema = schema_from_json_value(
        std::path::Path::new("counter.json"),
        &json!({"fields":[{"name":"value"}]}),
    )
    .unwrap();
    let mut projection = schema.create_empty_state(StateTime::from_iteration(0));
    let observed_values = vec![1.0_f32, 2.0, 3.0];
    let allocation = observed_values.as_ptr();
    projection
        .insert_measurement("value", super::Measurement::new(observed_values))
        .unwrap();
    assert_eq!(
        projection.payload::<Vec<f32>>("value").unwrap().as_ptr(),
        allocation
    );
    projection.clear_all_payloads();
    assert!(
        projection
            .insert_measurement("value", super::Measurement::new(1_u64))
            .is_err()
    );
    assert!(!projection.contains_payload("value").unwrap());
}

struct Batched {
    now: u64,
    horizon: Option<u64>,
    stop: u64,
    limit: u64,
    invalid: bool,
    groups: std::cell::RefCell<Vec<Vec<String>>>,
}

impl Simulation for Batched {
    type Parameters = (u64, Option<u64>);
    type Running = Self;
    fn define((stop, horizon): Self::Parameters) -> UnitResult<Self> {
        Ok(Self {
            now: 100,
            horizon,
            stop,
            limit: 0,
            invalid: false,
            groups: Default::default(),
        })
    }
    fn observation_schema() -> StateSchemaProvider {
        StateSchemaProvider::new("batch.v1",br#"{"fields":[{"name":"stats"},{"name":"particles"},{"name":"topology"},{"name":"checkpoint"}]}"#)
    }
    fn start(self, _: &InitializationContext) -> UnitResult<Self> {
        Ok(self)
    }
}
impl RunningSimulation for Batched {
    fn time(&self) -> StateTime {
        StateTime::from_iteration(self.now)
    }
    fn member_target_iteration(&self, _: usize) -> Option<u64> {
        self.horizon
    }
    fn finished(&self, _: usize) -> bool {
        self.now == self.stop
    }
    fn batch_limit(&self) -> u64 {
        64
    }
    fn advance(&mut self) -> UnitResult {
        self.advance_by(1)
    }
    fn advance_by(&mut self, n: u64) -> UnitResult {
        self.limit = n;
        self.now = (self.now + n).min(self.stop);
        Ok(())
    }
    fn observe(&self, _: &str) -> UnitResult<super::Measurement> {
        unreachable!("grouped collection")
    }
    fn collect<'a>(
        &self,
        requests: &[super::ObservationRequest<'a>],
    ) -> UnitResult<Vec<super::Observed<'a>>> {
        assert!(!requests.is_empty());
        self.groups
            .borrow_mut()
            .push(requests.iter().map(|r| r.observable.to_owned()).collect());
        let mut results: Vec<_> = requests
            .iter()
            .map(|r| r.measured(super::Measurement::new(self.now)))
            .collect();
        if self.invalid {
            results.reverse()
        }
        Ok(results)
    }
}

fn batch(stop: u64, record: serde_json::Value) -> super::SimulationExecution<Batched> {
    horizon_batch(stop, record, None).unwrap()
}
fn horizon_batch(
    stop: u64,
    record: serde_json::Value,
    horizon: Option<u64>,
) -> UnitResult<super::SimulationExecution<Batched>> {
    let schema = Batched::observation_schema().resolve().unwrap();
    let params = ResolvedExecutionUnitParameters::new(
        "batch".into(),
        "parameters.json".into(),
        0,
        json!(stop),
        None,
    )
    .with_simulation_plan(Some(SimulationPlan {
        run_until: serde_json::from_value(json!({"iteration":200})).unwrap(),
        record: serde_json::from_value(record).unwrap(),
    }));
    super::initialize_simulation::<Batched>(
        (stop, horizon),
        &schema,
        &InitializationContext::new(None, 0, "run", "batch"),
        &params,
    )
}

#[test]
fn member_horizon_limits_batches_and_rejects_invalid_boundaries() {
    let make = |n| horizon_batch(200, json!({"stats":{"every_iterations":150}}), Some(n));
    assert!(make(99).is_err());
    assert!(make(201).is_err());
    let init = make(100).unwrap();
    assert!(init.member(0).unwrap().completion().is_some());
    let mut unit = make(112).unwrap();
    assert_eq!(unit.member(0).unwrap().target_iteration(), Some(112));
    unit.step().unwrap();
    assert_eq!(unit.model().limit, 12);
    assert!(unit.member(0).unwrap().completion().is_some());
    let mut changed = make(120).unwrap();
    changed.model().horizon = Some(150);
    assert!(changed.step().is_err());
}

#[test]
fn stops_between_periods_and_validates_the_actual_group() {
    let mut unit = batch(127, json!({"stats":{"every_iterations":150}}));
    assert!(unit.model().groups.borrow().is_empty());
    unit.step().unwrap();
    assert_eq!(unit.model().limit, 50);
    assert_eq!(unit.member(0).unwrap().state().time().iteration(), 127);
    assert_eq!(unit.model().groups.borrow().len(), 1);
    assert!(unit.member(0).unwrap().completion().is_some());

    let record = json!({"stats":{"every_iterations":3},"particles":{"every_iterations":4},"topology":{"every_iterations":6},"checkpoint":{"every_iterations":10}});
    let mut unit = batch(200, record);
    while unit.model().now < 108 {
        unit.step().unwrap()
    }
    assert_eq!(
        unit.model().groups.borrow().last().unwrap(),
        &["particles", "stats", "topology"]
    );
    while unit.model().now < 112 {
        unit.step().unwrap();
    }
    unit.model().invalid = true;
    assert!(unit.step().is_err());
}

#[test]
fn completed_initial_boundary_collects_once_without_advancing() {
    let mut unit = batch(
        100,
        json!({"stats":{"every_iterations":2},"checkpoint":{"at":["initial","final"]}}),
    );
    assert!(unit.member(0).unwrap().completion().is_some());
    assert_eq!(unit.model().limit, 0);
    assert_eq!(
        *unit.model().groups.borrow(),
        vec![vec!["checkpoint", "stats"]]
    );
}
