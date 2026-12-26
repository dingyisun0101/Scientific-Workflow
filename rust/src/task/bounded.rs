//! Cooperative calculation blocks for task-local numerical futures.
use super::{CalculationStep, UnitResult};
use std::{
    future::Future,
    pin::Pin,
    task::{Context, Poll, Waker},
};

/// Yield exactly once at a completed work boundary. Workflow can then check
/// cancellation before driving the next block, without a background executor.
pub async fn progress() {
    let mut yielded = false;
    std::future::poll_fn(move |cx| {
        if yielded {
            return Poll::Ready(());
        }
        yielded = true;
        cx.waker().wake_by_ref();
        Poll::Pending
    })
    .await
}
/// Adapter for one task-local calculation. Use only immediately resumable
/// futures which suspend at [progress] boundaries. External I/O and timers
/// require their own executor. Dropping a suspended solve drops its state.
pub struct Bounded<T> {
    work: Pin<Box<dyn Future<Output = UnitResult<T>>>>,
    blocks: u64,
    done: bool,
}
impl<T> Bounded<T> {
    /// Capture the solve after admission. The future need not be Send.
    pub fn new(work: impl Future<Output = UnitResult<T>> + 'static) -> Self {
        Self {
            work: Box::pin(work),
            blocks: 0,
            done: false,
        }
    }
    /// Advance a single block or publish one terminal result. Call from
    /// [super::Calculation::poll], keeping one adapter per active member.
    pub fn advance(&mut self) -> UnitResult<CalculationStep<T>> {
        if self.done {
            return Err("completed calculation cannot be polled again".into());
        }
        match self
            .work
            .as_mut()
            .poll(&mut Context::from_waker(Waker::noop()))
        {
            Poll::Pending => {
                self.blocks = self
                    .blocks
                    .checked_add(1)
                    .ok_or("progress counter overflow")?;
                Ok(CalculationStep::Progress(self.blocks))
            }
            Poll::Ready(result) => {
                self.done = true;
                Ok(CalculationStep::Complete(result?))
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn blocks_are_monotone_and_terminal() -> UnitResult {
        let mut task = Bounded::new(async {
            progress().await;
            progress().await;
            Ok(42)
        });
        assert!(matches!(task.advance()?, CalculationStep::Progress(1)));
        assert!(matches!(task.advance()?, CalculationStep::Progress(2)));
        assert!(matches!(task.advance()?, CalculationStep::Complete(42)));
        assert!(task.advance().is_err());
        Ok(())
    }
}
