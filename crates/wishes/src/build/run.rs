//! One run of a check, in a test world of its own.

use super::NotUsable;
use super::app::App;
use super::steps::{Job, Stop, later};
use std::collections::BTreeSet;
use std::future::poll_fn;
use std::task::Poll;
use yours_core::formats::check::Check;
use yours_core::ids::TestWorldId;
use yours_core::ports::fleet::{MadeFor, Retire, TestWorld, WorldCopy};
use yours_core::ports::live::{AccessChange, ChangeError};
use yours_core::ports::versions::{CheckError, CheckRun};
use yours_core::serves::{AppVersion, Serves, World};

/// How often a run is tried while our own side fails.
const RUNS: u8 = 3;

/// In seconds. There is no timer here: the clock is asked whenever the run goes on. Each page has a
/// limit of its own, so this one is at most one page late.
const LONGEST_RUN: u64 = 120;

impl Job {
    /// The check in the app without the wish.
    pub(super) async fn run(&self, app: &App, check: &Check) -> Result<CheckRun, Stop> {
        let mut run = self.run_once(app, check).await;
        for _ in 1..RUNS {
            if !matches!(run, Err(Stop::Visit { .. })) {
                break;
            }
            run = self.run_once(app, check).await;
        }
        run
    }

    async fn run_once(&self, app: &App, check: &Check) -> Result<CheckRun, Stop> {
        let version = &self.asked.wish.version;
        let copy = WorldCopy {
            made_for: self.made_for(),
            app: app.parent.clone(),
            serves: Serves::Shared {
                version: version.clone(),
            },
            database: app.school.clone(),
        };
        let run = match self.tools.ports.fleet.copy_world(&copy).await {
            Ok(world) => self.run_in(&world, check).await,
            Err(error) => Err(error.into()),
        };
        // Also after trouble, and if `copy_world` gave no answer: the wish may wait for hours, and two
        // machines with it.
        self.remove_worlds().await?;
        run
    }

    fn made_for(&self) -> MadeFor {
        MadeFor::Check(self.asked.wish.version.clone())
    }

    /// Every test world of this wish, also one that nobody can name.
    pub(super) async fn remove_worlds(&self) -> Result<(), Stop> {
        let worlds = Retire::Worlds(self.made_for());
        let removed = self.tools.ports.fleet.retire(&worlds).await;
        removed.map_err(|error| Stop::Left {
            why: error.to_string(),
        })
    }

    async fn run_in(&self, world: &TestWorld, check: &Check) -> Result<CheckRun, Stop> {
        self.let_in(&world.id, check).await?;
        let (checks, clock) = (&self.tools.ports.checks, &self.tools.ports.clock);
        let started = clock.now();
        let mut run = checks.run(check, Some(&self.asked.wish.family), world);
        let ended = poll_fn(|context| {
            if clock.now().since(started) > LONGEST_RUN {
                return Poll::Ready(None);
            }
            run.as_mut().poll(context).map(Some)
        });
        let scenes = check.scenes.as_slice().iter();
        let steps: usize = scenes.map(|scene| scene.steps.as_slice().len()).sum();
        match ended.await {
            // Whoever reads a run takes a step without a result for one that went well.
            Some(Ok(run)) if run.steps.len() != steps => {
                let results = run.steps.len();
                Err(later(format!(
                    "a run has {results} results for {steps} steps"
                )))
            }
            Some(Ok(run)) => Ok(run),
            Some(Err(CheckError::BadCheck { why })) => Err(NotUsable(why).into()),
            Some(Err(CheckError::Visit(error))) => Err(Stop::Visit {
                why: error.to_string(),
            }),
            // The app was fine before the wish, so it is not the fault of the check.
            None => Err(Stop::Visit {
                why: format!("a run without the wish took more than {LONGEST_RUN} seconds"),
            }),
        }
    }

    /// Everybody in the check may use the version, and save. In a new test world the gate is closed, and
    /// all people are on the main app. This takes the ID of a test world, so it can never be the live
    /// one.
    async fn let_in(&self, world: &TestWorldId, check: &Check) -> Result<(), Stop> {
        let ports = &self.tools.ports;
        let world = World::Test(world.clone());
        ports.release.open_gate(&world).await.map_err(later)?;
        let scenes = check.scenes.as_slice().iter();
        let people: BTreeSet<_> = scenes.map(|scene| &scene.person).collect();
        let change = AccessChange::MoveTo(AppVersion::Wish(self.asked.wish.version.clone()));
        for person in people {
            let now = ports.clock.now();
            let moved = ports.store.change_access(&world, person, &change, now);
            match moved.await {
                // The runner refuses a check with a stranger, in its own words.
                Ok(_) | Err(ChangeError::NoSuchPerson) => {}
                Err(error) => return Err(later(error)),
            }
        }
        Ok(())
    }
}
