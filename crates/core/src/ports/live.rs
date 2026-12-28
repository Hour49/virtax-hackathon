//! The live database, and the database copies of test worlds: app data, who uses what, the gate and
//! the release that is live.

use crate::Answer;
pub use crate::access::CopyRecords;
use crate::access::{AccessError, Arrived, PersonAccess, Refusal, Role};
use crate::formats::class_app_v1::{ExtraRef, Read, Write};
use crate::formats::class_app_v2;
use crate::formats::release::Migration;
use crate::ids::{
    Epoch, ExtraKey, FamilyId, JobId, OperationId, PersonId, ReleaseId, SaveStep, VersionId,
};
use crate::secret::Secret;
use crate::serves::{AppVersion, World};
use crate::time::Time;
use serde_json::Value;
use std::collections::BTreeMap;

/// It serves every contract that fits the data (spec 02, "An older contract on newer data"). `read` and
/// `save` are contract 1, on the data of release 1 and of release 2. Which data it is, the store finds out
/// in the same transaction, also between the change and the switch.
pub trait LiveStore: Send + Sync {
    /// Checks lines 5 to 7 of the decision, then reads. A trial sees its own small records first,
    /// then the accepted ones. If the trial has `copies`, the accepted records of the old wish come
    /// between the two, as they are now. So the trial shows what a yes would leave. The current version
    /// sees only the accepted ones. `now` is also what the app is told the time is: in a test world, the
    /// fixed one.
    fn read<'a>(
        &'a self,
        from: &'a Arrived,
        read: &'a Read,
        now: Time,
    ) -> Answer<'a, Value, DataError>;

    /// The whole save in one transaction (spec 02, "One save, one transaction"): the gate, the
    /// person's row with `Arrived::admit` and `Admitted::may_write`, the app's rules about rights,
    /// the repeat record, the rules about content (one submission, deadline, quota), then the change
    /// with its answer. A repeat of a finished save gets the first answer, although "one submission"
    /// would refuse it now.
    fn save<'a>(
        &'a self,
        from: &'a Arrived,
        step: SaveStep,
        write: &'a Write,
        now: Time,
    ) -> Answer<'a, Saved, DataError>;

    /// As `read`, in contract 2. On data that has not been changed yet it is refused with
    /// `OperationNotAllowed`.
    fn read_v2<'a>(
        &'a self,
        from: &'a Arrived,
        read: &'a class_app_v2::Read,
        now: Time,
    ) -> Answer<'a, Value, DataError>;

    /// As `save`, in contract 2. The repeat record is the same one, and the contract counts as part of
    /// the content: a save that comes again through the other contract is `OtherContent`, because its old
    /// answer would have the wrong fields.
    fn save_v2<'a>(
        &'a self,
        from: &'a Arrived,
        step: SaveStep,
        write: &'a class_app_v2::Write,
        now: Time,
    ) -> Answer<'a, Saved, DataError>;

    /// For checks: an accepted small record of this person, read past the app. `Ok(None)` means that
    /// there is none.
    fn record<'a>(
        &'a self,
        world: &'a World,
        person: &'a PersonId,
        record: &'a ExtraRef,
    ) -> Answer<'a, Option<Value>, StoreError>;

    /// For the test of an update: the keys of all accepted small records that this person has of this wish,
    /// sorted. A key can say something about the person, so it goes into no log and no error.
    fn records<'a>(
        &'a self,
        world: &'a World,
        person: &'a PersonId,
        family: &'a FamilyId,
    ) -> Answer<'a, Vec<ExtraKey>, StoreError>;

    /// `Ok(None)`: we don't know this person. A role that can't be read is an error, never a guess.
    fn role<'a>(
        &'a self,
        world: &'a World,
        person: &'a PersonId,
    ) -> Answer<'a, Option<Role>, StoreError>;

    /// `Ok(None)`: we don't know this person.
    fn access<'a>(
        &'a self,
        world: &'a World,
        person: &'a PersonId,
    ) -> Answer<'a, Option<PersonAccess>, StoreError>;

    fn everyone<'a>(
        &'a self,
        world: &'a World,
    ) -> Answer<'a, Vec<(PersonId, PersonAccess)>, StoreError>;

    /// One transaction on the person's row, and the new row. It is refused while the gate is
    /// closed. The limit on small records counts what a "yes" would leave, with the copied ones.
    ///
    /// After `Unknown`, send the same `Accept` or `EndTrial` again. It waits for the row, so what
    /// `access` says after that is final. `NoSuchTrial` then means that the trial is over, and the
    /// row says how. For `StartTrial` and `MoveTo`, use the row that the second call returns.
    fn change_access<'a>(
        &'a self,
        world: &'a World,
        person: &'a PersonId,
        change: &'a AccessChange,
        now: Time,
    ) -> Answer<'a, PersonAccess, ChangeError>;

    /// A person keeps their newest `MOST_SESSIONS`, this one too. The others end with it, or nothing changes.
    fn add_session<'a>(&'a self, session: &'a Session) -> Answer<'a, (), StoreError>;
    /// `Ok(None)`: there is no such session, or it has run out.
    fn session<'a>(
        &'a self,
        key: &'a Secret<String>,
        now: Time,
    ) -> Answer<'a, Option<Session>, StoreError>;
    fn end_session<'a>(&'a self, key: &'a Secret<String>) -> Answer<'a, (), StoreError>;

    fn add_job<'a>(&'a self, job: &'a Job) -> Answer<'a, (), StoreError>;
    /// Jobs that are not finished, oldest first.
    fn waiting_jobs(&self) -> Answer<'_, Vec<Job>, StoreError>;
    fn finish_job<'a>(&'a self, job: &'a JobId) -> Answer<'a, (), StoreError>;
}

#[derive(Debug, Clone, PartialEq)]
pub enum Saved {
    Now(Value),
    /// The same save came before. This is its old answer, and nothing changed.
    Before(Value),
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum DataError {
    #[error("refused: {0}")]
    Refused(Refusal),
    /// Saving is paused. Nothing was saved.
    #[error("the gate is closed")]
    GateClosed,
    /// The same person, action and step came before with other content. Nothing was saved.
    #[error("repeated with other content")]
    OtherContent,
    /// Only for an app package: somebody has changed the value that the person saw. Nothing was saved.
    #[error("somebody else has changed it")]
    Changed,
    #[error(transparent)]
    Store(#[from] StoreError),
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum StoreError {
    /// Nothing changed. It says nothing about what was asked for: the connection can have been lost.
    #[error("the database failed: {why}")]
    Failed { why: String },
    /// Only from `migrate`: the change itself can't be done, so the same one fails again.
    #[error("the database refused the change: {why}")]
    Refused { why: String },
    /// No answer to a commit: it may have happened.
    #[error("no answer: {why}")]
    Unknown { why: String },
    #[error("a stored row cannot be read: {why}")]
    Damaged { why: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AccessChange {
    StartTrial {
        version: VersionId,
        until: Time,
        /// For joining a shared version (`Trial::copies`). Nothing is copied before the yes, because the
        /// person goes on using their old version, and a copy would get old.
        copies: Option<CopyRecords>,
    },
    /// The person said yes to the trial with this epoch. In one transaction, its `copies` are made, and
    /// then what it saved and deleted counts. The records of the old wish stay as they are.
    Accept { epoch: Epoch },
    /// The person said no, or the time is up. What the trial saved and deleted is forgotten, as it
    /// is whenever a trial ends without a yes.
    EndTrial { epoch: Epoch },
    /// Back to the main app, or to another version that the person already accepted.
    MoveTo(AppVersion),
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ChangeError {
    #[error("we don't know this person")]
    NoSuchPerson,
    #[error("the gate is closed")]
    GateClosed,
    #[error(transparent)]
    NotAllowed(#[from] AccessError),
    /// After this "yes" the person would have more small records of a wish than the limit. Nothing
    /// changed: the trial goes on, and they can delete some and say yes again.
    #[error("too many small records")]
    TooManyRecords,
    #[error(transparent)]
    Store(#[from] StoreError),
}

/// Open and run out ones, for each person (starting value). Whoever signs in doesn't have to sign out, so
/// without a limit a stranger could fill the live database.
pub const MOST_SESSIONS: usize = 10_000;

#[derive(Debug, Clone)]
pub struct Session {
    /// What the browser's cookie holds.
    pub key: Secret<String>,
    pub person: PersonId,
    pub until: Time,
}

/// Background work. None runs while the gate is closed.
#[derive(Debug, Clone, PartialEq)]
pub struct Job {
    pub id: JobId,
    pub kind: String,
    pub input: Value,
}

/// Who is in a school. Only the comparison of an update asks, so that it can see when a version names somebody whom
/// nobody expects there (spec 05, "Names of people").
pub trait Names: Send + Sync {
    /// Everybody in the school of this world. These are names of real people: they go into no log and no error. A
    /// school with nobody in it, or a person who can't be read, is an error and never a shorter list.
    fn names<'a>(&'a self, world: &'a World) -> Answer<'a, BTreeMap<PersonId, String>, StoreError>;
}

/// Which release is live, and whether saving is open. The database decides both, so they survive a
/// crash.
pub trait ReleaseState: Send + Sync {
    /// Takes the same lock as `switch`, so it waits for a switch that is still being saved. What it
    /// says is final: the old release means that such a switch can't happen any more.
    fn live<'a>(&'a self, world: &'a World) -> Answer<'a, LiveRelease, StoreError>;

    fn gate<'a>(&'a self, world: &'a World) -> Answer<'a, Gate, StoreError>;

    /// Done when the gate is closed and every save that was running has ended. If that takes longer
    /// than the time limit, the gate is as it was before and the answer is `Failed`.
    fn close_gate<'a>(&'a self, world: &'a World) -> Answer<'a, (), StoreError>;

    fn open_gate<'a>(&'a self, world: &'a World) -> Answer<'a, (), StoreError>;

    /// Runs the database changes in order. They do nothing outside the database. After a failure
    /// some of them may be in place: go back to the point. Only `Refused` is about the changes.
    fn migrate<'a>(
        &'a self,
        world: &'a World,
        migrations: &'a [Migration],
    ) -> Answer<'a, (), StoreError>;

    /// The one moment that decides (spec 05, "Switch"): in one transaction, the new release, the
    /// switch's ID, and for every person the version and the next epoch.
    fn switch<'a>(&'a self, world: &'a World, switch: &'a Switch) -> Answer<'a, (), SwitchError>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LiveRelease {
    pub release: ReleaseId,
    /// The operation of the last switch. `None`: there was none yet.
    pub last_switch: Option<OperationId>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gate {
    Open,
    Closed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Switch {
    pub operation: OperationId,
    pub from: ReleaseId,
    pub to: ReleaseId,
    /// Everyone who has a row, also people whose version stays the same.
    pub people: Vec<(PersonId, AppVersion)>,
}

/// Unless it is `Store(Unknown)`, nothing changed.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SwitchError {
    #[error("another release is live")]
    OtherRelease,
    #[error("the gate is open")]
    GateOpen,
    #[error("the plan does not name everyone")]
    PeopleMissing,
    #[error(transparent)]
    Store(#[from] StoreError),
}
