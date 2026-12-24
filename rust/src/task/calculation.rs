//! Results without an artificial scientific clock.
use super::execution::{Dispatch, TaskDefinition, TaskExecutionHost, drive, validate_identity};
use crate::{
    ComputeRequirement, InitializationContext, UnitResult, config::ResolvedExecutionUnitParameters,
};
use serde::{Serialize, de::DeserializeOwned};

/// One bounded response for an active calculation member.
pub enum CalculationStep<T> {
    /// Absolute completed work. It must increase between boundaries.
    Progress(u64),
    /// The member has finished and will never be polled again.
    Complete(T),
}

/// A single solve, or several coordinated solves sharing one admission.
pub trait Calculation: Sized + 'static {
    /// Strictly decoded scientific parameters.
    type Parameters: DeserializeOwned;
    /// Durable typed result for one member.
    type Output: Serialize;
    /// Compute ownership, fixed before admission.
    const COMPUTE: ComputeRequirement = ComputeRequirement::BackendManagedNativeCpu;
    /// Whether changing a Workflow pool size preserves results.
    const THREAD_COUNT_INVARIANT: bool = false;
    /// Pure validation and definition. Allocate numerical resources after admission.
    fn define(parameters: Self::Parameters) -> UnitResult<Self>;
    /// Optional ensemble identities. Empty selects the registration key for one solve.
    fn members(&self) -> Vec<String> {
        Vec::new()
    }
    /// Ordinary one-shot calculation. Iterative or ensemble models override poll instead.
    fn calculate(&mut self, _context: &InitializationContext) -> UnitResult<Self::Output> {
        Err("implement calculate or poll".into())
    }
    /// Advance one active member. Shared preparation may be retained in self.
    fn poll(
        &mut self,
        context: &InitializationContext,
        _member: &str,
    ) -> UnitResult<CalculationStep<Self::Output>> {
        self.calculate(context).map(CalculationStep::Complete)
    }
}

type Poll<C> = fn(
    &dyn TaskExecutionHost,
    &mut C,
    &InitializationContext,
    &str,
) -> UnitResult<CalculationStep<<C as Calculation>::Output>>;

pub(super) struct CalculationDefinition<C: Calculation> {
    params: ResolvedExecutionUnitParameters,
    poll: Poll<C>,
}
impl<C: Calculation> CalculationDefinition<C> {
    pub(super) fn new(params: ResolvedExecutionUnitParameters, poll: Poll<C>) -> Self {
        Self { params, poll }
    }
    pub(super) fn native(params: ResolvedExecutionUnitParameters) -> Self
    where
        C: Send,
        C::Output: Send,
    {
        Self::new(params, |host, model, ctx, id| {
            super::execution::Pool::call(host, || model.poll(ctx, id))
        })
    }
}

struct Live<C: Calculation> {
    model: C,
    members: Vec<String>,
    progress: Vec<Option<u64>>,
    next: usize,
    response: Option<CalculationStep<C::Output>>,
}

impl<C: Calculation> TaskDefinition for CalculationDefinition<C> {
    fn execute(&self, host: &mut dyn TaskExecutionHost) -> UnitResult {
        drive(
            host,
            |_, ctx| {
                let model = C::define(self.params.decode()?)?;
                let mut members = model.members();
                if members.is_empty() {
                    members.push(self.params.execution_unit().into())
                }
                let mut seen = std::collections::HashSet::new();
                for (index, id) in members.iter().enumerate() {
                    validate_identity(id, index)?;
                    if !seen.insert(id) {
                        return Err("duplicate calculation member".into());
                    }
                }
                ctx.validate_member_identities(members.iter().map(String::as_str))?;
                Ok(Live {
                    model,
                    progress: vec![Some(0); members.len()],
                    members,
                    next: 0,
                    response: None,
                })
            },
            |host, live| {
                let context = host.initialization_context().expect("validated context");
                live.response = Some((self.poll)(
                    host,
                    &mut live.model,
                    context,
                    &live.members[live.next],
                )?);
                Ok(())
            },
            |host, live| {
                let Some(response) = live.response.take() else {
                    return Ok(false);
                };
                let index = live.next;
                let count = live.members.len();
                match response {
                    CalculationStep::Progress(n) if Some(n) > live.progress[index] => {
                        host.report_work(&live.members[index], n);
                        live.progress[index] = Some(n)
                    }
                    CalculationStep::Progress(_) => {
                        return Err("calculation made no progress".into());
                    }
                    CalculationStep::Complete(value) => {
                        let context = host.initialization_context().expect("validated context");
                        context.verify_placement()?;
                        context
                            .validate_member_identities(live.members.iter().map(String::as_str))?;
                        host.publish_result(index, count, &live.members[index], &value)?;
                        live.progress[index] = None;
                    }
                }
                if let Some(next) = (1..=count)
                    .map(|i| (index + i) % count)
                    .find(|&i| live.progress[i].is_some())
                {
                    live.next = next;
                    Ok(false)
                } else {
                    Ok(true)
                }
            },
        )
    }
}
