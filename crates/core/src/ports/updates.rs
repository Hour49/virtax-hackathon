//! What the run of an update asks for and does not do itself. `apps/control` connects the sides.

use crate::Answer;
use crate::files::MadeOf;
use crate::formats::check::{Check, SavedCheck};
use crate::formats::release::{
    AppSource, ContractVersion, LabelRename, Migration, RenamedOperation,
};
use crate::ids::{FamilyId, PersonId, ReleaseId, UpdateId, VersionId};
use crate::ports::fleet::TestWorld;
use crate::ports::kept_pages::Differs;
use crate::ports::live::StoreError;
use crate::ports::versions::{CheckError, LastFailure};
use crate::serves::AppVersion;
use crate::version::{Build, BuiltOn, NotSeen, OldVersionSafety, Verdict, VersionRecord};
use std::collections::BTreeSet;

pub use crate::version::How;

/// Releases that are ready to be read. The ledger has only their IDs, and after a restart the run needs
/// the rest again.
pub trait Releases: Send + Sync {
    fn release<'a>(&'a self, id: &'a ReleaseId) -> Answer<'a, NewRelease, ReleaseError>;
}

/// A release never changes, so asking twice gives the same.
#[derive(Debug, Clone, PartialEq)]
pub struct NewRelease {
    pub id: ReleaseId,
    /// The one that it was made to replace: its database changes lead from there. None if it is only for a
    /// first installation.
    pub previous: Option<ReleaseId>,
    pub app: AppSource,
    /// The database changes, in order.
    pub migrations: Vec<Migration>,
    /// The owner's checks of the plain new app, and never none.
    pub owner_checks: Vec<Check>,
    /// The data contract that its app uses.
    pub contract: ContractVersion,
    /// Older contracts that old versions of the app may still use with its data.
    pub keeps: Vec<ContractVersion>,
    /// What has another name than in the release before. A person has read each one, or the contract of a package says it.
    pub renames: Vec<RenamedOperation>,
    /// The labels that have another text than in the release before. A person has read each one.
    pub label_renames: Vec<LabelRename>,
    /// The addresses of pages that go on without an end, such as a calendar, without a query. The owner writes them
    /// down beside the release. Whoever looks around turns such a page once, and no further.
    pub endless_pages: BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ReleaseError {
    #[error("there is no such release")]
    Missing,
    #[error("the release cannot be used: {why}")]
    Damaged { why: String },
    #[error("the release cannot be read now: {why}")]
    Failed { why: String },
}

/// Every "yes" is given in the live database first, and then written into the ledger. In between, the
/// ledger does not know it. `wishes` does this, and the switch asks for it.
pub trait OpenYeses: Send + Sync {
    /// Writes down each yes that the ledger does not know yet: the version is `Accepted` then. It touches
    /// no machine. Doing it again changes nothing.
    ///
    /// The switch calls it when nobody can say yes any more, and before it reads who uses what. After an
    /// error there is no switch: otherwise a wish could end as refused although the person said yes.
    fn write_down(&self) -> Answer<'_, (), YesNotWritten>;
}

/// Each yes is one row, so none is half written. Those before the failure stay, because they are true.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum YesNotWritten {
    /// The live database did not say who uses what, so nothing was written.
    #[error("nobody could read who said yes: {0}")]
    NotRead(StoreError),
    #[error("an open yes could not be written down: {why}")]
    NotStored { why: String },
}

/// One try to bring a wish to the new release (spec 05, "Build every version again"). `updates::rebuild`
/// does it, and the run of the update asks for it.
///
/// **What a try is:** a new fork of the new main app, the files of every wish on the way and of the change in it, and a
/// clean point.
/// - Try 1 carries the change over with a three-way merge. If it does not fit, the same try asks the AI.
/// - Tries 2 and 3 always ask the AI, because what the try before made did not pass.
///
/// **What the run does itself,** and nobody else: it counts the tries, writes each one down before it
/// begins, makes the worlds with the new data, runs the checks and the comparison in them, and says when
/// no try is left. A try can still fail long after this call, so only the run can count.
pub trait BuildAgain: Send + Sync {
    /// Nothing is stored about it in the ledger except by the fleet. After a crash the same order comes
    /// again, and the run has retired whatever had `order.version` before. The same question is not paid twice
    /// then: the reply cache keeps an answer under the whole question, with the number of the try in it. If the
    /// files of the app are others by then, it is another question.
    ///
    /// The run may drop it at any moment, also while the AI answers: the owner's "Stop" does that. It is like a
    /// crash: a clean point can be left until the run retires it, and a question that had no answer yet is paid
    /// again if the order comes again.
    ///
    /// After an error, nothing of this try is left, and no clean point has this version.
    fn one_try<'a>(&'a self, order: &'a TryOrder) -> Answer<'a, BuiltAgain, NoBuild>;
}

#[derive(Debug, Clone, PartialEq)]
pub struct TryOrder {
    /// The version as it runs now. Its build has the change and the clean point of the app **with** the wish.
    pub old: VersionRecord,
    /// The check of the new build, with everything that was frozen in it. It is that of `old`, and where the release
    /// has given a label another text, it looks for that one. The question to the AI never shows a new text.
    pub check: SavedCheck,
    /// What `old` was built on: the app **without** the wish, for the merge. `None`: something of it is gone,
    /// because an earlier update left this version on its old release. Then try 1 asks the AI too.
    pub old_parent: Option<MadeOf>,
    /// The ID that the new one gets.
    pub version: VersionId,
    pub release: ReleaseId,
    pub parent: NewParent,
    /// From 1 to 3.
    pub number: u8,
    /// What last went wrong with the change in the tries before. `NoBuild::NoAnswer` leaves it as it was, so it is
    /// `None` for try 1, and also if all tries before ended like that. What a page showed, and what stands after the
    /// `?` of its address, can be about a real person, so no question to the AI has it.
    pub last_failure: Option<LastFailure>,
}

/// What it is built on now. When its parent is a wish too, this is the parent's new build, and it has
/// passed.
#[derive(Debug, Clone, PartialEq)]
pub struct NewParent {
    pub version: AppVersion,
    pub on: BuiltOn,
    /// The new version starts from `made_of.main`, with the files of these builds. If the parent is another wish, its
    /// own machine can say anything about its files, and nobody needs it.
    pub made_of: MadeOf,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BuiltAgain {
    /// It has `order.check`, unchanged. `files` are those of its own change, also if more were published. `hash` is
    /// `BuildHash::of` the parent's `on`, `files` and that check. `clean_point` was published as `order.version`. No
    /// check ran on it yet.
    pub build: Build,
    pub how: How,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum NoBuild {
    /// It costs a try, because the same one would end the same way:
    /// - the answer of the AI was cut off, breaks the format or does not fit the files, or what it makes does not
    ///   start,
    /// - the new parent is another wish, and what is published with its files does not get ready,
    /// - a build on the way to the new parent does not make the files that it names,
    /// - the AI has to be asked, and a file of the new app is no UTF-8 text with LF line ends.
    ///
    /// The next try gets the reason. It goes to the AI, so it has no expectation of the check and nobody's
    /// data. After the last try, the owner reads it.
    #[error("nothing usable came out: {why}")]
    NotUsable { why: String },
    /// The AI was asked, and nothing came back that we can use: `TimedOut`, `Lost` or `NoText` (`ModelError`). It may
    /// have been paid, and the same question would be paid again, so it costs a try. Which of the three it was stands
    /// only in the log, in our own words, with the version and the number of the try.
    ///
    /// It says nothing about the change. So the next try hears what this one heard (`TryOrder::last_failure`), and
    /// the owner reads that there was no answer.
    #[error("the AI gave no answer")]
    NoAnswer,
    /// We don't know. It costs no try: the new version could not be published, the AI refused the question, or
    /// a main app can't be read for a reason that stays the same however often we ask. The same try comes again
    /// later, and pays for nothing twice.
    ///
    /// Something hostile in a version can cause this too, and nobody here can tell. So the run looks whether
    /// the plain new app can be built and tested now. If it can, this counts against the version.
    #[error("it cannot be built now: {why}")]
    NotNow { why: String },
    /// As `NotNow`, and certainly not because of this version. It never counts against the version, so it has no
    /// limit (spec 05, "Whose fault is it?"):
    /// - the AI is busy, the money for it is used up, or nobody can ask it now (`Unavailable`),
    /// - a main app can't be read, and that can be over a moment later: no code of a wish runs in its machine,
    /// - the ledger failed or the fleet had no room when the new version was published,
    /// - what this try left could not be removed.
    ///
    /// A question that the AI refuses is `NotNow`, because what is in the version can be why.
    #[error("it cannot be built now, and that is not because of the version: {why}")]
    Ours { why: String },
}

/// The comparison of the four worlds (spec 05, "Four-way check").
pub trait FourWay: Send + Sync {
    /// Sends all of them the same journeys. An `Ok` with `Unsure` says that they could not be compared
    /// to the end.
    fn compare<'a>(&'a self, worlds: &'a Worlds<'a>) -> Answer<'a, Compared, CheckError>;

    /// Everybody in the journeys that the owner wrote down for this release. In the worlds of `with_itself` they
    /// use the main app, and so do the people of the owner's checks. An error is never the fault of a release.
    fn people<'a>(&'a self, release: &'a NewRelease) -> Answer<'a, BTreeSet<PersonId>, CheckError>;

    /// Sends the plain new app the same journeys in two worlds: the owner's checks of the release, and then
    /// the owner's journeys. What differs there would differ for every version, so none of them gets the
    /// blame for it.
    fn with_itself<'a>(&'a self, twice: &'a Twice<'a>) -> Answer<'a, Itself, CheckError>;
}

/// Two fresh worlds with the plain new app. The gate of each is open.
#[derive(Debug, Clone)]
pub struct Twice<'a> {
    pub release: &'a NewRelease,
    pub one: &'a TestWorld,
    pub other: &'a TestWorld,
}

/// What the plain new app looks like next to itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Itself {
    Same,
    /// It shows, saves or reads something else the second time, or nobody can compare it, because one of its
    /// pages is too large, say. Doing it again would end in the same way.
    ///
    /// `why` is for the owner and the ledger: the journey, the step, and the page if it is on the owner's list.
    /// Nothing in it comes from a page.
    Differs {
        why: String,
    },
    /// Something was cut off or gave no answer in time. Doing it again can help.
    Unknown {
        why: String,
    },
}

/// The gate of each is open.
#[derive(Debug, Clone)]
pub struct Worlds<'a> {
    /// For the three old worlds: the check of the old build.
    pub old_check: &'a Check,
    /// For the two new ones: the check of the new build. It has the same steps, by the same people. Only labels can have
    /// another text, those that the release calls something else.
    pub new_check: &'a Check,
    /// They use the version in the `with_wish` ones: everybody in the check, and whoever made the wish.
    pub people: &'a [PersonId],
    /// What the two new worlds run. Its renames belong to the comparison.
    pub release: &'a NewRelease,
    pub old: &'a TestWorld,
    pub old_again: &'a TestWorld,
    pub old_with_wish: &'a TestWorld,
    pub new: &'a TestWorld,
    pub new_with_wish: &'a TestWorld,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Compared {
    pub verdict: Verdict,
    /// For the next try, when it failed.
    ///
    /// With `Unsure`: only the tested version gave no answer in time, here, and the same request was
    /// answered in the other worlds. If another round ends in the same place, the run counts it as
    /// failed. `None`: nobody knows whose fault it is.
    ///
    /// An answer that nobody would see (`VisitError::NotShown`) or that is too large is `Failed` at once,
    /// if only the tested version gives it.
    pub failure: Option<LastFailure>,
    /// With `LooksDifferent`: the pages that the owner compares. Otherwise `None`.
    pub differs: Option<Differs>,
    /// With `Passed` and `LooksDifferent`: what the comparison says nothing about. Otherwise empty.
    pub not_seen: NotSeen,
}

/// Opens a version as one of its real users, in a copy of the live database of their own (spec 05,
/// "Extras of real people"). The check has test people with new records only, so it would not see that a
/// rebuilt wish no longer finds the old ones.
pub trait RecordsOfPeople: Send + Sync {
    /// Does the new version still find every small record that the old one finds? Somebody without any
    /// has nothing to lose, so that is `Passed`, and so is somebody whose records the old version does not
    /// show any more. It never says `LooksDifferent`.
    fn are_found<'a>(&'a self, one: &'a OnePerson<'a>) -> Answer<'a, Verdict, CheckError>;
}

/// The gate of both worlds is open, and the person uses the version there. Both are thrown away after it.
#[derive(Debug, Clone)]
pub struct OnePerson<'a> {
    pub person: &'a PersonId,
    /// Whose small records these are.
    pub family: &'a FamilyId,
    /// As in the release that the new version is built on.
    pub endless_pages: &'a BTreeSet<String>,
    pub old_with_wish: &'a TestWorld,
    pub new_with_wish: &'a TestWorld,
}

/// The old version, mixed with the new app on one database with the new data (spec 05, "Is the old
/// version still safe?").
pub trait OldWithNew: Send + Sync {
    /// Its worlds are made for this update, so the end of the update finds them. After an answer they
    /// are gone. `Ok(None)`: we don't know.
    fn test<'a>(
        &'a self,
        update: &'a UpdateId,
        old: &'a VersionRecord,
        release: &'a NewRelease,
    ) -> Answer<'a, Option<OldVersionSafety>, CheckError>;
}
