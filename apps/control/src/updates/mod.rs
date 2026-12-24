//! An update that the owner has begun goes on by itself (spec 05, "Who calls the run").

use crate::shell::work::{Stop, Work, WorkError};
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;
use yours_core::Answer;
use yours_core::ids::{ReleaseId, UpdateId};
use yours_core::ports::ledger::{Ledger, LedgerError};
use yours_core::ports::system::Clock;
use yours_core::time::Time;
use yours_core::version::UpdateState;
use yours_updates::run::{How, NotBegun, NotDone, Now, OwnerSays, Question, Updates};

/// The pause after the first "not now". Each one after it is twice as long. (guess)
pub const FIRST_PAUSE: Duration = Duration::from_secs(5);
/// No pause is longer. (guess)
pub const LONGEST_PAUSE: Duration = Duration::from_secs(5 * 60);
/// How often it looks at the clock during a pause.
pub const LOOK: Duration = Duration::from_secs(1);

/// The run of an update, as this work sees it. `Connected` is the real one.
pub trait Run: Send + Sync {
    /// The state of the update that is not cleared up yet. `None`: there is none.
    fn state(&self) -> Answer<'_, Option<UpdateState>, LedgerError>;
    fn begin<'a>(&'a self, to: &'a ReleaseId) -> Answer<'a, UpdateId, NotBegun>;
    fn go_on(&self) -> Pin<Box<dyn Future<Output = Now> + Send + '_>>;
    fn owner_says<'a>(&'a self, answer: &'a OwnerSays) -> Answer<'a, (), NotDone>;
    fn go_without_the_owner(&self) -> Answer<'_, (), NotDone>;
    fn stop<'a>(&'a self, why: &'a str) -> Answer<'a, (), NotDone>;
}

pub struct Connected {
    pub updates: Arc<Updates>,
    pub ledger: Arc<dyn Ledger>,
}

impl Run for Connected {
    fn state(&self) -> Answer<'_, Option<UpdateState>, LedgerError> {
        Box::pin(async {
            let all = self.ledger.updates().await?;
            let open = all.into_iter().find(|one| !one.cleared_up);
            Ok(open.map(|one| one.state))
        })
    }

    fn begin<'a>(&'a self, to: &'a ReleaseId) -> Answer<'a, UpdateId, NotBegun> {
        Box::pin(self.updates.begin(to))
    }

    fn go_on(&self) -> Pin<Box<dyn Future<Output = Now> + Send + '_>> {
        Box::pin(self.updates.go_on())
    }

    fn owner_says<'a>(&'a self, answer: &'a OwnerSays) -> Answer<'a, (), NotDone> {
        Box::pin(self.updates.owner_says(answer))
    }

    fn go_without_the_owner(&self) -> Answer<'_, (), NotDone> {
        Box::pin(self.updates.go_without_the_owner())
    }

    fn stop<'a>(&'a self, why: &'a str) -> Answer<'a, (), NotDone> {
        Box::pin(self.updates.stop(why))
    }
}

/// What the owner sees of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Standing {
    /// No update is going on, and none has ended since the program started.
    Nothing,
    /// A piece of work is running. Also right after the start, before the run was asked.
    Works,
    WaitsForOwner {
        questions: Vec<Question>,
    },
    /// Our own failure, or the platform's. Nothing was decided.
    TriesAgain {
        why: String,
        at: Time,
    },
    Over {
        update: UpdateId,
        how: How,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum NotStopped {
    #[error(transparent)]
    NotDone(#[from] NotDone),
    /// Look at the update after the next start: the stop may have been done or not.
    #[error("the program ends")]
    ProgramEnds,
}

/// One for the whole program. The owner's page calls it, and it is background work too.
pub struct OwnersUpdate {
    run: Arc<dyn Run>,
    #[expect(dead_code, reason = "the work is not built yet")]
    clock: Arc<dyn Clock>,
}

impl OwnersUpdate {
    pub fn new(run: Arc<dyn Run>, clock: Arc<dyn Clock>) -> Self {
        Self { run, clock }
    }

    pub fn standing(&self) -> Standing {
        Standing::Works
    }

    /// Whoever calls this or one of the others makes sure before that it is the owner who asks.
    pub async fn begin(&self, to: &ReleaseId) -> Result<UpdateId, NotBegun> {
        self.run.begin(to).await
    }

    pub async fn owner_says(&self, answer: &OwnerSays) -> Result<(), NotDone> {
        self.run.owner_says(answer).await
    }

    pub async fn go_without_the_owner(&self) -> Result<(), NotDone> {
        self.run.go_without_the_owner().await
    }

    /// It is done also if this future is dropped after its first poll.
    pub async fn stop(&self, why: &str) -> Result<(), NotStopped> {
        Ok(self.run.stop(why).await?)
    }
}

impl Work for OwnersUpdate {
    fn name(&self) -> &'static str {
        "update"
    }

    fn run<'a>(&'a self, _: Stop) -> Answer<'a, (), WorkError> {
        Box::pin(async { Ok(()) })
    }
}
