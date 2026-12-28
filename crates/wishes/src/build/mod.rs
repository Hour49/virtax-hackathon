//! First half of a wish: sort it, ask the AI, test the check, apply, repair.

mod answer;
mod app;
mod blocks;
mod cards;
mod code;
mod frozen;
mod look;
#[cfg(test)]
mod more_tests;
mod okay;
mod owner_checks;
mod package;
mod question;
mod rebuild;
mod run;
mod steps;
#[cfg(test)]
mod tests;

pub use cards::{Card, Cards, MOST_CARDS, NoCard};
pub use frozen::FrozenCheck;
pub use okay::NotOkay;
pub use owner_checks::{Misses, OwnerChecks};
pub use package::{Package, Somebody};
pub use steps::LAST_TRY;

use crate::kind::{HasKind, Kind};
use crate::owner::ForOwner;
use answer::Known;
use question::Told;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fmt::Display;
use std::sync::Arc;
use steps::{Asked, Plan};
use yours_core::access::Role;
use yours_core::formats::Label;
use yours_core::formats::change::{Change, FilePath};
use yours_core::formats::check::Check;
use yours_core::formats::release::ContractVersion;
use yours_core::ids::{FamilyId, Hash, OperationId, PersonId, PointId, ReleaseId, VersionId};
use yours_core::operation::{
    NewOperation, Operation, OperationState, PlannedStep, Resume, Runner, Step, StepState,
};
use yours_core::ports::connections::{Connections, TestDatabases};
use yours_core::ports::fleet::Fleet;
use yours_core::ports::guest::{Dialer, Workspace};
use yours_core::ports::ledger::{Ledger, LedgerError};
use yours_core::ports::live::{LiveStore, ReleaseState};
use yours_core::ports::model::Model;
use yours_core::ports::system::Clock;
use yours_core::ports::updates::{ReleaseError, Releases};
use yours_core::ports::versions::Checks;
use yours_core::serves::AppVersion;
use yours_core::time::Time;
use yours_core::version::{MadeBy, WishState, WishWords};

/// All that the builder works with.
pub struct Ports {
    pub model: Arc<dyn Model>,
    pub checks: Arc<dyn Checks>,
    pub fleet: Arc<dyn Fleet>,
    /// The same as `store` and `release` find their databases with. A new test world has none before `connect`.
    pub connections: Arc<dyn Connections>,
    pub workspace: Arc<dyn Workspace>,
    pub dialer: Arc<dyn Dialer>,
    pub store: Arc<dyn LiveStore>,
    pub release: Arc<dyn ReleaseState>,
    pub ledger: Arc<dyn Ledger>,
    /// The owner's checks of the live release are in it, and the labels that it has renamed.
    pub releases: Arc<dyn Releases>,
    pub clock: Arc<dyn Clock>,
    /// The one of the whole program, or two could work on the same wish.
    pub runner: Arc<Runner>,
}

/// A wish keeps the ones that it began with.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Settings {
    pub model: String,
    pub max_answer_tokens: u32,
}

/// The caller makes both IDs, and takes the role from our own database.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NewWish {
    pub version: VersionId,
    pub family: FamilyId,
    pub author: PersonId,
    /// "Everything for this week" is another page for a pupil than for a parent.
    pub role: Role,
    pub words: WishWords,
    pub parent: AppVersion,
    /// When the person sent it.
    pub at: Time,
}

/// How a wish stands, for its page. Don't log it: `Debug` shows what the AI wrote.
#[derive(Debug, Clone, PartialEq)]
pub enum Look {
    Working {
        /// When the person sent it.
        since: Time,
        doing: Doing,
        /// 1 for the first try. "Is it okay?", the test and the code have `LAST_TRY` tries each.
        try_number: u8,
        /// `false`: a wish from before that question. Nobody has judged its words, so no page may say so.
        asks_if_okay: bool,
    },
    Ended(End),
}

/// What we do with an open wish now, or did last before our own side got into trouble.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Doing {
    /// Nobody has begun with it.
    Nothing,
    /// Before anything is built.
    AsksIfOkay,
    /// Also while the test is tried on the app without the wish.
    WritesTest,
    WritesCode,
    /// The test runs on the app with the wish, also without one of its blocks. Also while the AI says what it decided,
    /// and while we play that.
    RunsTest,
}

/// How a wish ended. Don't log it: `Debug` shows what the AI wrote.
#[derive(Debug, Clone, PartialEq)]
pub enum End {
    Checked(Box<Checked>),
    No(No),
}

/// A version that passed every check, twice. Nobody has approved it yet. Only this module can make one.
#[derive(Debug, Clone, PartialEq)]
// `#[non_exhaustive]` would let the rest of this crate make one.
#[expect(clippy::manual_non_exhaustive)]
pub struct Checked {
    pub check: Check,
    /// What the check tries, in the AI's words for the person.
    pub says: String,
    /// The new link on the first page, if the check has proved it for somebody with the role of the author (spec 04,
    /// "Where the new thing is"). It is the AI's text. `None`: we are not certain, so nobody is told where to look.
    pub look_at: Option<Label>,
    pub change: Change,
    /// Every changed file, as it is after the change.
    pub files: BTreeMap<FilePath, Hash>,
    pub made_by: MadeBy,
    /// The clean point of the build that the change was made for. Nothing starts from it.
    pub parent: PointId,
    /// The live one, and the one of the code below.
    pub release: ReleaseId,
    /// Blocks without which the check passes too.
    pub not_noticed: Vec<NotNoticed>,
    pub not_looked_at: Vec<u8>,
    /// What the AI decided and the words left open.
    pub cards: Cards,
    pub owner_checks: OwnerChecks,
    /// As in `Look::Working`.
    pub asks_if_okay: bool,
    _made_here: (),
}

/// A block, counted from 1, and the later ones that do not fit without it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NotNoticed {
    pub block: u8,
    pub file: FilePath,
    pub with: Vec<u8>,
}

/// Why a wish is not built. The text is what the person reads.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[serde(rename_all = "snake_case")]
pub enum No {
    /// An AI judged the words, and it can be wrong. Nothing was built.
    #[error("{why}")]
    NotOkay { why: NotOkay },
    #[error("The app can do this now. Look at \"{look_at}\".")]
    Already { look_at: Label },
    #[error("A wish can only use what you may see in the app.")]
    OtherPeople,
    #[error(
        "A wish can keep notes and ticks that only you see. It can't change what others see, or what \
         is already saved."
    )]
    SharedData,
    #[error(
        "A wish can't do something by itself while the app is closed. It can show it when you open a \
         page."
    )]
    AtATime,
    #[error(
        "A wish can't make something move or change by itself. Pages change only after a click."
    )]
    Scripts,
    #[error(
        "A wish can't reach anything outside the app, such as payments, e-mail or other websites."
    )]
    Outside,
    #[error("We only build what we can test, and we can't test how something looks yet.")]
    OnlyLooks,
    #[error("We found no change in your words. Write what you want to see or do.")]
    NoChange,
    #[error(
        "We found no way to test this wish, so we didn't build it. Write what you want to see, and on \
         which page."
    )]
    NoCheck,
    /// The last question about the test or the code got no answer, or one that was cut off, so nothing of that try was
    /// tested. A cut-off one can mean that the wish is too big for one answer. Then asking again can end in the same way.
    #[error("We asked the AI three times and got no answer that we could use. Please ask again.")]
    NoAnswer,
    #[error("We tried three times and it didn't work.")]
    NoCode,
    #[error("The app was updated while we worked on your wish. Please ask again.")]
    Updated,
    /// It was for a version from before the last update. Whoever asked can use another one by now, so the text says nothing
    /// about theirs.
    #[error("The app was updated before we could begin with your wish.")]
    WaitsForUpdate,
    /// `reason` is for the owner and the log. `why` is for neither: it can quote what the AI wrote.
    #[error("We can't finish this wish. The owner of the app has to look at it.")]
    Owner {
        /// Older rows don't have it.
        #[serde(default)]
        reason: ForOwner,
        why: String,
    },
}

/// The wish has not ended.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum NotYet {
    /// Our own side is in trouble. No try is used, and `Builder::go_on` continues. `why` is for the owner.
    #[error("We can't go on with your wish right now. It is kept.")]
    Later { why: String },
    #[error("We are working on your wish.")]
    Running,
    #[error("there is no such wish")]
    NoSuchWish,
    /// The text doesn't repeat the reason, which can quote a row: it is for the owner, as in `Later`.
    #[error("there is trouble with the ledger")]
    Ledger(#[from] LedgerError),
}

impl NotYet {
    /// This may go into a log. What was wrong before a `Later`, the log has heard already.
    #[must_use]
    pub fn kind(&self) -> Kind {
        match self {
            Self::Later { .. } => "it can't be built now",
            Self::Running => "somebody else works on it",
            Self::NoSuchWish => "nobody knows it",
            Self::Ledger(error) => error.kind(),
        }
    }
}

/// Makes a checked version from a sentence.
pub struct Builder {
    tools: Arc<Tools>,
    settings: Settings,
}

/// What every wish works with.
struct Tools {
    ports: Ports,
    /// The app in its first contract. Who its people are is the same in each.
    app: InContract,
    /// In the next contracts of an app package.
    later: Vec<InContract>,
    /// Those of the test worlds that the builder makes.
    databases: TestDatabases,
}

/// An app in one of its contracts.
struct InContract {
    /// `None`: the class app, which has all its contracts in one.
    number: Option<ContractVersion>,
    /// What the AI hears about the app besides its files.
    told: Told,
    /// With the names of the first release that has this contract. `Job::known` has those of the live one.
    known: Known,
}

impl InContract {
    fn of(package: Package) -> Result<Self, serde_json::Error> {
        Ok(Self {
            number: Some(package.number),
            known: Known::of(&package)?,
            told: Told::package(package),
        })
    }
}

impl Tools {
    fn in_contract(&self, number: ContractVersion) -> &InContract {
        let mut later = self.later.iter();
        let found = later.find(|one| one.number == Some(number));
        found.unwrap_or(&self.app)
    }

    /// The app as this release has it.
    async fn in_release(&self, release: &ReleaseId) -> Result<&InContract, ReleaseError> {
        // Then nobody has to read the release, which hashes the whole app.
        if self.later.is_empty() {
            return Ok(&self.app);
        }
        match self.ports.releases.release(release).await {
            Ok(release) => Ok(self.in_contract(release.contract)),
            // As in `known`: nobody has written the first release down.
            Err(ReleaseError::Missing) => Ok(&self.app),
            Err(error) => Err(error),
        }
    }
}

/// Why an answer cannot be used, for the AI's next try. Or why an app cannot, for the owner.
#[derive(Debug, PartialEq)]
struct NotUsable(String);

/// The kind of the operation that a wish is. Its ID is the text of the version ID.
const KIND: &str = "build-wish";

impl Builder {
    /// Reads the test school and the names of the app. Both are built in.
    pub fn new(ports: Ports, settings: Settings) -> Result<Self, serde_json::Error> {
        let app = InContract {
            number: None,
            told: Told::school()?,
            known: Known::read()?,
        };
        Ok(Self::with(ports, settings, app, Vec::new()))
    }

    /// For the app of a package, with one more `Package` for each next contract. It has no cards.
    pub fn for_package(
        ports: Ports,
        settings: Settings,
        package: Package,
        next: Vec<Package>,
    ) -> Result<Self, serde_json::Error> {
        let next = next.into_iter().map(InContract::of);
        let next = next.collect::<Result<_, _>>()?;
        Ok(Self::with(ports, settings, InContract::of(package)?, next))
    }

    fn with(ports: Ports, settings: Settings, app: InContract, later: Vec<InContract>) -> Self {
        let tools = Tools {
            databases: TestDatabases::new(ports.connections.clone()),
            ports,
            app,
            later,
        };
        Self {
            tools: Arc::new(tools),
            settings,
        }
    }

    /// Writes a wish down and does nothing else: first its row, then the operation. The same ID again changes
    /// nothing. After a crash in between there is a row without an operation: that is no wish.
    ///
    /// Whoever calls it lets the same wish in only one at a time.
    pub async fn take(&self, wish: NewWish) -> Result<(), NotYet> {
        let ledger = &self.tools.ports.ledger;
        let row = wish.row(WishState::Asked);
        let (new, steps) = self.plan(wish)?;
        if ledger.operation(&new.id).await?.is_some() {
            return Ok(());
        }
        // Half a wish may be written again. Any other row can be a version that somebody uses.
        let there = ledger.version(&row.id).await?;
        if let Some(there) = &there
            && (there.state != WishState::Asked || there.author != row.author)
        {
            return Err(later(&row.id, "another version has this ID"));
        }
        ledger.replace_version(there.as_ref(), &row).await?;
        let steps = steps.iter().map(|step| PlannedStep {
            name: step.name().to_owned(),
            state: StepState::Waiting,
        });
        let operation = Operation {
            id: new.id,
            kind: new.kind,
            input: new.input,
            steps: steps.collect(),
            state: OperationState::Open,
        };
        Ok(ledger.add_operation(&operation).await?)
    }

    /// How a wish stands. It only reads, and is in nobody's way: unlike `go_on`, it never works on the wish
    /// and never keeps somebody else from it.
    pub async fn look(&self, wish: &VersionId) -> Result<Look, NotYet> {
        look(&*self.tools.ports.ledger, wish).await
    }

    /// Takes a wish and works on it until it ends, or until our own side is in trouble. That takes
    /// minutes, so it needs a task of its own: dropping it with a page request is like a crash.
    pub async fn start(&self, wish: NewWish) -> Result<End, NotYet> {
        let (new, steps) = self.plan(wish)?;
        let wish = new.id.clone();
        let ended = self.tools.ports.runner.start(new, &steps).await;
        steps::end(&wish, Plan::Today, ended)
    }

    /// Every wish that was taken and has not ended, the oldest first. The program calls `go_on` for each of them:
    /// nothing else goes on with a wish after a crash.
    pub async fn waiting(&self) -> Result<Vec<VersionId>, LedgerError> {
        let open = self.tools.ports.ledger.open_operations().await?;
        let wishes = open.into_iter().filter(|one| one.kind == KIND);
        // `plan` made each of these IDs from the one of a version.
        let versions = wishes.filter_map(|one| VersionId::new(one.id.as_str()).ok());
        Ok(versions.collect())
    }

    /// Goes on after a crash or after `Later`. If the wish has ended, it only says how.
    pub async fn go_on(&self, wish: &VersionId) -> Result<End, NotYet> {
        let found = operation(&*self.tools.ports.ledger, wish).await?;
        let (id, plan) = (found.id, Plan::of(&found.steps));
        let asked = serde_json::from_value(found.input).map_err(|error| later(wish, error))?;
        let steps = plan.steps(&self.tools, asked);
        let runner = &self.tools.ports.runner;
        let ended = runner.resume(&id, &steps, Resume::Finish).await;
        steps::end(&id, plan, ended)
    }

    /// The operation of a new wish, and its steps.
    fn plan(&self, wish: NewWish) -> Result<(NewOperation, Vec<Box<dyn Step>>), NotYet> {
        let id = OperationId::new(wish.version.as_str());
        let id = id.map_err(|error| later(&wish.version, error))?;
        let settings = self.settings.clone();
        let asked = Asked { wish, settings };
        let input = serde_json::to_value(&asked);
        let new = NewOperation {
            input: input.map_err(|error| later(&id, error))?,
            id,
            kind: KIND.to_owned(),
        };
        Ok((new, Plan::Today.steps(&self.tools, asked)))
    }
}

/// `Builder::look`, for whoever has only the ledger.
pub async fn look(ledger: &dyn Ledger, wish: &VersionId) -> Result<Look, NotYet> {
    // The row comes first. After the operation, it could speak of what came after the end.
    let row = ledger.version(wish).await?;
    let operation = operation(ledger, wish).await?;
    Look::at(&operation, row.map(|row| row.state))
}

async fn operation(ledger: &dyn Ledger, wish: &VersionId) -> Result<Operation, NotYet> {
    let id = OperationId::new(wish.as_str()).map_err(|error| later(wish, error))?;
    let found = ledger.operation(&id).await?;
    let found = found.filter(|found| found.kind == KIND);
    found.ok_or(NotYet::NoSuchWish)
}

/// Whoever gets this has only a text, and nobody may log that, so the log hears the kind here.
fn later(wish: &impl Display, error: impl HasKind + ToString) -> NotYet {
    tracing::warn!(%wish, kind = error.kind(), "our own side is in trouble");
    let why = error.to_string();
    NotYet::Later { why }
}
