//! Comparing wishes: one run of a check in a world of its own, and the pick.

use super::job::{Comparison, Stop};
use super::{Compared, LONGEST_RUN, Problem, Tools, later};
use crate::alike::{Alike, NotNamed, Run, alike, name_wishes};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};
use std::future::poll_fn;
use std::task::Poll;
use yours_core::formats::check::Check;
use yours_core::ids::{Hash, OperationId, PersonId, VersionId};
use yours_core::operation::{Made, OperationState, SoFar, StepState};
use yours_core::ports::fleet::{MadeFor, Retire, TestWorld, WorldCopy};
use yours_core::ports::ledger::LedgerError;
use yours_core::ports::live::{AccessChange, ChangeError};
use yours_core::ports::versions::{CheckError, CheckRun, VisitError};
use yours_core::serves::{AppVersion, Serves, World};
use yours_core::sharing::{NamedWish, Outcome, SharedWish};
use yours_core::version::{Build, Sharing};

/// The comparisons of the same wishes in the same order.
pub(super) struct Last {
    /// What the last one showed that got to its end.
    pub compared: Option<Compared>,
    pub is_open: bool,
    /// The ID for the next one.
    pub next: OperationId,
}

impl Comparison {
    /// The name of the step that makes this run.
    pub(super) fn step(at: usize) -> String {
        format!("run-{}", at + 1)
    }

    /// `made` gives what a step made, if it is done.
    pub(super) fn compared(
        &self,
        made: impl Fn(&str) -> Option<Made>,
    ) -> Result<Compared, Problem> {
        let mut found: BTreeMap<_, _> = self.found.iter().cloned().collect();
        for (at, run) in self.runs.iter().enumerate() {
            if let Some(made) = made(&Self::step(at)) {
                let outcome = Outcome::deserialize(made).map_err(later)?;
                found.insert(run.clone(), outcome);
            }
        }
        Ok(Compared {
            alike: alike(&self.named, &found),
            found,
        })
    }
}

/// The IDs follow from the wishes, so the ledger needs no list of comparisons.
fn id(wishes: &[VersionId], number: usize) -> Result<OperationId, Problem> {
    let wishes: Vec<_> = wishes.iter().map(VersionId::as_str).collect();
    let id = Hash::of(format!("share-compare/{number}/{}", wishes.join("/")).as_bytes());
    OperationId::new(id.as_str()).map_err(later)
}

impl Tools {
    pub(super) async fn last_comparison(&self, wishes: &[VersionId]) -> Result<Last, Problem> {
        let (mut compared, mut is_open, mut number) = (None, false, 1);
        loop {
            let next = id(wishes, number)?;
            let operation = self.ports.ledger.operation(&next).await.map_err(later)?;
            let Some(operation) = operation else {
                return Ok(Last {
                    compared,
                    is_open,
                    next,
                });
            };
            is_open = match operation.state {
                OperationState::Open | OperationState::Undoing => true,
                OperationState::Done | OperationState::Undone => false,
            };
            if operation.state == OperationState::Done {
                let steps = &operation.steps;
                let made = |name: &str| {
                    let step = steps.iter().find(|step| step.name == name)?;
                    match &step.state {
                        StepState::Done(made) => Some(made.clone()),
                        StepState::Waiting | StepState::Started | StepState::Undone => None,
                    }
                };
                if let Some(super::Plan::Compare(it)) = super::Plan::read(&operation)? {
                    compared = Some(it.compared(made)?);
                }
            }
            number += 1;
        }
    }

    /// The wishes as they are now, if they can be compared.
    pub(super) async fn name(
        &self,
        by: &PersonId,
        wishes: &[VersionId],
    ) -> Result<Vec<NamedWish>, Problem> {
        let ledger = &self.ports.ledger;
        let mut rows = Vec::new();
        for wish in wishes {
            let row = ledger.version(wish).await.map_err(later)?;
            rows.push(row.ok_or(Problem::NoSuchWish)?);
        }
        let live = self.ports.release.live(&World::Live).await.map_err(later)?;
        let named = name_wishes(by, &self.owners, &rows, &live.release)?;
        for wish in &named {
            // An update builds a shared version again as a private one, so the row alone doesn't tell.
            let shared = ledger.shared_wish(&wish.family).await.map_err(later)?;
            if shared.is_some() {
                return Err(NotNamed::AlreadyOnItsWay(wish.version.clone()).into());
            }
        }
        Ok(named)
    }

    /// One run in a world of its own. Only a world or a database that does not go away stops the comparison: its
    /// room would be lost.
    pub(super) async fn run(&self, run: &Run) -> Result<Outcome, Stop> {
        // An earlier run can have been cut off.
        self.remove_worlds(&run.version).await?;
        let shown = self.run_once(run).await;
        self.remove_worlds(&run.version).await?;
        Ok(shown.unwrap_or_else(|why| {
            let (version, check_of) = (run.version.as_str(), run.check_of.as_str());
            tracing::warn!(version, check_of, why, "a run of a check is unsure");
            Outcome::Unsure
        }))
    }

    /// The database goes before its machine, and if that fails, the machine goes anyway.
    async fn remove_worlds(&self, version: &VersionId) -> Result<(), Stop> {
        let made_for = MadeFor::Check(version.clone());
        let disconnected = self.databases.disconnect(&made_for).await;
        let removed = self.ports.fleet.retire(&Retire::Worlds(made_for)).await;
        removed.map_err(|error| Stop::Waits(later(error)))?;
        disconnected.map_err(|error| Stop::Waits(later(error)))
    }

    /// An error says why we don't know what the version does.
    async fn run_once(&self, run: &Run) -> Result<Outcome, String> {
        let app = self.build(&run.version).await?;
        let checked = self.build(&run.check_of).await?;
        let check = checked.check.to_run();
        let base = self.ports.ledger.base(&app.release).await;
        let base = base.map_err(text)?.ok_or("the release has no base")?;
        let copy = WorldCopy {
            made_for: MadeFor::Check(run.version.clone()),
            app: app.clean_point,
            serves: Serves::Shared {
                version: run.version.clone(),
            },
            database: base.school,
            beside: None,
        };
        let world = self.ports.fleet.copy_world(&copy).await.map_err(text)?;
        let connected = self.databases.connect(&copy.made_for, &world).await;
        connected.map_err(text)?;
        self.let_in(&world, &run.version, check).await?;
        let shown = self.within_the_time(run, check, &world).await?;
        outcome(check, shown)
    }

    async fn build(&self, version: &VersionId) -> Result<Build, String> {
        let row = self.ports.ledger.version(version).await.map_err(text)?;
        let build = row.and_then(|row| row.build);
        build.ok_or_else(|| format!("{version} has no build"))
    }

    /// In a new test world the gate is closed, and all people are on the main app.
    async fn let_in(
        &self,
        world: &TestWorld,
        version: &VersionId,
        check: &Check,
    ) -> Result<(), String> {
        let world = World::Test(world.id.clone());
        self.ports.release.open_gate(&world).await.map_err(text)?;
        let scenes = check.scenes.as_slice().iter();
        let people: BTreeSet<_> = scenes.map(|scene| &scene.person).collect();
        let change = AccessChange::MoveTo(AppVersion::Wish(version.clone()));
        for person in people {
            let now = self.ports.clock.now();
            let store = &self.ports.store;
            match store.change_access(&world, person, &change, now).await {
                // The runner refuses a check with a stranger, in its own words.
                Ok(_) | Err(ChangeError::NoSuchPerson) => {}
                Err(error) => return Err(text(error)),
            }
        }
        Ok(())
    }

    /// There is no timer here: the clock is asked whenever the run goes on. Each page has a limit of its own,
    /// so this one is at most one page late.
    async fn within_the_time(
        &self,
        run: &Run,
        check: &Check,
        world: &TestWorld,
    ) -> Result<Result<CheckRun, CheckError>, String> {
        let clock = &self.ports.clock;
        let started = clock.now();
        let mut running = self.ports.checks.run(check, Some(&run.family), world);
        let ended = poll_fn(|context| {
            if clock.now().since(started) > LONGEST_RUN {
                return Poll::Ready(None);
            }
            running.as_mut().poll(context).map(Some)
        });
        let ended = ended.await;
        ended.ok_or_else(|| format!("it took more than {LONGEST_RUN} seconds"))
    }

    /// Picks one if the runs allow it. It can run twice.
    pub(super) async fn pick(&self, asked: &Comparison, so_far: &SoFar) -> Result<(), Stop> {
        let compared = asked.compared(|step| so_far.made(step).cloned());
        let pick = match compared.map_err(Stop::Waits)?.alike {
            Alike::Same { pick } | Alike::Covers { pick } => pick,
            Alike::Different | Alike::NotKnown { .. } => return Ok(()),
        };
        let its = asked.named.iter().find(|wish| wish.version == pick);
        let its = its.ok_or_else(|| Stop::Waits(later("the pick was not named")))?;
        let ledger = &self.ports.ledger;
        let there = ledger.shared_wish(&its.family).await?;
        // An earlier run of this step can have added it.
        if there.is_none_or(|there| there.wishes != asked.named) {
            self.still_named(asked).await?;
            let wish = SharedWish {
                family: its.family.clone(),
                wishes: asked.named.clone(),
                joined: BTreeSet::new(),
                factory: None,
                open: None,
            };
            ledger.add_shared_wish(&wish).await?;
        }
        let (from, to) = (Sharing::Private, Sharing::Candidate);
        match ledger.set_sharing(&pick, from, to).await {
            // It is further on its way.
            Err(LedgerError::Changed) => Ok(()),
            set => Ok(set?),
        }
    }

    /// The runs take minutes. Meanwhile an author can have left, or an update can have come.
    async fn still_named(&self, asked: &Comparison) -> Result<(), Stop> {
        // Until an update is over, nobody can say what will become of the versions.
        self.no_update().await.map_err(Stop::Waits)?;
        let wishes: Vec<_> = asked
            .named
            .iter()
            .map(|wish| wish.version.clone())
            .collect();
        let named = match self.name(&asked.by, &wishes).await {
            Ok(named) => named,
            Err(problem @ Problem::Later { .. }) => return Err(Stop::Waits(problem)),
            Err(problem) => return Err(Stop::Fails(problem)),
        };
        let mut pairs = named.iter().zip(&asked.named);
        match pairs.find(|(now, then)| now != then) {
            Some((now, _)) => Err(Stop::Fails(NotNamed::NotUsable(now.version.clone()).into())),
            None => Ok(()),
        }
    }
}

fn text(error: impl ToString) -> String {
    error.to_string()
}

/// What a run shows about the version. An error is one that can be our own trouble.
fn outcome(check: &Check, shown: Result<CheckRun, CheckError>) -> Result<Outcome, String> {
    match shown {
        Ok(run) if run.passed(check) => Ok(Outcome::Passed),
        Ok(run) if run.steps.len() == check.count_steps() => Ok(Outcome::Failed),
        Ok(_) => Err("it ended before the last step".to_owned()),
        Err(
            CheckError::BadCheck { .. }
            | CheckError::NotTyped { .. }
            | CheckError::Visit(VisitError::NotShown { .. }),
        ) => Ok(Outcome::Failed),
        Err(
            error @ (CheckError::NotBegun(_)
            | CheckError::Visit(
                VisitError::NotATest | VisitError::Dial(_) | VisitError::Store(_),
            )),
        ) => Err(text(error)),
    }
}
