//! Opening a wish to others, trying it, and saying yes or no to it (spec 13).
//!
//! Each click is one write that names what it has read: to `SharedWish::open`, or to the row of a person. So nothing here
//! can be left half done, and no operation is needed.

use crate::approval::Click;
use crate::joining::{is_author, uses};
use crate::joins::{LONGEST_TRIAL, Ports, Stands};
use crate::opening::{
    Facts, NotOffered, NotOpened, OwnersFacts, Standing, current, may_open, offer, stands,
};
use std::collections::BTreeSet;
use yours_core::access::{AccessError, PersonAccess, Role, Trial};
use yours_core::ids::{BuildHash, Epoch, FamilyId, PersonId, ReleaseId, VersionId};
use yours_core::ports::ledger::{LedgerError, TRIES};
use yours_core::ports::live::{AccessChange, ChangeError, StoreError};
use yours_core::serves::{AppVersion, World};
use yours_core::sharing::{NamedWish, Open, OwnersNo, OwnersYes, SharedWish};
use yours_core::time::Time;
use yours_core::version::{UpdateRecord, VersionRecord, WishWords};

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
    ports: Ports,
    owners: Vec<PersonId>,
}

/// What a decision about any wish needs, apart from the wish and the roles.
struct Seen {
    versions: Vec<VersionRecord>,
    live: ReleaseId,
    updates: Vec<UpdateRecord>,
}

fn later(why: impl ToString) -> Problem {
    let why = why.to_string();
    Problem::Later { why }
}

/// Why the row did not change.
fn refused(error: ChangeError) -> Problem {
    match error {
        ChangeError::GateClosed => NotOffered::Updating.into(),
        ChangeError::NotAllowed(AccessError::OtherTrial) => Problem::OtherTrial,
        ChangeError::TooManyRecords => Problem::TooManyRecords,
        ChangeError::NoSuchPerson | ChangeError::NotAllowed(_) | ChangeError::Store(_) => {
            later(error)
        }
    }
}

impl Openings {
    pub fn new(ports: Ports, owners: Vec<PersonId>) -> Self {
        Self { ports, owners }
    }

    /// "Let others use it too": the author's yes to showing their name and their sentence.
    pub async fn share(&self, author: &PersonId, version: &VersionId) -> Result<(), Problem> {
        let ledger = &self.ports.ledger;
        let row = self.own(author, version).await?;
        let row = row.ok_or(Problem::NoSuchVersion)?;
        let there = ledger.shared_wish(&row.family).await.map_err(later)?;
        let was = there.as_ref().and_then(|wish| wish.open.clone());
        if was.as_ref().is_some_and(|open| open.taken_back.is_some()) {
            return Err(Problem::TakenBack);
        }
        if was.as_ref().is_some_and(|open| open.offered.is_some()) {
            return Ok(());
        }
        let now = Open {
            offered: Some(self.ports.clock.now()),
            ..was.clone().unwrap_or_default()
        };
        let new = new_wish(&row, Some(now.clone()));
        let new = new.ok_or(Problem::CannotBeOffered)?;
        let seen = self.seen().await?;
        if current(&new, &seen.versions, &seen.live).is_none() {
            return Err(Problem::CannotBeOffered);
        }
        let written = match there {
            Some(_) => ledger.change_open(&row.family, was.as_ref(), &now).await,
            None => ledger.add_shared_wish(&new).await,
        };
        written.map_err(later)
    }

    /// The author stops it. Nobody new, and whoever uses it keeps it.
    pub async fn stop(&self, author: &PersonId, version: &VersionId) -> Result<(), Problem> {
        let row = self.own(author, version).await?;
        let family = row.ok_or(Problem::NoSuchVersion)?.family;
        let wish = self.ports.ledger.shared_wish(&family).await;
        let was = wish.map_err(later)?.and_then(|wish| wish.open);
        let Some(was) = was.filter(|open| open.offered.is_some()) else {
            return Ok(());
        };
        let now = Open {
            offered: None,
            ..was.clone()
        };
        self.write(&family, &was, &now).await.map_err(later)
    }

    /// How a wish of this author stands. `None`: they have no such wish.
    pub async fn standing(
        &self,
        author: &PersonId,
        version: &VersionId,
    ) -> Result<Option<Standing>, Problem> {
        let Some(row) = self.own(author, version).await? else {
            return Ok(None);
        };
        let wish = self.ports.ledger.shared_wish(&row.family).await;
        let Some(wish) = wish.map_err(later)? else {
            return Ok(Some(Standing::NotOffered));
        };
        let seen = self.seen().await?;
        Ok(Some(stands(&wish, &seen.versions, &seen.live)))
    }

    /// The same for the page of its author, who uses this version. `None`: nobody has offered it, and nobody can.
    pub async fn standing_of(&self, own: &VersionRecord) -> Result<Option<Standing>, Problem> {
        let wish = self.ports.ledger.shared_wish(&own.family).await;
        let wish = wish.map_err(later)?.or_else(|| new_wish(own, None));
        let Some(wish) = wish else {
            return Ok(None);
        };
        let seen = self.seen().await?;
        let standing = stands(&wish, &seen.versions, &seen.live);
        let can_be_offered = current(&wish, &seen.versions, &seen.live).is_some();
        Ok((standing != Standing::NotOffered || can_be_offered).then_some(standing))
    }

    /// The owner's yes to exactly the build of the click.
    pub async fn open(&self, click: &Click, family: &FamilyId) -> Result<(), Problem> {
        let (wish, was) = self.of_an_owner(&click.by, family).await?;
        let everyone = self.ports.store.everyone(&World::Live).await;
        let everyone = everyone.map_err(later)?;
        let seen = self.seen().await?;
        may_open(
            click,
            &OwnersFacts {
                owners: &self.owners,
                wish: &wish,
                versions: &seen.versions,
                live: &seen.live,
                everyone: &everyone,
            },
        )?;
        let now = Open {
            approved: Some(OwnersYes {
                build: click.build.clone(),
                by: click.by.clone(),
                at: self.ports.clock.now(),
            }),
            ..was.clone()
        };
        self.write(family, &was, &now).await.map_err(later)
    }

    /// Any owner, at any time, also for their own wish. It is final. Everybody but the author gets the normal app at their
    /// next page: the router asks for it (`choice::may_return` too), so nobody is moved here.
    ///
    /// It doesn't hang on what the page showed. So if somebody has pressed something else at the same moment, it reads again.
    pub async fn take_back(&self, by: &PersonId, family: &FamilyId) -> Result<(), Problem> {
        for _ in 0..TRIES {
            let (_, was) = self.of_an_owner(by, family).await?;
            if was.taken_back.is_some() {
                return Ok(());
            }
            let now = Open {
                taken_back: Some(OwnersNo {
                    by: by.clone(),
                    at: self.ports.clock.now(),
                }),
                ..was.clone()
            };
            match self.write(family, &was, &now).await {
                Err(LedgerError::Changed) => {}
                written => return written.map_err(later),
            }
        }
        Err(later(LedgerError::Changed))
    }

    /// For the owner's page: every wish that was ever offered, the oldest first.
    pub async fn list(&self, owner: &PersonId) -> Result<Vec<Entry>, Problem> {
        self.is_an_owner(owner)?;
        let wishes = self.ports.ledger.shared_wishes().await.map_err(later)?;
        let everyone = self.ports.store.everyone(&World::Live).await;
        let everyone = everyone.map_err(later)?;
        // After the rows: whatever they name is in the ledger by then.
        let seen = self.seen().await?;
        let offered = wishes.iter().filter(|wish| wish.open.is_some());
        offered.map(|wish| entry(wish, &seen, &everyone)).collect()
    }

    /// Everything that this person could try now. It only reads.
    pub async fn offers(&self, person: &PersonId) -> Result<Vec<Offer>, Problem> {
        let mut wishes = self.ports.ledger.shared_wishes().await.map_err(later)?;
        wishes.retain(|wish| wish.open.is_some());
        // The widget asks for each page of everybody, and mostly there is none.
        if wishes.is_empty() {
            return Ok(vec![]);
        }
        let (row, seen) = (self.row(person).await?, self.seen().await?);
        let role = self.role(person).await?;
        let mut offers = Vec::new();
        for wish in &wishes {
            if stands(wish, &seen.versions, &seen.live) != Standing::Open {
                continue;
            }
            let Some(version) = current(wish, &seen.versions, &seen.live) else {
                continue;
            };
            let author_role = self.role(&version.author).await?;
            let facts = seen.facts(person, (role, author_role), &row, wish);
            if offer(&facts).is_ok() {
                offers.push(Offer {
                    version: version.id.clone(),
                    author: version.author.clone(),
                    words: version.words.clone(),
                });
            }
        }
        Ok(offers)
    }

    /// "Try it". If they are trying it already, that trial goes on. After the start it looks again, and if the version is not
    /// offered any more, the trial ends.
    pub async fn start(&self, person: &PersonId, version: &VersionId) -> Result<Trying, Problem> {
        let row = self.offered(person, version).await?;
        let now = self.ports.clock.now();
        match row.trial_at(now) {
            Some(trial) if trial.version == *version => return self.shown(trial).await,
            Some(_) => return Err(Problem::OtherTrial),
            None => {}
        }
        // Without `copies`: everybody begins with empty small records.
        let start = AccessChange::StartTrial {
            version: version.clone(),
            until: now.plus(LONGEST_TRIAL),
            copies: None,
        };
        let row = self.change(person, &start).await.map_err(refused)?;
        let trial = row.stored_trial();
        let trial = trial.ok_or_else(|| later("the trial did not begin"))?;
        match self.offered(person, version).await {
            Ok(_) => self.shown(trial).await,
            // We don't know. The next click looks again.
            Err(problem @ Problem::Later { .. }) => Err(problem),
            Err(problem) => {
                self.end_trial(person, trial.epoch).await?;
                Err(problem)
            }
        }
    }

    /// What this person tries now, if it is somebody else's wish. It only reads. Also if it is not open any more: they still
    /// have to say no to it.
    pub async fn trying(&self, person: &PersonId) -> Result<Option<Trying>, Problem> {
        let row = self.row(person).await?;
        let Some(trial) = row.trial_at(self.ports.clock.now()) else {
            return Ok(None);
        };
        let ledger = &self.ports.ledger;
        let version = ledger.version(&trial.version).await.map_err(later)?;
        let Some(version) = version.filter(|version| version.author != *person) else {
            return Ok(None);
        };
        let wish = ledger.shared_wish(&version.family).await.map_err(later)?;
        let is_ours = wish.is_some_and(|wish| wish.open.is_some());
        Ok(is_ours.then(|| told(trial, version)))
    }

    /// The first answer counts, and a yes after the time counts as none. If it is not offered any more, the yes is refused with
    /// the reason, the trial goes on, and a no ends it. `Joined` means that the ledger knows it, too.
    pub async fn yes(
        &self,
        person: &PersonId,
        version: &VersionId,
        epoch: Epoch,
    ) -> Result<Stands, Problem> {
        let family = self.family(version).await?;
        let row = self.row(person).await?;
        if let Some(trial) = row.trial_at(self.ports.clock.now())
            && trial.epoch == epoch
        {
            // Or a yes to one version would be asked about, and another one accepted.
            if trial.version != *version {
                return Err(Problem::NoSuchVersion);
            }
            self.offered(person, version).await?;
        }
        // Also if the row has no such trial: an earlier answer can still be on its way, and this waits for it.
        match self.change(person, &AccessChange::Accept { epoch }).await {
            Ok(_)
            | Err(ChangeError::NotAllowed(AccessError::NoSuchTrial | AccessError::TrialOver)) => {
                self.how_it_ended(person, &family).await
            }
            Err(error) => Err(refused(error)),
        }
    }

    pub async fn no(
        &self,
        person: &PersonId,
        version: &VersionId,
        epoch: Epoch,
    ) -> Result<Stands, Problem> {
        let family = self.family(version).await?;
        self.end_trial(person, epoch).await?;
        self.how_it_ended(person, &family).await
    }

    fn is_an_owner(&self, person: &PersonId) -> Result<(), Problem> {
        if self.owners.contains(person) {
            Ok(())
        } else {
            Err(NotOpened::NotAnOwner.into())
        }
    }

    /// The wish, for one of the owners, and what was said about it.
    async fn of_an_owner(
        &self,
        by: &PersonId,
        family: &FamilyId,
    ) -> Result<(SharedWish, Open), Problem> {
        self.is_an_owner(by)?;
        let wish = self.ports.ledger.shared_wish(family).await;
        let wish = wish.map_err(later)?.ok_or(Problem::NoSuchVersion)?;
        let open = wish.open.clone().ok_or(Problem::NoSuchVersion)?;
        Ok((wish, open))
    }

    /// Each click is this one write. If somebody has changed what it has read, nothing happens.
    async fn write(&self, family: &FamilyId, was: &Open, now: &Open) -> Result<(), LedgerError> {
        self.ports.ledger.change_open(family, Some(was), now).await
    }

    /// `None`: there is no such version, or it is somebody else's. Nobody learns which.
    pub async fn own(
        &self,
        author: &PersonId,
        version: &VersionId,
    ) -> Result<Option<VersionRecord>, Problem> {
        let row = self.ports.ledger.version(version).await.map_err(later)?;
        Ok(row.filter(|row| row.author == *author))
    }

    /// The family of a version that somebody has offered.
    async fn family(&self, version: &VersionId) -> Result<FamilyId, Problem> {
        let ledger = &self.ports.ledger;
        let row = ledger.version(version).await.map_err(later)?;
        let family = row.ok_or(Problem::NoSuchVersion)?.family;
        let wish = ledger.shared_wish(&family).await.map_err(later)?;
        let is_ours = wish.is_some_and(|wish| wish.open.is_some());
        is_ours.then_some(family).ok_or(Problem::NoSuchVersion)
    }

    /// Exactly this version is offered to them now. Gives their row of that moment.
    async fn offered(
        &self,
        person: &PersonId,
        version: &VersionId,
    ) -> Result<PersonAccess, Problem> {
        let family = self.family(version).await?;
        let row = self.row(person).await?;
        // The updates come before the versions (`seen`), and the wish last: an owner's no counts at once.
        let seen = self.seen().await?;
        let wish = self.ports.ledger.shared_wish(&family).await;
        let wish = wish.map_err(later)?.ok_or(Problem::NoSuchVersion)?;
        let author = seen.versions.iter().find(|row| row.id == *version);
        let author = &author.ok_or(Problem::NoSuchVersion)?.author;
        let roles = (self.role(person).await?, self.role(author).await?);
        if offer(&seen.facts(person, roles, &row, &wish))? != *version {
            // The page is old: there is a newer build.
            return Err(NotOffered::NotOpen.into());
        }
        Ok(row)
    }

    async fn shown(&self, trial: &Trial) -> Result<Trying, Problem> {
        let version = self.ports.ledger.version(&trial.version).await;
        let version = version.map_err(later)?.ok_or(Problem::NoSuchVersion)?;
        Ok(told(trial, version))
    }

    /// How it stands now, when no answer is on its way any more.
    async fn how_it_ended(&self, person: &PersonId, family: &FamilyId) -> Result<Stands, Problem> {
        let ledger = &self.ports.ledger;
        let row = self.row(person).await?;
        // After the row: whatever it names is in the ledger by then.
        let versions = ledger.versions().await.map_err(later)?;
        let wish = ledger.shared_wish(family).await.map_err(later)?;
        let wish = wish.ok_or(Problem::NoSuchVersion)?;
        if !uses(row.version(), &wish, &versions) {
            return Ok(Stands::Ended);
        }
        if !wish.joined.contains(person) && !is_author(person, &wish, &versions) {
            ledger.add_joined(family, person).await.map_err(later)?;
        }
        Ok(Stands::Joined)
    }

    async fn seen(&self) -> Result<Seen, Problem> {
        let Ports {
            ledger, release, ..
        } = &self.ports;
        // The updates come first: what failed in one of them loses its build before that update is cleared up.
        let updates = ledger.updates().await.map_err(later)?;
        let versions = ledger.versions().await.map_err(later)?;
        let live = release.live(&World::Live).await.map_err(later)?;
        Ok(Seen {
            versions,
            live: live.release,
            updates,
        })
    }

    /// From the live database, at each click. `None`: it has no such person.
    async fn role(&self, person: &PersonId) -> Result<Option<Role>, Problem> {
        let role = self.ports.store.role(&World::Live, person).await;
        role.map_err(later)
    }

    async fn row(&self, person: &PersonId) -> Result<PersonAccess, Problem> {
        let row = self.ports.store.access(&World::Live, person).await;
        row.map_err(later)?
            .ok_or_else(|| later("we don't know this person"))
    }

    /// One transaction on the person's row. If it gives no answer, nobody knows whether it counted or is still
    /// on its way. The same call again waits for the row, so its answer is true.
    async fn change(
        &self,
        person: &PersonId,
        change: &AccessChange,
    ) -> Result<PersonAccess, ChangeError> {
        let Ports { store, clock, .. } = &self.ports;
        let send = || store.change_access(&World::Live, person, change, clock.now());
        match send().await {
            Err(ChangeError::Store(StoreError::Unknown { .. })) => send().await,
            answer => answer,
        }
    }

    /// Done when this trial is over, whoever ended it.
    async fn end_trial(&self, person: &PersonId, epoch: Epoch) -> Result<(), Problem> {
        let end = AccessChange::EndTrial { epoch };
        match self.change(person, &end).await {
            Ok(_) | Err(ChangeError::NotAllowed(AccessError::NoSuchTrial)) => Ok(()),
            Err(error) => Err(refused(error)),
        }
    }
}

impl Seen {
    fn facts<'a>(
        &'a self,
        person: &'a PersonId,
        (role, author_role): (Option<Role>, Option<Role>),
        row: &'a PersonAccess,
        wish: &'a SharedWish,
    ) -> Facts<'a> {
        Facts {
            person,
            role,
            author_role,
            row,
            wish,
            versions: &self.versions,
            live: &self.live,
            updates: &self.updates,
        }
    }
}

/// The row of a wish that nobody has offered before. `None`: this version has no build.
fn new_wish(row: &VersionRecord, open: Option<Open>) -> Option<SharedWish> {
    Some(SharedWish {
        family: row.family.clone(),
        wishes: vec![NamedWish {
            version: row.id.clone(),
            family: row.family.clone(),
            build: row.build.as_ref()?.hash.clone(),
            author: row.author.clone(),
        }],
        joined: BTreeSet::new(),
        factory: None,
        open,
    })
}

fn told(trial: &Trial, version: VersionRecord) -> Trying {
    Trying {
        version: version.id,
        author: version.author,
        words: version.words,
        epoch: trial.epoch,
        until: trial.until,
    }
}

fn entry(
    wish: &SharedWish,
    seen: &Seen,
    everyone: &[(PersonId, PersonAccess)],
) -> Result<Entry, Problem> {
    let Seen { versions, live, .. } = seen;
    let of_the_family = |id: &AppVersion| {
        let mut rows = versions.iter().filter(|row| row.family == wish.family);
        rows.find(|row| AppVersion::Wish(row.id.clone()) == *id)
    };
    let newest = versions.iter().rev().find(|row| row.family == wish.family);
    let newest = newest.ok_or_else(|| later("a wish that was offered has no version"))?;
    let approved = wish.open.as_ref().and_then(|open| open.approved.as_ref());
    let approved = approved.map(|yes| &yes.build);
    let others = everyone
        .iter()
        .filter(|(person, _)| *person != newest.author);
    let used: Vec<_> = others
        .filter_map(|(_, row)| of_the_family(row.version()))
        .collect();
    let is_unread = |row: &&&VersionRecord| row.build.as_ref().map(|build| &build.hash) != approved;
    let standing = stands(wish, versions, live);
    // Their rows still name it, and the router gives them the normal app.
    let is_over = standing == Standing::TakenBack;
    Ok(Entry {
        family: wish.family.clone(),
        version: current(wish, versions, live).cloned(),
        author: newest.author.clone(),
        words: newest.words.clone(),
        standing,
        used_by: if is_over { 0 } else { used.len() },
        unread_by: if is_over {
            0
        } else {
            used.iter().filter(is_unread).count()
        },
    })
}

/// The build of a click, for the page.
pub fn build_of(entry: &Entry) -> Option<&BuildHash> {
    let version = entry.version.as_ref()?;
    version.build.as_ref().map(|build| &build.hash)
}
