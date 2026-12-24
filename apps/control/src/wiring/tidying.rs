//! The regular work on machines: unfinished operations end, idle forks sleep and old ones go away. Then
//! virtax is compared with the ledger, and what a crash left there is removed.

use crate::shell::work::{Stop, Work, WorkError};
use std::time::Duration;
use tokio::time::sleep;
use yours_core::Answer;
use yours_fleet::recover::{Pass, Recovery};

/// The first pass is at start and repairs what an earlier run left. Nobody has to wait for it: whoever
/// needs a machine that has an unfinished operation ends that operation first.
pub struct Tidying(pub Recovery);

impl Tidying {
    /// A guess. A private fork may be idle for some minutes (`yours_fleet::policy`), so one more is no great loss.
    pub const EVERY: Duration = Duration::from_secs(60);
}

/// Only kinds and IDs. A reason can repeat what virtax said, and that can repeat what a guest chose.
fn say(pass: &Pass) {
    for thing in &pass.removed {
        tracing::info!(?thing, "was left over, and is removed");
    }
    for machine in &pass.lost_machines {
        tracing::warn!(%machine, "virtax does not have this machine any more");
    }
    for point in &pass.lost_points {
        tracing::error!(%point, "virtax does not have this point any more, and it is needed");
    }
    for one in &pass.not_done {
        tracing::warn!(what = ?one.what, "not done, the next pass tries again");
    }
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
                say(&self.0.pass().await);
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
