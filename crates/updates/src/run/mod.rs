//! The whole update, from the copy to the clearing up (spec 05, "The run").
//!
//! `Updates::go_on` does one piece of work and says how it stands. Its only state is the update's row in
//! the ledger, so a restart goes on where the last program ended. What each piece writes down before it
//! acts is in the spec.
//!
//! **Rules that hold in every piece:**
//! - Before the switch, live people notice nothing but the short pause of the copy.
//! - `plan::work` says what comes next. The run never decides itself that something has passed.
//! - A try, each go at it and a round of tests are stored before they begin.
//! - "We don't know" is never a pass, and never costs a try. The rounds and the goes have a limit.
//! - A failure of our own costs nobody their version: its round or go is given back before `go_on` answers.
//!   If the version can have caused it, a look at the plain new app says whose it was.
//! - The owner is asked first. An old version that nobody needs after a yes is tested last, and a yes ends that.
//! - Whoever saves during the tests is tested again in a new copy, before the tests are over and never later.
//! - Only the live database says which release is live. The run asks it before every switch.

pub(crate) mod asking;
mod clear;
mod itself;
mod look;
pub(crate) mod new_app;
mod old_version;
mod proof;
mod record;
mod results;
mod rounds;
mod since;
mod speed;
mod switching;
mod tries;
mod used;
pub(crate) mod worlds;

use crate::copy::{Copier, Recovered};
use crate::pause::OnePause;
use crate::plan::{
    Doubt, Event, Refused, TreeError, VersionEvent, Versions, Work, doubt, new_update,
    waits_for_the_owner, work,
};
use crate::switch::{Ended, Switcher};
use futures_util::lock::Mutex;
use old_version::OldTest;
use record::{Alone, Going, Halt, after, not_now};
pub use results::{AfterFailure, Asks, OldVersionCan, Stands};
use rounds::{MOST_WORLDS, Round};
use std::collections::BTreeSet;
use std::sync::Arc;
use yours_core::ids::{BuildHash, PersonId, ReleaseId, UpdateId, VersionId};
use yours_core::ports::fleet::{Fleet, FleetError};
use yours_core::ports::kept_pages::KeptPages;
use yours_core::ports::ledger::{Ledger, LedgerError};
use yours_core::ports::live::{LiveStore, ReleaseState, StoreError};
use yours_core::ports::system::{Clock, Ids};
use yours_core::ports::updates::{
    BuildAgain, FourWay, OldWithNew, RecordsOfPeople, ReleaseError, Releases,
};
use yours_core::ports::versions::{Checks, LastFailure, Observations};
use yours_core::serves::World;
use yours_core::version::{OwnerAnswer, Try, UpdateRecord, UpdateState};

/// What the run works with. The copier and the switcher share one `OnePause`.
#[derive(Clone)]
pub struct Parts {
    pub ledger: Arc<dyn Ledger>,
    pub live: Arc<dyn LiveStore>,
    pub release: Arc<dyn ReleaseState>,
    pub fleet: Arc<dyn Fleet>,
    pub releases: Arc<dyn Releases>,
    pub build: Arc<dyn BuildAgain>,
    pub checks: Arc<dyn Checks>,
    pub four_way: Arc<dyn FourWay>,
    pub records: Arc<dyn RecordsOfPeople>,
    pub old_with_new: Arc<dyn OldWithNew>,
    /// For the look at the plain new app: is our server quick enough now?
    pub observations: Arc<dyn Observations>,
    /// What the owner looks at before an answer.
    pub kept: Arc<dyn KeptPages>,
    pub copier: Arc<Copier>,
    pub switcher: Arc<Switcher>,
    pub clock: Arc<dyn Clock>,
    pub ids: Arc<dyn Ids>,
    /// The addresses of all pages of the app, without a query. The owner writes them down. A version chooses
    /// its own addresses, so the reason for the next try names no other one.
    pub known_pages: BTreeSet<String>,
}

/// How an update stands after one piece of work.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Now {
    /// No update is going on.
    NoUpdate,
    /// Call `go_on` again.
    GoOn,
    /// Everything else is done. It goes on after `owner_says` for each of them, or after
    /// `go_without_the_owner`.
    WaitsForOwner(Vec<Question>),
    /// Our own failure, or the platform's. Nothing was decided. Call `go_on` again later.
    NotNow { why: String },
    /// Nothing of its tests is left, and another update may begin.
    Over { update: UpdateId, how: How },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum How {
    /// The new release is live.
    Switched,
    /// Nobody was moved.
    Stopped { why: String },
}

/// A page of the wish looks different, and the owner sees both side by side. Or its check passes without the wish
/// too, so it proves nothing (`plan::doubt`). All else fits.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Question {
    /// The one that people use now.
    pub version: VersionId,
    pub new: VersionId,
    pub build: BuildHash,
}

/// Whoever asks makes sure before that `by` is the owner.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OwnerSays {
    /// As in the question.
    pub version: VersionId,
    pub build: BuildHash,
    pub by: PersonId,
    pub is_fine: bool,
    /// Something could not be shown, and the yes is to that too. A no never has it.
    pub also_unseen: bool,
}

/// No update has begun.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum NotBegun {
    /// Another call is working. Try again.
    #[error("another call is working on an update")]
    Busy,
    #[error("the update {0} is not cleared up yet")]
    OtherUpdate(UpdateId),
    #[error("this release is live already")]
    AlreadyLive,
    /// Its database changes lead from another release than the live one.
    #[error("the release follows {previous}, and {live} is live")]
    Follows {
        previous: ReleaseId,
        live: ReleaseId,
    },
    /// It has no release before it, so it is only for a first installation.
    #[error("the release is for a first installation, and {live} is live")]
    FollowsNone { live: ReleaseId },
    /// The comparison could never have all its worlds, and the update would wait for ever.
    #[error(
        "an update needs {needs_mib} MiB of memory at the same time, and the server has {there_mib} MiB"
    )]
    NoRoom { needs_mib: u64, there_mib: u64 },
    /// Nobody knows how much room there is.
    #[error(transparent)]
    Fleet(#[from] FleetError),
    #[error(transparent)]
    Release(#[from] ReleaseError),
    #[error(transparent)]
    Ledger(#[from] LedgerError),
    #[error(transparent)]
    Store(#[from] StoreError),
}

/// Nothing changed.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum NotDone {
    /// A piece of work is running. Try again when it is over.
    #[error("another call is working on the update")]
    Busy,
    #[error("no update is going on")]
    NoUpdate,
    #[error(transparent)]
    Refused(#[from] Refused),
    #[error(transparent)]
    Versions(#[from] TreeError),
    #[error(transparent)]
    Ledger(#[from] LedgerError),
    #[error(transparent)]
    Store(#[from] StoreError),
}

/// Something that was cut off could not be ended. Call it again before anybody is let in.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("an update that was cut off is not ended yet: {why}")]
pub struct NotRecovered {
    pub why: String,
}

const MIB: u64 = 1 << 20;

/// Use one for the whole program.
pub struct Updates {
    parts: Parts,
    /// One call works at a time.
    busy: OnePause,
    /// One store of the update's row at a time (`record`).
    row: Mutex<()>,
    old_test: OldTest,
}

impl Updates {
    pub fn new(parts: Parts) -> Self {
        Self {
            parts,
            busy: OnePause::default(),
            row: Mutex::default(),
            old_test: OldTest::default(),
        }
    }

    /// Writes down that the live release is to be replaced by this one. Nothing else happens before
    /// `go_on`. The release has to be readable and to follow the live one, no other update may be there that
    /// is not cleared up, and there has to be room for its tests.
    pub async fn begin(&self, to: &ReleaseId) -> Result<UpdateId, NotBegun> {
        let _busy = self.busy.take().ok_or(NotBegun::Busy)?;
        if let Some(other) = self.going_on().await? {
            return Err(NotBegun::OtherUpdate(other.id));
        }
        let live = self.parts.release.live(&World::Live).await?.release;
        if live == *to {
            return Err(NotBegun::AlreadyLive);
        }
        let release = self.parts.releases.release(to).await?;
        match release.previous {
            Some(previous) if previous == live => {}
            Some(previous) => return Err(NotBegun::Follows { previous, live }),
            None => return Err(NotBegun::FollowsNone { live }),
        }
        if release.owner_checks.is_empty() {
            let why = "it has no owner's check".to_owned();
            return Err(ReleaseError::Damaged { why }.into());
        }
        let room = self.parts.fleet.free_room().await?;
        let (needs, there) = (room.taken_by(MOST_WORLDS), room.with_idle());
        if there < needs {
            return Err(NotBegun::NoRoom {
                needs_mib: needs.div_ceil(MIB),
                there_mib: there / MIB,
            });
        }
        let update = new_update(UpdateId::random(&*self.parts.ids), live, to.clone());
        self.parts.ledger.replace_update(None, &update).await?;
        Ok(update.id)
    }

    /// For every start of the program, before anybody is let in: the router's gate is closed then, and
    /// opens here. It ends a copy and a switch that were cut off, in this order, and removes the test
    /// worlds of the update that is going on. It goes on with nothing.
    pub async fn recover(&self) -> Result<(), NotRecovered> {
        let busy = self.busy.take();
        let _busy = busy.ok_or_else(|| not_recovered("another call is working"))?;
        self.end_what_was_cut_off().await.map(|_| ())
    }

    /// Does one piece of work, and first what `recover` does. Dropping the future is the same as a crash.
    /// While another call is working, the answer is `NotNow`.
    pub async fn go_on(&self) -> Now {
        let Some(_busy) = self.busy.take() else {
            let why = "another call is working on the update".to_owned();
            return Now::NotNow { why };
        };
        match self.next_piece().await {
            Ok(now) => now,
            Err(Halt::NotNow(why) | Halt::Unclear(why) | Halt::Stop(why)) => Now::NotNow { why },
        }
    }

    /// The piece of work that is running keeps people waiting now: it takes a copy or switches. Let it go on at least
    /// until that is over. It changes only while `go_on` is polled.
    pub fn is_pausing(&self) -> bool {
        self.parts.copier.is_pausing()
    }

    /// A copy or a switch has begun and is not over, so people may wait for their page, or to save. Only `go_on` and
    /// `recover` let them in. Ask it after `NotNow`.
    pub async fn keeps_people_waiting(&self) -> Result<bool, LedgerError> {
        let open = self.parts.ledger.open_operations().await?;
        let kinds = [crate::copy::KIND, crate::switch::KIND];
        Ok(open.iter().any(|one| kinds.contains(&one.kind.as_str())))
    }

    /// The owner's answer to a question, also while a piece of work is running. A "no" makes this try fail, and
    /// the next one gets the reason, unless its check proves nothing: then there is no next one. It may be changed
    /// until the tests are over.
    pub async fn owner_says(&self, answer: &OwnerSays) -> Result<(), NotDone> {
        let (alone, mut going) = self.for_the_owner().await?;
        let id = &answer.version;
        let says = VersionEvent::OwnerSays {
            build: answer.build.clone(),
            answer: OwnerAnswer {
                by: answer.by.clone(),
                is_fine: answer.is_fine,
                also_unseen: answer.also_unseen,
            },
        };
        let mut events = vec![Event::Version(id.clone(), says)];
        let row = going.record.versions.get(id);
        if let (false, Some((row, tries))) = (
            answer.is_fine,
            row.and_then(|row| Some((row, row.tries.as_ref()?))),
        ) {
            let why = match doubt(row) {
                Some(Doubt::Check) => {
                    "its check does not show whether it works, and the owner left it behind"
                }
                Some(Doubt::CheckAndPage) => {
                    "its check does not show whether it works, a page looks different from before or a list is read \
                     in smaller pieces, and the owner left it behind"
                }
                // To what they only read, there is no "no": `apply` refuses it.
                Some(Doubt::Page | Doubt::NobodySaw) | None => {
                    "a page looks different from before, or a list is read in smaller pieces, and the owner did not \
                     want that"
                }
            };
            let why = LastFailure::OtherTest {
                why: why.to_owned(),
            };
            let number = tries.number;
            events.push(Event::Version(
                id.clone(),
                VersionEvent::TryFails { number, why },
            ));
        }
        let next = after(&going, &events)?;
        // The next try can have begun to remove it without being stored.
        if !self.has_its_build(&next, id).await? {
            return Err(Refused::OtherBuild.into());
        }
        Ok(self.store(&alone, &mut going, next).await?)
    }

    /// The owner does not want to answer now. The people of these versions stay on the old one if it is
    /// safe, and otherwise get the main app. It is refused while tests are still going on. If somebody has saved
    /// something since the copy, `go_on` tests that first, and asks the owner nothing more.
    pub async fn go_without_the_owner(&self) -> Result<(), NotDone> {
        let _busy = self.busy.take().ok_or(NotDone::Busy)?;
        let (alone, mut going) = self.for_the_owner().await?;
        let is_open = |one: Work| match one {
            Work::Build { version, .. }
            | Work::Test { version, .. }
            | Work::TestOldVersion { version, .. } => Some(version),
            Work::AskOwner { .. } => None,
        };
        let all = work(&going.record, &going.versions).into_iter();
        let open: Vec<_> = all.filter_map(is_open).collect();
        if !open.is_empty() {
            return Err(Refused::StillTesting(open).into());
        }
        let events = match self.saved_since(&going).await {
            Ok(Some(saved)) => vec![Event::WithoutTheOwner, saved],
            Ok(None) => vec![Event::Tested {
                without_the_owner: true,
            }],
            // The next piece looks again.
            Err(_) => vec![Event::WithoutTheOwner],
        };
        let next = after(&going, &events)?;
        Ok(self.store(&alone, &mut going, next).await?)
    }

    /// The owner calls the update off, as long as the switch has not begun. `go_on` clears up after it.
    pub async fn stop(&self, why: &str) -> Result<(), NotDone> {
        let _busy = self.busy.take().ok_or(NotDone::Busy)?;
        let record = self.going_on().await?.ok_or(NotDone::NoUpdate)?;
        self.stops(&mut Going::without_versions(record)?, why).await
    }

    /// The owner answers only while versions are tested: after that, everybody's place is fixed.
    async fn for_the_owner(&self) -> Result<(Alone<'_>, Going), NotDone> {
        let alone = self.alone().await;
        let record = self.going_on().await?.ok_or(NotDone::NoUpdate)?;
        if record.state != UpdateState::Migrated {
            return Err(Refused::WrongState(record.state).into());
        }
        let versions = self.versions(&record).await?;
        Ok((alone, Going::new(record, versions)))
    }

    /// Both are tried, whatever comes of the other one: the copy keeps people from saving, and the switch
    /// from everything. The answer is the update that is going on.
    async fn end_what_was_cut_off(&self) -> Result<Option<UpdateRecord>, NotRecovered> {
        let copy = match self.parts.copier.recover().await {
            Ok(Recovered::Nothing | Recovered::Ended) => Ok(()),
            Ok(Recovered::NotOver { step, why }) => Err(format!("the copy, at {step:?}: {why}")),
            Err(error) => Err(format!("the copy: {error}")),
        };
        let went_back = match self.parts.switcher.recover().await {
            Ok(None | Some(Ended::NewRelease | Ended::PutOff { .. })) => Ok(None),
            Ok(Some(Ended::OldRelease { why })) => Ok(Some(why)),
            Ok(Some(Ended::NotOver { step, why })) => {
                Err(format!("the switch, at {step:?}: {why}"))
            }
            Err(error) => Err(format!("the switch: {error}")),
        };
        copy.map_err(not_recovered)?;
        let went_back = went_back.map_err(not_recovered)?;
        let Some(record) = self.going_on().await.map_err(not_recovered)? else {
            return Ok(None);
        };
        let retired = self.retire_worlds(&record.id).await;
        retired.map_err(not_recovered)?;
        let why = went_back.unwrap_or_else(|| "the switch did not happen".to_owned());
        let record = self.says_why(record, &why).await;
        record.map(Some).map_err(not_recovered)
    }

    async fn next_piece(&self) -> Result<Now, Halt> {
        let Some(record) = self.end_what_was_cut_off().await.map_err(not_now)? else {
            return Ok(Now::NoUpdate);
        };
        let versions = match record.state {
            UpdateState::Migrated | UpdateState::VersionsTested | UpdateState::Ready => {
                self.versions(&record).await.map_err(not_now)?
            }
            UpdateState::Planned
            | UpdateState::Copied
            | UpdateState::Switching
            | UpdateState::Done
            | UpdateState::Stopped => Versions::new([].into()).map_err(not_now)?,
        };
        let mut going = Going::new(record, versions);
        let done = match going.record.state {
            UpdateState::Planned => self.copy(&mut going).await,
            UpdateState::Copied => self.test_new_app(&mut going).await,
            UpdateState::Migrated => match self.next_version(&mut going).await {
                Ok(now) => return Ok(now),
                Err(halt) => Err(halt),
            },
            UpdateState::VersionsTested => self.prepare(&mut going).await,
            UpdateState::Ready => self.switch(&mut going).await,
            UpdateState::Switching => Err(not_now("the switch is not over")),
            UpdateState::Done | UpdateState::Stopped => return self.clear_up(&mut going).await,
        };
        match done {
            Ok(()) => {}
            Err(Halt::Stop(why)) => self.stops(&mut going, &why).await.map_err(not_now)?,
            Err(halt @ (Halt::NotNow(_) | Halt::Unclear(_))) => return Err(halt),
        }
        Ok(Now::GoOn)
    }

    /// The first thing that `plan::work` names, and last of all the tests of old versions that nobody needs after
    /// a yes. `go_on` says that it waits for the owner when nothing else is left. Without a question, whoever has
    /// saved something since the copy is tested again before the tests are over.
    async fn next_version(&self, going: &mut Going) -> Result<Now, Halt> {
        self.newest_copy(going).await?;
        let mut questions = Vec::new();
        let mut all = work(&going.record, &going.versions);
        all.sort_by_key(|one| match one {
            Work::TestOldVersion { version, .. } => {
                waits_for_the_owner(&going.record, &going.versions, version)
            }
            Work::Build { .. } | Work::Test { .. } | Work::AskOwner { .. } => false,
        });
        for one in all {
            let done = match one {
                Work::Build {
                    version,
                    parent,
                    number,
                } => {
                    let parent = parent.as_ref();
                    self.one_try(going, &version, parent, number).await
                }
                Work::Test {
                    version,
                    build,
                    parts,
                    records_of,
                } => {
                    let round = Round {
                        version,
                        build,
                        parts,
                        records_of,
                    };
                    self.round(going, &round).await
                }
                Work::TestOldVersion { version, build } => {
                    self.test_old_version(going, &version, &build).await
                }
                Work::AskOwner { version, .. } => {
                    questions.extend(question(&going.record, &version));
                    continue;
                }
            };
            return done.map(|()| Now::GoOn);
        }
        if !questions.is_empty() {
            return Ok(Now::WaitsForOwner(questions));
        }
        let event = match self.saved_since(going).await? {
            Some(saved) => saved,
            None => Event::Tested {
                without_the_owner: going.record.without_the_owner,
            },
        };
        let told = self.tell(going, &[event]).await;
        told.map(|()| Now::GoOn).map_err(not_now)
    }
}

/// About the last build of this version.
fn question(record: &UpdateRecord, version: &VersionId) -> Option<Question> {
    let tries = record.versions.get(version)?.tries.as_ref()?;
    match &tries.last {
        Try::Built(new) => Some(Question {
            version: version.clone(),
            new: new.version.clone(),
            build: new.build.clone(),
        }),
        Try::Running | Try::NotUsable => None,
    }
}

fn not_recovered(why: impl ToString) -> NotRecovered {
    let why = why.to_string();
    NotRecovered { why }
}
