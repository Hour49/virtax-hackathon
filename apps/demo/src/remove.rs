//! Taking away what a run has made. By its label, so nothing without one is ever touched.

use crate::docker::{Docker, DockerError, Thing};
use crate::run::Run;
use std::time::Duration;

/// Docker can be busy with a thing, and another start may be removing the same one right now.
const ROUNDS: usize = 3;
const PAUSE: Duration = Duration::from_millis(500);

/// Removes everything of the runs that `goes` names, and looks again. The answer is what is still there then.
pub async fn remove(
    docker: &dyn Docker,
    goes: impl Fn(&Run) -> bool + Sync,
) -> Result<Vec<Thing>, DockerError> {
    let mut left = things(docker, &goes).await?;
    for round in 0..ROUNDS {
        if left.is_empty() {
            break;
        }
        if round > 0 {
            tokio::time::sleep(PAUSE).await;
        }
        for thing in &left {
            // Whatever it answers: the next look says what is true.
            let _ = docker.remove(thing).await;
        }
        left = things(docker, &goes).await?;
    }
    Ok(left)
}

async fn things(
    docker: &dyn Docker,
    goes: &(impl Fn(&Run) -> bool + Sync),
) -> Result<Vec<Thing>, DockerError> {
    let mut things = docker.labelled().await?;
    things.retain(|thing| goes(&thing.run));
    things.sort();
    Ok(things)
}
