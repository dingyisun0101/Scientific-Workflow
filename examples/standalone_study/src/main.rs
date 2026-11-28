use scientific_workflow::prelude::*;
use serde::Deserialize;
#[derive(Deserialize)]
struct Constants {
    steps: u64,
    width: usize,
}
struct Counter {
    state: SystemState,
    steps: u64,
}
#[scientific_workflow::execution_unit("counter")]
impl ExecutionUnit for Counter {
    type Constants = Constants;
    const THREAD_COUNT_INVARIANT: bool = true;
    fn preflight(c: &Constants, _: &SystemStateSchema) -> UnitResult<ObservationPlan> {
        if c.width == 0 || c.width > 1_000_000 {
            return Err("width must be in 1..=1000000".into());
        }
        Ok(ObservationPlan::all_fields())
    }
    fn initialize(
        c: Constants,
        s: &SystemStateSchema,
        _: &InitializationContext,
    ) -> UnitResult<Self> {
        let mut state = s.create_empty_state(StateTime::from_iteration(0));
        state.initialize_payload("values", vec![0_u64; c.width])?;
        Ok(Self {
            state,
            steps: c.steps,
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
                (self.state.time().iteration() >= self.steps)
                    .then_some(MemberCompletion::without_reason()),
                Some(self.steps),
            )
        })
    }
    fn step(&mut self) -> UnitResult {
        let next = self.state.time().checked_advance(None)?;
        self.state.payload_mut::<Vec<u64>>("values")?[0] = next.iteration();
        self.state.replace_time(next);
        Ok(())
    }
}
fn main() -> Result<(), scientific_workflow::WorkflowError> {
    scientific_workflow::run(std::path::Path::new(env!("CARGO_MANIFEST_DIR")))
}
