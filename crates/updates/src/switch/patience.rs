//! How long everybody waits for the point of a switch.

use super::steps::failed;
use crate::copy::{PauseLimit, before};
use std::future::{Future, poll_fn};
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::task::{Context, Poll};
use yours_core::operation::StepError;
use yours_core::ports::platform::PlatformError;

/// One for each switch. It is one time for all that the point needs, and it does not count what comes before:
/// a version whose saves hang would use it up. After the point it cuts nothing off.
pub(super) struct Patience {
    limit: Arc<dyn PauseLimit>,
    /// `None` until it begins.
    time: Mutex<Option<Pin<Box<dyn Future<Output = ()> + Send>>>>,
    is_over: AtomicBool,
}

impl Patience {
    pub fn new(limit: Arc<dyn PauseLimit>) -> Self {
        Self {
            limit,
            time: Mutex::default(),
            is_over: AtomicBool::new(false),
        }
    }

    /// The time runs from now on, and not only from the first call that has to wait.
    pub async fn begin(&self) {
        let limit = self.limit.clone();
        let time = Box::pin(async move { limit.over().await });
        *self.time.lock().unwrap_or_else(PoisonError::into_inner) = Some(time);
        poll_fn(|context| {
            let _ = self.poll(context);
            Poll::Ready(())
        })
        .await;
    }

    /// Whether a call was given up because of it.
    pub fn is_over(&self) -> bool {
        self.is_over.load(Ordering::Acquire)
    }

    pub async fn within<T>(
        &self,
        call: impl Future<Output = Result<T, PlatformError>>,
    ) -> Result<T, StepError> {
        match before(poll_fn(|context| self.poll(context)), call).await {
            Some(answer) => Ok(answer?),
            None => {
                self.is_over.store(true, Ordering::Release);
                Err(failed("people waited too long for the point"))
            }
        }
    }

    fn poll(&self, context: &mut Context<'_>) -> Poll<()> {
        let mut time = self.time.lock().unwrap_or_else(PoisonError::into_inner);
        let Some(running) = time.as_mut() else {
            return Poll::Pending;
        };
        let is_over = running.as_mut().poll(context);
        if is_over.is_ready() {
            // It can be asked again, and stays over.
            *time = Some(Box::pin(poll_fn(|_| Poll::Ready(()))));
        }
        is_over
    }
}
