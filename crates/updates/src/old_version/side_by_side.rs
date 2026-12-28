//! The worlds of one test side by side, as many as there is room for (spec 05, "What runs side by side").
//!
//! The answer is always the one that they would give one after the other: the first world in their order that is
//! not fine decides. If it gives no clear answer while others are there, nobody can say whose fault it is. Then
//! all of them are asked again, one after the other.

use super::{Mixed, Plan, Stop, Turn, ours};
use crate::copy::WorldFailed;
use futures_util::StreamExt;
use futures_util::future::{AbortHandle, AbortRegistration, Abortable};
use futures_util::stream::FuturesUnordered;
use std::collections::BTreeSet;
use std::future::poll_fn;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::task::{Poll, Waker};
use yours_core::ids::{PersonId, TestWorldId};
use yours_core::machine::{MachineState, Purpose};
use yours_core::ports::fleet::{MadeFor, Retire};
use yours_core::serves::{AppVersion, Serves, World};

/// Each world has the new app and the old one.
const APPS: u64 = 2;

/// What can still be there of a world after its end. The last one counts most.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Left {
    Nothing,
    /// Nobody can name it, so only all worlds of the update can be removed together.
    Something,
    /// The fleet took the live database for a copy. Removing "all worlds" could remove it.
    LiveDatabase,
}

type Ended = (Result<(), Stop>, Left);

/// What both apps showed before anybody typed anything. It proves nothing in either half.
#[derive(Default)]
pub(super) struct Before(Mutex<Look>);

#[derive(Default)]
struct Look {
    texts: Option<Arc<BTreeSet<String>>>,
    waiting: Vec<Waker>,
}

impl Before {
    fn look(&self) -> MutexGuard<'_, Look> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn tell(&self, texts: BTreeSet<String>) {
        let mut look = self.look();
        look.texts = Some(Arc::new(texts));
        let waiting = std::mem::take(&mut look.waiting);
        drop(look);
        waiting.into_iter().for_each(Waker::wake);
    }

    pub async fn known(&self) -> Arc<BTreeSet<String>> {
        poll_fn(|context| {
            let mut look = self.look();
            if let Some(texts) = &look.texts {
                return Poll::Ready(texts.clone());
            }
            look.waiting.push(context.waker().clone());
            Poll::Pending
        })
        .await
    }
}

/// What the worlds of one round share.
#[derive(Default)]
struct Round {
    before: Before,
    /// So many worlds are being made. The fleet may not count them yet.
    making: AtomicUsize,
}

impl Mixed {
    pub(super) async fn all_worlds(&self, plan: &Plan<'_>) -> Result<(), Stop> {
        let turns = plan.turns();
        let fit = self.worlds_that_fit(0).await?;
        if fit > 1
            && let Some(answer) = self.side_by_side(plan, &turns, fit).await?
        {
            return answer;
        }
        let round = Round::default();
        for (at, turn) in turns.into_iter().enumerate() {
            let (_, never) = AbortHandle::new_pair();
            round.making.fetch_add(1, Ordering::AcqRel);
            let (ended, left) = self.one_world(plan, (at, turn), &round, never).await;
            if left == Left::Something {
                self.remove_all(plan).await?;
            }
            ended?;
        }
        Ok(())
    }

    /// `None`: there was trouble, and nobody knows whose fault it is.
    async fn side_by_side(
        &self,
        plan: &Plan<'_>,
        turns: &[Turn<'_>],
        fit: usize,
    ) -> Result<Option<Result<(), Stop>>, Stop> {
        let round = Round::default();
        let mut worlds = FuturesUnordered::new();
        let (mut stops, mut fit, mut left) = (Vec::<AbortHandle>::new(), fit, Left::Nothing);
        // The first world that is not fine, if there is one. No later one counts.
        let (mut counts, mut decides) = (turns.len(), None);
        loop {
            let begun = stops.len();
            for (at, turn) in turns.iter().enumerate().take(counts).skip(begun).take(fit) {
                let (stop, stopped) = AbortHandle::new_pair();
                stops.push(stop);
                round.making.fetch_add(1, Ordering::AcqRel);
                let world = self.one_world(plan, (at, *turn), &round, stopped);
                worlds.push(async move { (at, world.await) });
            }
            let Some((at, (ended, leaves))) = worlds.next().await else {
                break;
            };
            left = left.max(leaves);
            if let Err(stop) = ended
                && at < counts
            {
                (counts, decides) = (at, Some(stop));
                stops.iter().skip(at + 1).for_each(AbortHandle::abort);
            }
            if stops.len() < counts {
                let making = round.making.load(Ordering::Acquire);
                match self.worlds_that_fit(making).await {
                    // One that is alone may put an idle app to sleep.
                    Ok(now) => fit = now.max(usize::from(worlds.is_empty())),
                    // As if the next world had said it, because the others have to come to their end.
                    Err(stop) => (counts, decides) = (stops.len(), Some(stop)),
                }
            }
        }
        if left == Left::Something {
            self.remove_all(plan).await?;
        }
        match decides {
            None => Ok(Some(Ok(()))),
            Some(Stop::Unsafe(why)) => Ok(Some(Err(Stop::Unsafe(why)))),
            Some(_) if left == Left::LiveDatabase => Err(ours(WorldFailed::NotACopy)),
            Some(Stop::Unknown | Stop::Failed(_)) => Ok(None),
        }
    }

    /// From its beginning to its end. Whoever begins it counts it in `making`. The making of a world is never cut off: nobody could name what is there.
    async fn one_world(
        &self,
        plan: &Plan<'_>,
        (at, turn): (usize, Turn<'_>),
        round: &Round,
        stopped: AbortRegistration,
    ) -> Ended {
        let world = self.world(plan).await;
        round.making.fetch_sub(1, Ordering::AcqRel);
        let world = match world {
            Ok(world) => world,
            Err((stop, left)) => return (Err(stop), left),
        };
        let turn = self.turn(plan, &world, turn, &round.before, at == 0);
        // Whoever stopped it does not read its answer.
        let ended = Abortable::new(turn, stopped).await;
        self.removed(&world.new.id, ended.unwrap_or(Err(Stop::Unknown)))
            .await
    }

    /// Without this there is no answer.
    pub(super) async fn removed(&self, world: &TestWorldId, ended: Result<(), Stop>) -> Ended {
        match self.parts.copier.drop_world(world).await {
            Ok(()) => (ended, Left::Nothing),
            Err(error) => (Err(ours(error)), Left::Something),
        }
    }

    /// Only when none of them is in use.
    async fn remove_all(&self, plan: &Plan<'_>) -> Result<(), Stop> {
        let worlds = Retire::Worlds(MadeFor::Update(plan.update.clone()));
        self.parts.fleet.retire(&worlds).await.map_err(ours)
    }

    /// Beside so many worlds that are being made, and without keeping anybody out of their app: one app machine
    /// stays free for each app that somebody could open and that is not awake, and one more.
    async fn worlds_that_fit(&self, making: usize) -> Result<usize, Stop> {
        let kept = self.apps_that_sleep().await? + 1;
        let free = self.parts.fleet.free_room().await.map_err(ours)?;
        Ok(free.worlds(APPS, kept).saturating_sub(making))
    }

    async fn apps_that_sleep(&self) -> Result<usize, Stop> {
        let rows = self.parts.ledger.machines().await.map_err(ours)?;
        let awake = rows.iter().filter_map(|row| match &row.purpose {
            Purpose::App(serves)
                if row.world == World::Live && row.state == MachineState::Running =>
            {
                Some(serves)
            }
            Purpose::App(_) | Purpose::Database | Purpose::Workspace { .. } => None,
        });
        let awake: Vec<_> = awake.collect();
        let everyone = self.parts.live.everyone(&World::Live).await.map_err(ours)?;
        let now = self.parts.clock.now();
        let private = |person: &PersonId, version, epoch| Serves::Private {
            version,
            person: person.clone(),
            epoch,
        };
        let theirs = everyone.iter().flat_map(|(person, access)| {
            let uses = match access.version() {
                AppVersion::Main => None,
                AppVersion::Wish(version) => Some(private(person, version.clone(), access.epoch())),
            };
            let trial = access.trial_at(now);
            let tries = trial.map(|trial| private(person, trial.version.clone(), trial.epoch));
            uses.into_iter().chain(tries)
        });
        Ok(theirs.filter(|app| !awake.contains(&app)).count())
    }
}
