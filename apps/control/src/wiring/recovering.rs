//! Ends a copy or a switch that an earlier run left in the middle.

use crate::shell::work::{Stop, Work, WorkError};
use std::sync::Arc;
use std::time::Duration;
use tokio::time::sleep;
use yours_core::Answer;
use yours_updates::run::Updates;

/// The first pass is before anybody comes. If something is not over then, the pages stay closed as
/// long as they have to, and this goes on until it is.
pub struct Recovering(pub Arc<Updates>);

impl Recovering {
    /// A guess. Each pass asks virtax and the live database again.
    pub const EVERY: Duration = Duration::from_secs(60);

    /// `true`: nothing is cut off any more.
    pub async fn pass(&self) -> bool {
        let recovered = self.0.recover().await;
        if let Err(error) = &recovered {
            tracing::error!(%error, "an update is not recovered");
        }
        recovered.is_ok()
    }
}

impl Work for Recovering {
    fn name(&self) -> &'static str {
        "recovering"
    }

    fn run<'a>(&'a self, mut stop: Stop) -> Answer<'a, (), WorkError> {
        Box::pin(async move {
            loop {
                tokio::select! {
                    biased;
                    () = stop.asked() => return Ok(()),
                    () = sleep(Self::EVERY) => {}
                }
                if self.pass().await {
                    return Ok(());
                }
            }
        })
    }
}
