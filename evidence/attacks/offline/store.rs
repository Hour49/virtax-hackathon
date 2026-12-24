//! A database with three things that the attacks need: as many places as our connection pool has, a
//! switch for the epoch, and one for the limit of a sender.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use tokio::sync::{Semaphore, SemaphorePermit, watch};
use yours_core::Answer;
use yours_core::access::Arrived;
use yours_core::access::{PersonAccess, Role};
use yours_core::formats::class_app_v1::{ExtraRef, Read, Write};
use yours_core::formats::class_app_v2;
use yours_core::ids::{ExtraKey, FamilyId, JobId, PersonId, SaveStep};
use yours_core::ports::live::{
    AccessChange, ChangeError, DataError, Job, LiveStore, Saved, Session, StoreError,
};
use yours_core::secret::Secret;
use yours_core::serves::World;
use yours_core::time::Time;
use yours_testkit::build::Visitor;

/// `MOST_CONNECTIONS` of `crates/adapters/postgres/src/v1/pool.rs`, which is private to it.
pub const PLACES: usize = 16;

/// How many are where, now.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Seen {
    pub inside: Vec<PersonId>,
    /// They wait until somebody leaves.
    pub in_line: Vec<PersonId>,
}

pub struct Store {
    pub inner: Arc<dyn LiveStore>,
    places: Semaphore,
    pub seen: watch::Sender<Seen>,
    /// Nobody of these gets an answer, and they keep their places. It stands for a slow question.
    pub held: watch::Sender<Vec<PersonId>>,
    /// Switched off: every save is told to have the epoch that the person has now.
    pub checks_epoch: bool,
    /// Switched off: every save is told a time three hours after the one before. So a sender never has
    /// more than 8 in 24 hours, and 8 of the longest in plain letters are 64 KiB.
    pub limits_senders: AtomicBool,
    late_saves: AtomicU64,
}

fn leaves(from: &mut Vec<PersonId>, person: &PersonId) {
    let place = from.iter().position(|one| one == person).unwrap();
    from.remove(place);
}

impl Store {
    pub fn new(inner: Arc<dyn LiveStore>, places: usize, checks_epoch: bool) -> Self {
        Self {
            inner,
            places: Semaphore::new(places),
            seen: watch::Sender::default(),
            held: watch::Sender::default(),
            checks_epoch,
            limits_senders: AtomicBool::new(true),
            late_saves: AtomicU64::new(0),
        }
    }

    fn time_of_save(&self, now: Time) -> Time {
        if self.limits_senders.load(Ordering::Relaxed) {
            return now;
        }
        // A day later than what was saved before the switch.
        let number = self.late_saves.fetch_add(1, Ordering::Relaxed);
        now.plus(86_400 + number * 3 * 3600)
    }

    async fn comes_in(&self, person: &PersonId) -> SemaphorePermit<'_> {
        let place = match self.places.try_acquire() {
            Ok(place) => place,
            Err(_) => {
                self.seen
                    .send_modify(|seen| seen.in_line.push(person.clone()));
                let place = self.places.acquire().await.unwrap();
                self.seen
                    .send_modify(|seen| leaves(&mut seen.in_line, person));
                place
            }
        };
        self.seen
            .send_modify(|seen| seen.inside.push(person.clone()));
        let mut held = self.held.subscribe();
        held.wait_for(|held| !held.contains(person)).await.unwrap();
        place
    }

    fn goes(&self, person: &PersonId, place: SemaphorePermit<'_>) {
        self.seen
            .send_modify(|seen| leaves(&mut seen.inside, person));
        drop(place);
    }

    /// The same request, but with the epoch that the real check wants to see.
    async fn with_current_epoch(&self, from: &Arrived, by: Visitor) -> Arrived {
        let row = self
            .inner
            .access(&World::Live, from.person())
            .await
            .unwrap();
        let visitor = Visitor {
            person: from.person().clone(),
            epoch: row.unwrap().epoch(),
            ..by
        };
        visitor.arrive()
    }
}

impl LiveStore for Store {
    fn read<'a>(
        &'a self,
        from: &'a Arrived,
        read: &'a Read,
        now: Time,
    ) -> Answer<'a, serde_json::Value, DataError> {
        Box::pin(async move {
            let place = self.comes_in(from.person()).await;
            let answer = self.inner.read(from, read, now).await;
            self.goes(from.person(), place);
            answer
        })
    }

    fn save<'a>(
        &'a self,
        from: &'a Arrived,
        step: SaveStep,
        write: &'a Write,
        now: Time,
    ) -> Answer<'a, Saved, DataError> {
        Box::pin(async move {
            let place = self.comes_in(from.person()).await;
            let now = self.time_of_save(now);
            let answer = if self.checks_epoch {
                self.inner.save(from, step, write, now).await
            } else {
                let by = crate::room::on_the_hostile_version(from.person().as_str());
                let from = self.with_current_epoch(from, by.at(now)).await;
                self.inner.save(&from, step, write, now).await
            };
            self.goes(from.person(), place);
            answer
        })
    }

    // No attack here speaks contract 2, so nothing is switched off for it.
    fn read_v2<'a>(
        &'a self,
        from: &'a Arrived,
        read: &'a class_app_v2::Read,
        now: Time,
    ) -> Answer<'a, serde_json::Value, DataError> {
        self.inner.read_v2(from, read, now)
    }

    fn save_v2<'a>(
        &'a self,
        from: &'a Arrived,
        step: SaveStep,
        write: &'a class_app_v2::Write,
        now: Time,
    ) -> Answer<'a, Saved, DataError> {
        self.inner.save_v2(from, step, write, now)
    }

    fn record<'a>(
        &'a self,
        world: &'a World,
        person: &'a PersonId,
        record: &'a ExtraRef,
    ) -> Answer<'a, Option<serde_json::Value>, StoreError> {
        self.inner.record(world, person, record)
    }

    fn records<'a>(
        &'a self,
        world: &'a World,
        person: &'a PersonId,
        family: &'a FamilyId,
    ) -> Answer<'a, Vec<ExtraKey>, StoreError> {
        self.inner.records(world, person, family)
    }

    fn role<'a>(
        &'a self,
        world: &'a World,
        person: &'a PersonId,
    ) -> Answer<'a, Option<Role>, StoreError> {
        self.inner.role(world, person)
    }

    fn access<'a>(
        &'a self,
        world: &'a World,
        person: &'a PersonId,
    ) -> Answer<'a, Option<PersonAccess>, StoreError> {
        self.inner.access(world, person)
    }

    fn everyone<'a>(
        &'a self,
        world: &'a World,
    ) -> Answer<'a, Vec<(PersonId, PersonAccess)>, StoreError> {
        self.inner.everyone(world)
    }

    fn change_access<'a>(
        &'a self,
        world: &'a World,
        person: &'a PersonId,
        change: &'a AccessChange,
        now: Time,
    ) -> Answer<'a, PersonAccess, ChangeError> {
        self.inner.change_access(world, person, change, now)
    }

    fn add_session<'a>(&'a self, session: &'a Session) -> Answer<'a, (), StoreError> {
        self.inner.add_session(session)
    }

    fn session<'a>(
        &'a self,
        key: &'a Secret<String>,
        now: Time,
    ) -> Answer<'a, Option<Session>, StoreError> {
        self.inner.session(key, now)
    }

    fn end_session<'a>(&'a self, key: &'a Secret<String>) -> Answer<'a, (), StoreError> {
        self.inner.end_session(key)
    }

    fn add_job<'a>(&'a self, job: &'a Job) -> Answer<'a, (), StoreError> {
        self.inner.add_job(job)
    }

    fn waiting_jobs(&self) -> Answer<'_, Vec<Job>, StoreError> {
        self.inner.waiting_jobs()
    }

    fn finish_job<'a>(&'a self, job: &'a JobId) -> Answer<'a, (), StoreError> {
        self.inner.finish_job(job)
    }
}
