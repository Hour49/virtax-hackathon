//! Opening a wish to others, trying it, and saying yes or no to it (spec 13).
//!
//! Each click is one write that names what it has read: to `SharedWish::open`, or to the row of a person. So nothing here
//! can be left half done, and no operation is needed.

use crate::approval::Click;
use crate::joins::{Ports, Stands};
use crate::not_built;
use crate::opening::{NotOffered, NotOpened, Standing};
use yours_core::ids::{BuildHash, Epoch, FamilyId, PersonId, VersionId};
use yours_core::time::Time;
use yours_core::version::{VersionRecord, WishWords};

/// One line of "Use it too?".
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Offer {
    pub version: VersionId,
    pub author: PersonId,
    pub words: WishWords,
}

/// All that the page needs before a yes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Trying {
    pub version: VersionId,
    pub author: PersonId,
    pub words: WishWords,
    /// The page sends it back with the answer, so that an old page can't answer a later trial.
    pub epoch: Epoch,
    pub until: Time,
}

/// One entry of the owner's page.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub family: FamilyId,
    /// The current version, with its change and its build. `None`: there is none, for example after an update.
    pub version: Option<VersionRecord>,
    pub author: PersonId,
    pub words: WishWords,
    pub standing: Standing,
    /// How many use it now, without its author.
    pub used_by: usize,
    /// How many of them use a build that no owner has said yes to: after an update, all who came along.
    pub unread_by: usize,
}

/// The text is what the person reads. `why` is for the log.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Problem {
    /// Also for a version that is somebody else's, if only its author may do this.
    #[error("there is no such version")]
    NoSuchVersion,
    #[error(transparent)]
    NotOffered(#[from] NotOffered),
    #[error(transparent)]
    NotOpened(#[from] NotOpened),
    /// It is built on another wish, or not kept, or can't start, or is made for another release.
    #[error("Others can't use this change.")]
    CannotBeOffered,
    #[error("The owner of the app has taken this change back.")]
    TakenBack,
    #[error("You are trying another version. Say yes or no to it first.")]
    OtherTrial,
    #[error("You saved too much with this version. Delete something, then say yes again.")]
    TooManyRecords,
    /// Our own side is in trouble. A second click finds out what became of the first one.
    #[error("We can't do this right now. Please try again in a minute.")]
    Later { why: String },
}

/// The program has one of it. It keeps nothing in memory, and each call may be dropped at any moment.
pub struct Openings {
    _ports: Ports,
    _owners: Vec<PersonId>,
}

impl Openings {
    pub fn new(ports: Ports, owners: Vec<PersonId>) -> Self {
        Self {
            _ports: ports,
            _owners: owners,
        }
    }

    /// "Let others use it too": the author's yes to showing their name and their sentence.
    pub async fn share(&self, _author: &PersonId, _version: &VersionId) -> Result<(), Problem> {
        not_built()
    }

    /// The author stops it. Nobody new, and whoever uses it keeps it.
    pub async fn stop(&self, _author: &PersonId, _version: &VersionId) -> Result<(), Problem> {
        not_built()
    }

    /// How a wish of this author stands. `None`: they have no such wish.
    pub async fn standing(
        &self,
        _author: &PersonId,
        _version: &VersionId,
    ) -> Result<Option<Standing>, Problem> {
        not_built()
    }

    /// The owner's yes to exactly the build of the click.
    pub async fn open(&self, _click: &Click, _family: &FamilyId) -> Result<(), Problem> {
        not_built()
    }

    /// Any owner, at any time, also for their own wish. It is final. Everybody but the author gets the normal app at their
    /// next page: the router asks for it (`choice::may_return` too), so nobody is moved here.
    pub async fn take_back(&self, _by: &PersonId, _family: &FamilyId) -> Result<(), Problem> {
        not_built()
    }

    /// For the owner's page: every wish that was ever offered, the oldest first.
    pub async fn list(&self, _owner: &PersonId) -> Result<Vec<Entry>, Problem> {
        not_built()
    }

    /// Everything that this person could try now. It only reads.
    pub async fn offers(&self, _person: &PersonId) -> Result<Vec<Offer>, Problem> {
        not_built()
    }

    /// "Try it". If they are trying it already, that trial goes on. After the start it looks again, and if the version is not
    /// offered any more, the trial ends.
    pub async fn start(&self, _person: &PersonId, _version: &VersionId) -> Result<Trying, Problem> {
        not_built()
    }

    /// What this person tries now, if it is somebody else's wish. It only reads. Also if it is not open any more: they still
    /// have to say no to it.
    pub async fn trying(&self, _person: &PersonId) -> Result<Option<Trying>, Problem> {
        not_built()
    }

    /// The first answer counts, and a yes after the time counts as none. If it is not offered any more, the yes is refused with
    /// the reason, the trial goes on, and a no ends it. `Joined` means that the ledger knows it, too.
    pub async fn yes(
        &self,
        _person: &PersonId,
        _version: &VersionId,
        _epoch: Epoch,
    ) -> Result<Stands, Problem> {
        not_built()
    }

    pub async fn no(
        &self,
        _person: &PersonId,
        _version: &VersionId,
        _epoch: Epoch,
    ) -> Result<Stands, Problem> {
        not_built()
    }
}

/// The build of a click, for the page.
pub fn build_of(entry: &Entry) -> Option<&BuildHash> {
    let version = entry.version.as_ref()?;
    version.build.as_ref().map(|build| &build.hash)
}
