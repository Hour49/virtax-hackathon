//! The fleet's regular work: unfinished operations end, idle forks sleep and old ones go away.

use crate::shell::work::{Stop, Work, WorkError};
use std::sync::Arc;
use std::time::Duration;
use tokio::time::sleep;
use yours_core::Answer;
use yours_fleet::machines::MachineFleet;

/// The first pass is at start and repairs what an earlier run left. Nobody has to wait for it: whoever
/// needs a machine that has an unfinished operation ends that operation first.
pub struct Tidying(pub Arc<MachineFleet>);

impl Tidying {
    /// A guess. A fork may be idle for ten minutes, so a minute more or less is no loss.
    pub const EVERY: Duration = Duration::from_secs(60);
}

impl Work for Tidying {
    fn name(&self) -> &'static str {
        "tidying"
    }

    /// A failure is no reason to end: after some restarts the work would be given up for good, and
    /// virtax can be away for longer than that.
    fn run<'a>(&'a self, mut stop: Stop) -> Answer<'a, (), WorkError> {
        Box::pin(async move {
            while !stop.is_asked() {
                if let Err(error) = self.0.tidy().await {
                    tracing::warn!(work = self.name(), %error, "tidying failed, the next pass tries again");
                }
                tokio::select! {
                    biased;
                    () = stop.asked() => break,
                    () = sleep(Self::EVERY) => {}
                }
            }
            Ok(())
        })
    }
}
