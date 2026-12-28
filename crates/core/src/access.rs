//! Who may use which version, and the order of the checks on every data request (spec 02).

use crate::formats::class_app_v1::{ExtraRef, Read, Write};
use crate::formats::pass::Pass;
use crate::formats::save::Save;
use crate::ids::VersionId;
use crate::ids::{ActionId, Epoch, FamilyId, MachineId, PersonId, ReleaseId, RequestId, SaveStep};
use crate::machine::{MachineRecord, MachineState, Purpose};
use crate::serves::{AppVersion, Serves, World};
use crate::time::Time;
use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize};
use std::collections::BTreeSet;
use std::sync::{Mutex, PoisonError};

/// What somebody is in the app. It comes from the live database, never from a form.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    Pupil,
    Teacher,
    Parent,
    /// In an app package (spec 10). In the ledger it has another form than the three above, so that a package can call
    /// somebody "teacher" too.
    Of(RoleWords),
}

/// All that somebody is in the groups of an app package, in the order of the alphabet: `admin, guest`. Whoever is in no
/// group is nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub struct RoleWords(&'static str);

impl RoleWords {
    /// The words are those of one contract, so there are only a few such sets, and each is kept once.
    fn of(words: &BTreeSet<String>) -> Self {
        static KNOWN: Mutex<BTreeSet<&'static str>> = Mutex::new(BTreeSet::new());
        let words: Vec<&str> = words.iter().map(String::as_str).collect();
        let words = words.join(", ");
        let mut known = KNOWN.lock().unwrap_or_else(PoisonError::into_inner);
        let found = known.get(words.as_str()).copied();
        Self(found.unwrap_or_else(|| {
            let words: &'static str = Box::leak(words.into_boxed_str());
            known.insert(words);
            words
        }))
    }

    pub fn as_str(self) -> &'static str {
        self.0
    }
}

/// The ledger keeps the role of whoever made a wish.
impl<'de> Deserialize<'de> for RoleWords {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        let text = String::deserialize(from)?;
        let words = text.split(", ").filter(|word| !word.is_empty());
        let known = Self::of(&words.map(str::to_owned).collect());
        if known.as_str() == text {
            Ok(known)
        } else {
            Err(D::Error::custom(
                "the words of a role in another order or form",
            ))
        }
    }
}

impl Role {
    pub fn of(words: &BTreeSet<String>) -> Self {
        Self::Of(RoleWords::of(words))
    }

    /// **May the change of one of them be used by the other (spec 13, rule 1)?** Only with the same one of the three roles of the
    /// class app. `None`: nobody knows it, so it is like no other. And nobody has thought through what the roles of an app
    /// package may send to each other, so those fit nobody.
    pub fn is_the_same(one: Option<Self>, other: Option<Self>) -> bool {
        match one {
            Some(Self::Pupil | Self::Teacher | Self::Parent) => one == other,
            Some(Self::Of(_)) | None => false,
        }
    }
}

/// What one person uses now, and what they are trying. One row of the live database.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PersonAccess {
    version: AppVersion,
    epoch: Epoch,
    trial: Option<Trial>,
    last_epoch: Epoch,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Trial {
    pub version: VersionId,
    pub epoch: Epoch,
    pub until: Time,
    /// For joining a shared version: the person's small records of their old wish, as they are at every
    /// moment of the trial, count in it as records of the new one. The yes copies them.
    pub copies: Option<CopyRecords>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CopyRecords {
    pub from: FamilyId,
    pub to: FamilyId,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum AccessError {
    #[error("the person is not trying this version")]
    NoSuchTrial,
    #[error("the trial has run out")]
    TrialOver,
    #[error("the person is trying another version")]
    OtherTrial,
    #[error("the row does not fit together")]
    BadRow,
    #[error("no epoch is left")]
    NoEpochLeft,
}

impl PersonAccess {
    /// A new person starts on the main app.
    pub fn new_person() -> Self {
        Self {
            version: AppVersion::Main,
            epoch: Epoch::FIRST,
            trial: None,
            last_epoch: Epoch::FIRST,
        }
    }

    /// For a store that reads the row back.
    pub fn from_row(
        version: AppVersion,
        epoch: Epoch,
        trial: Option<Trial>,
        last_epoch: Epoch,
    ) -> Result<Self, AccessError> {
        let trial_fits = trial
            .as_ref()
            .is_none_or(|trial| trial.epoch != epoch && trial.epoch <= last_epoch);
        if epoch > last_epoch || !trial_fits {
            return Err(AccessError::BadRow);
        }
        Ok(Self {
            version,
            epoch,
            trial,
            last_epoch,
        })
    }

    pub fn version(&self) -> &AppVersion {
        &self.version
    }

    pub fn epoch(&self) -> Epoch {
        self.epoch
    }

    /// The highest epoch ever given out. It never goes down.
    pub fn last_epoch(&self) -> Epoch {
        self.last_epoch
    }

    /// The trial as it is stored, also when its time is up.
    pub fn stored_trial(&self) -> Option<&Trial> {
        self.trial.as_ref()
    }

    /// The trial, if there is one and it still runs.
    pub fn trial_at(&self, now: Time) -> Option<&Trial> {
        self.trial.as_ref().filter(|trial| now < trial.until)
    }

    /// The current version keeps working. A new trial of the same version takes the place of the old one, and
    /// so does any other when the time of the old one is up. Nobody loses a running trial of another version:
    /// more than one part of the program starts trials, and only here can they not miss each other.
    pub fn start_trial(
        &self,
        version: VersionId,
        copies: Option<CopyRecords>,
        until: Time,
        now: Time,
    ) -> Result<Self, AccessError> {
        if self
            .trial_at(now)
            .is_some_and(|trial| trial.version != version)
        {
            return Err(AccessError::OtherTrial);
        }
        let epoch = self.next_epoch()?;
        Ok(Self {
            trial: Some(Trial {
                version,
                epoch,
                until,
                copies,
            }),
            last_epoch: epoch,
            ..self.clone()
        })
    }

    /// The person said yes to the trial with this epoch, which is the one they saw.
    pub fn accept_trial(&self, epoch: Epoch, now: Time) -> Result<Self, AccessError> {
        let trial = self.trial_with(epoch)?;
        if now >= trial.until {
            return Err(AccessError::TrialOver);
        }
        self.move_to(AppVersion::Wish(trial.version.clone()))
    }

    /// The person said no, or the time is up. No later trial gets this epoch again.
    pub fn end_trial(&self, epoch: Epoch) -> Result<Self, AccessError> {
        self.trial_with(epoch)?;
        Ok(Self {
            trial: None,
            ..self.clone()
        })
    }

    /// Another version from now on: after an update, or back to the main app. It ends any trial.
    pub fn move_to(&self, version: AppVersion) -> Result<Self, AccessError> {
        let epoch = self.next_epoch()?;
        Ok(Self {
            version,
            epoch,
            trial: None,
            last_epoch: epoch,
        })
    }

    fn next_epoch(&self) -> Result<Epoch, AccessError> {
        self.last_epoch.next().map_err(|_| AccessError::NoEpochLeft)
    }

    fn trial_with(&self, epoch: Epoch) -> Result<&Trial, AccessError> {
        self.trial
            .as_ref()
            .filter(|trial| trial.epoch == epoch)
            .ok_or(AccessError::NoSuchTrial)
    }
}

/// Why a request for data was refused, in the order of the checks. The name goes into the log. The
/// machine only ever learns "refused".
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, thiserror::Error)]
pub enum Refusal {
    #[error("1: the machine is not in the ledger")]
    MachineUnknown,
    #[error("1: the machine is not one that serves pages")]
    MachineServesNobody,
    #[error("1: the machine is not running")]
    MachineNotRunning,
    #[error("2: the pass is missing or its signature is wrong")]
    PassInvalid,
    #[error("2: the pass has expired")]
    PassExpired,
    #[error("2: the page request of the pass has ended")]
    PageEnded,
    #[error("3: the pass is for another machine")]
    OtherMachine,
    #[error("3: the machine runs another version")]
    OtherVersion,
    #[error("3: the main app in the machine is of another release")]
    OtherRelease,
    #[error("4: the fork belongs to another person")]
    OtherPerson,
    #[error("4: the fork was made for an earlier epoch")]
    OldFork,
    #[error("5: the release is not the live one")]
    OldRelease,
    #[error("5: the person does not use this version and epoch now")]
    NotCurrent,
    #[error("6: the version may not use this operation")]
    OperationNotAllowed,
    #[error("6: the small record belongs to another wish")]
    OtherWish,
    #[error("6: a trial may save only the small records of its own wish")]
    TrialMayNotSave,
    #[error("7: the app's rules do not allow it for this person")]
    AppRule,
}

/// What the ledger and the router know when a request for data arrives.
#[derive(Debug, Clone, Copy)]
pub struct Arrival<'a> {
    /// The machine that virtax named, as the ledger has it. `None`: the ledger has no such machine.
    pub machine: Option<&'a MachineRecord>,
    /// `None`: there was no pass, or its signature is wrong.
    pub pass: Option<&'a Pass>,
    /// Is the page request that the pass was made for still running?
    pub page_is_open: bool,
    /// The wishes in the version that the machine runs.
    pub wishes: &'a Wishes,
}

/// The wish families in a version.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Wishes {
    /// The version's own wish. The main app has none.
    pub own: Option<FamilyId>,
    /// The wishes of the versions it is built on.
    pub inherited: Vec<FamilyId>,
}

/// A request that passed lines 1 to 4. It can only be made by `check_arrival`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Arrived {
    pass: Pass,
    world: World,
    wishes: Wishes,
}

/// A request that passed lines 1 to 5. It can only be made by `Arrived::admit`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Admitted<'a> {
    arrived: &'a Arrived,
    is_trial: bool,
}

/// Lines 1 to 4 of the decision. They need no database.
pub fn check_arrival(arrival: Arrival<'_>, now: Time) -> Result<Arrived, Refusal> {
    let machine = arrival.machine.ok_or(Refusal::MachineUnknown)?;
    let Purpose::App(serves) = &machine.purpose else {
        return Err(Refusal::MachineServesNobody);
    };
    if machine.state != MachineState::Running {
        return Err(Refusal::MachineNotRunning);
    }

    let pass = arrival.pass.ok_or(Refusal::PassInvalid)?;
    if !pass.is_valid_at(now) {
        return Err(Refusal::PassExpired);
    }
    if !arrival.page_is_open {
        return Err(Refusal::PageEnded);
    }

    if pass.machine != machine.id {
        return Err(Refusal::OtherMachine);
    }
    if pass.app_version != serves.app_version() {
        return Err(Refusal::OtherVersion);
    }
    match serves {
        Serves::Everyone { release } if *release != pass.release => {
            return Err(Refusal::OtherRelease);
        }
        Serves::Private { person, .. } if *person != pass.person => {
            return Err(Refusal::OtherPerson);
        }
        Serves::Private { epoch, .. } if *epoch != pass.epoch => return Err(Refusal::OldFork),
        Serves::Everyone { .. } | Serves::Shared { .. } | Serves::Private { .. } => {}
    }
    Ok(Arrived {
        pass: pass.clone(),
        world: machine.world.clone(),
        wishes: arrival.wishes.clone(),
    })
}

impl Arrived {
    pub fn person(&self) -> &PersonId {
        &self.pass.person
    }

    /// The database that this request may use.
    pub fn world(&self) -> &World {
        &self.world
    }

    pub fn machine(&self) -> &MachineId {
        &self.pass.machine
    }

    pub fn request(&self) -> &RequestId {
        &self.pass.request
    }

    pub fn action(&self) -> &ActionId {
        &self.pass.action
    }

    /// The save as `contracts/save` writes it. The person and the action come from the pass, so the
    /// app cannot choose them.
    pub fn save(&self, step: SaveStep, write: Write) -> Save {
        Save {
            person: self.pass.person.clone(),
            action: self.pass.action.clone(),
            step,
            write,
        }
    }

    /// Line 5 of the decision. For a save, call it inside the transaction that saves, with the row
    /// and the release read there.
    ///
    /// The main app fits with the epoch of the person's current version too: a person whose version
    /// is broken is sent there.
    pub fn admit(
        &self,
        access: &PersonAccess,
        live: &ReleaseId,
        now: Time,
    ) -> Result<Admitted<'_>, Refusal> {
        if self.pass.release != *live {
            return Err(Refusal::OldRelease);
        }
        let version = &self.pass.app_version;
        let is_current = self.pass.epoch == access.epoch()
            && (version == access.version() || *version == AppVersion::Main);
        let is_trial = access.trial_at(now).is_some_and(|trial| {
            self.pass.epoch == trial.epoch && *version == AppVersion::Wish(trial.version.clone())
        });
        if !is_current && !is_trial {
            return Err(Refusal::NotCurrent);
        }
        Ok(Admitted {
            arrived: self,
            is_trial,
        })
    }
}

impl Admitted<'_> {
    pub fn person(&self) -> &PersonId {
        self.arrived.person()
    }

    /// Is this request part of a trial? Then the store keeps its records apart from the accepted
    /// ones.
    pub fn is_trial(&self) -> bool {
        self.is_trial
    }

    /// Line 6 of the decision, for a read.
    pub fn may_read(&self, read: &Read) -> Result<(), Refusal> {
        match read {
            Read::Extra(extra) => self.owns(extra),
            Read::Me
            | Read::Assignments { .. }
            | Read::Submissions { .. }
            | Read::Messages { .. } => Ok(()),
        }
    }

    /// As `may_write`, for a save that changes the rows of an app package.
    pub fn may_change_the_app(&self) -> Result<(), Refusal> {
        if self.is_trial {
            return Err(Refusal::TrialMayNotSave);
        }
        Ok(())
    }

    /// Line 6 of the decision, for a save. A trial saves only the small records of its own wish, so
    /// that a "no" can be undone completely.
    pub fn may_write(&self, write: &Write) -> Result<(), Refusal> {
        match write {
            Write::PutExtra(extra, _) | Write::DeleteExtra(extra) => {
                self.owns(extra)?;
                if self.is_trial && self.arrived.wishes.own.as_ref() != Some(&extra.family) {
                    return Err(Refusal::TrialMayNotSave);
                }
                Ok(())
            }
            Write::CreateAssignment(_) | Write::CreateSubmission(_) | Write::CreateMessage(_) => {
                self.may_change_the_app()
            }
        }
    }

    fn owns(&self, extra: &ExtraRef) -> Result<(), Refusal> {
        let wishes = &self.arrived.wishes;
        if wishes
            .own
            .iter()
            .chain(&wishes.inherited)
            .any(|family| *family == extra.family)
        {
            Ok(())
        } else {
            Err(Refusal::OtherWish)
        }
    }
}
