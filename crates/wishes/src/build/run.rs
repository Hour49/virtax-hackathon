//! One run of a check, in a test world of its own.

use super::app::{App, Start, sources};
use super::steps::{Job, Stop, later, left, no_answer};
use super::{No, NotUsable};
use crate::kind::HasKind;
use crate::owner::ForOwner;
use std::collections::BTreeSet;
use std::future::poll_fn;
use std::slice;
use std::task::Poll;
use std::time::Duration;
use yours_core::Answer;
use yours_core::files::on_the_main_app;
use yours_core::formats::change::SourceFile;
use yours_core::formats::check::Check;
use yours_core::ids::{FamilyId, MachineId, TestWorldId};
use yours_core::machine::MachineState;
use yours_core::ports::fleet::{MadeFor, Retire, TestWorld, WorldCopy};
use yours_core::ports::guest::{DialError, Limits, Method, PageRequest};
use yours_core::ports::live::{AccessChange, ChangeError};
use yours_core::ports::platform::PlatformError;
use yours_core::ports::versions::{CheckError, CheckRun, VisitError};
use yours_core::serves::{AppVersion, Serves, World};
use yours_core::time::Time;

/// How often a run is tried while our own side fails.
const RUNS: u8 = 3;

/// In seconds. There is no timer here: the clock is asked whenever the run goes on. Each page has a
/// limit of its own, so this one is at most one page late.
const LONGEST_RUN: u64 = 120;

/// For finding out if the app starts, and why not.
const LIMITS: Limits = Limits {
    time: Duration::from_secs(10),
    bytes: 64 << 10,
};

/// What a test world is made of.
pub(super) struct Fresh<'a> {
    pub copy: WorldCopy,
    /// All of them go into the main app. Those of the wishes below are among them.
    pub files: Vec<SourceFile>,
    /// Those of the change. Only they say if it is in the app.
    pub changed: &'a [SourceFile],
}

impl Job {
    /// The app with these changed files, or without the wish if there are none.
    pub(super) async fn fresh<'a>(
        &self,
        app: &App,
        changed: &'a [SourceFile],
    ) -> Result<Fresh<'a>, Stop> {
        let Start { main, below } = self.start_of(app).await?;
        let version = self.asked.wish.version.clone();
        Ok(Fresh {
            copy: WorldCopy {
                made_for: self.made_for(),
                app: main,
                serves: Serves::Shared { version },
                database: app.school.clone(),
                beside: None,
            },
            files: on_the_main_app(&sources(&app.files), &below, changed),
            changed,
        })
    }

    /// The check in the app with these changed files, or without the wish if there are none. The family is
    /// the one that the check was made for.
    pub(super) async fn run(
        &self,
        app: &App,
        changed: &[SourceFile],
        family: &FamilyId,
        check: &Check,
    ) -> Result<CheckRun, Stop> {
        let fresh = self.fresh(app, changed).await?;
        let run_once = || self.run_once(&fresh, family, check);
        let mut run = run_once().await;
        let mut is_silent = matches!(run, Err(Stop::NoAnswer { .. }));
        for _ in 1..RUNS {
            if !matches!(run, Err(Stop::Visit { .. } | Stop::NoAnswer { .. })) {
                break;
            }
            run = run_once().await;
            is_silent &= matches!(run, Err(Stop::NoAnswer { .. }));
        }
        // As our own trouble, a version that hangs up on purpose would keep its wish waiting for ever, and every wish on
        // top of it. One run or two can still be our own trouble. Without any file, it is the app that people use.
        let (kind, why) = match run {
            Err(Stop::NoAnswer { kind, why }) if is_silent && !fresh.files.is_empty() => {
                (kind, why)
            }
            run => return run,
        };
        let (wish, with_the_change) = (&self.asked.wish.version, !changed.is_empty());
        tracing::warn!(%wish, with_the_change, kind, "a changed app gave no answer in any run");
        if with_the_change {
            let why = format!(
                "With this change, a request of the test got no whole answer, or one that is too large. The \
                 test ran {RUNS} times."
            );
            return Err(NotUsable(why).into());
        }
        let why = format!(
            "The main app started in {RUNS} test worlds, and worked in none of them with the wishes below. The \
             last time: {why}"
        );
        let reason = ForOwner::BelowDoesNotWork;
        Err(Stop::No(No::Owner { reason, why }))
    }

    async fn run_once(
        &self,
        fresh: &Fresh<'_>,
        family: &FamilyId,
        check: &Check,
    ) -> Result<CheckRun, Stop> {
        let run = match self.new_world(fresh, slice::from_ref(check)).await {
            Ok(world) => {
                let is_with_it = !fresh.changed.is_empty();
                let run = self.run_in(&world, is_with_it, family, check).await;
                self.unless_taken(&world, run).await
            }
            Err(stop) => Err(stop),
        };
        // Also after trouble, and if `copy_world` gave no answer: the wish may wait for hours, and two
        // machines with it.
        self.remove_worlds().await?;
        run
    }

    /// A test world with this app in it, and everybody in these checks may use it. Whoever asks for it calls
    /// `remove_worlds`, also after an error.
    pub(super) async fn new_world(
        &self,
        fresh: &Fresh<'_>,
        checks: &[Check],
    ) -> Result<TestWorld, Stop> {
        // No file of any wish is in it yet, so an error is our own trouble.
        let world = self.tools.ports.fleet.copy_world(&fresh.copy).await?;
        let ready = self.get_ready(&world, fresh, checks).await;
        self.unless_taken(&world, ready).await?;
        Ok(world)
    }

    async fn get_ready(
        &self,
        world: &TestWorld,
        fresh: &Fresh<'_>,
        checks: &[Check],
    ) -> Result<(), Stop> {
        let Fresh {
            copy,
            files,
            changed,
        } = fresh;
        let connected = self.tools.databases.connect(&copy.made_for, world).await;
        connected.map_err(later)?;
        if !files.is_empty() {
            let written = self.tools.ports.workspace.write(&world.app, files).await;
            written.map_err(later)?;
            self.starts(&world.app, changed).await?;
        }
        self.let_in(&world.id, checks).await
    }

    /// What came of something in this world, if the world was there to the end. Our own side takes it away when the live
    /// database needs its room (`yours_updates::switch`), and a page that is cut off by that looks like one that the
    /// version has broken. Its row says so before its machine is touched. No version can cause that, so none can make its
    /// wish wait with it.
    pub(super) async fn unless_taken<T>(
        &self,
        world: &TestWorld,
        came: Result<T, Stop>,
    ) -> Result<T, Stop> {
        let row = self.tools.ports.ledger.machine(&world.app).await;
        let row = row.map_err(later)?;
        if row.is_some_and(|row| row.state == MachineState::Running) {
            return came;
        }
        Err(later("fleet: a test world was taken away"))
    }

    fn made_for(&self) -> MadeFor {
        MadeFor::Check(self.asked.wish.version.clone())
    }

    /// Every test world of this wish, also one that nobody can name. The database goes before its machine, and if
    /// that fails, the machine goes anyway.
    pub(super) async fn remove_worlds(&self) -> Result<(), Stop> {
        let made_for = self.made_for();
        let disconnected = self.tools.databases.disconnect(&made_for).await;
        let worlds = Retire::Worlds(made_for);
        let removed = self.tools.ports.fleet.retire(&worlds).await;
        removed.map_err(left)?;
        disconnected.map_err(left)
    }

    /// `None`: it is over `LONGEST_RUN` since `started`.
    pub(super) async fn in_time(
        &self,
        started: Time,
        mut run: Answer<'_, CheckRun, CheckError>,
    ) -> Option<Result<CheckRun, CheckError>> {
        let clock = &self.tools.ports.clock;
        poll_fn(|context| {
            if clock.now().since(started) > LONGEST_RUN {
                return Poll::Ready(None);
            }
            run.as_mut().poll(context).map(Some)
        })
        .await
    }

    async fn run_in(
        &self,
        world: &TestWorld,
        is_with_it: bool,
        family: &FamilyId,
        check: &Check,
    ) -> Result<CheckRun, Stop> {
        let ports = &self.tools.ports;
        let started = ports.clock.now();
        let run = ports.checks.run(check, Some(family), world);
        let ended = self.in_time(started, run).await;
        let steps = check.count_steps();
        let stops = |kind, why| Err(Stop::Visit { kind, why });
        match ended {
            // `without_the_wish` takes a step without a result for one that went well.
            Some(Ok(run)) if run.steps.len() != steps => {
                let results = run.steps.len();
                Err(Stop::Later {
                    kind: "check: a run has not one result for each step",
                    why: format!("a run has {results} results for {steps} steps"),
                })
            }
            Some(Ok(run)) => Ok(run),
            // It cannot change any more, and the code is not at fault.
            Some(Err(CheckError::BadCheck { why })) if is_with_it => {
                let reason = ForOwner::CheckNotUsable;
                Err(Stop::No(No::Owner { reason, why }))
            }
            Some(Err(CheckError::NotTyped { why })) if is_with_it => Err(Stop::NotTyped { why }),
            Some(Err(CheckError::BadCheck { why } | CheckError::NotTyped { why })) => {
                Err(NotUsable(why).into())
            }
            // With files of a wish in it, `/health` was fine in this world. If the machine is gone now, that can be
            // the doing of that wish, too.
            Some(Err(CheckError::Visit(error @ VisitError::Dial(_)))) => Err(no_answer(error)),
            // The app answered, so another run would show the same.
            Some(Err(CheckError::Visit(error @ VisitError::NotShown { .. }))) if is_with_it => {
                Err(NotUsable(format!("With this change, {error}")).into())
            }
            Some(Err(CheckError::NotBegun(error))) => stops(error.kind(), error.to_string()),
            Some(Err(CheckError::Visit(error))) => stops(error.kind(), error.to_string()),
            None if is_with_it => Err(NotUsable(format!(
                "The test did not end within {LONGEST_RUN} seconds. The pages are too slow."
            ))
            .into()),
            // A slow app is not the fault of the check.
            None => Err(Stop::Visit {
                kind: "check: a run without the wish took too long",
                why: format!("a run without the wish took more than {LONGEST_RUN} seconds"),
            }),
        }
    }

    /// Does the app start with the files that were written into it? If not, and the change is among them, the AI reads
    /// why.
    async fn starts(&self, machine: &MachineId, changed: &[SourceFile]) -> Result<(), Stop> {
        let (ports, wish) = (&self.tools.ports, &self.asked.wish.version);
        let with_the_change = !changed.is_empty();
        let request = PageRequest {
            method: Method::Get,
            path: "/health".to_owned(),
            headers: vec![],
            body: vec![],
        };
        let silent = match ports.dialer.send(machine, &request, LIMITS).await {
            Ok(page) if page.status == 200 => return Ok(()),
            // Only this one is our own trouble: nothing of a wish has run yet. A page file that never ends is no
            // reason to wait.
            Err(error @ DialError::NotReached { .. }) => return Err(later(error)),
            // The AI hears only that the app does not start. It can be our own trouble all the same, so the log
            // says what `/health` did.
            Ok(page) => {
                let status = page.status;
                tracing::warn!(%wish, with_the_change, status, "a changed app is not healthy");
                no_answer("app: not healthy")
            }
            Err(error @ (DialError::NoAnswer { .. } | DialError::TooLarge)) => {
                let kind = error.kind();
                tracing::warn!(%wish, with_the_change, kind, "a changed app is not healthy");
                no_answer(error)
            }
        };
        if !with_the_change {
            return Err(silent);
        }
        let mut said = String::new();
        for file in changed {
            let command = ["php", "-l", file.path.as_str()].map(str::to_owned);
            let checked = ports.workspace.run(machine, &command, LIMITS).await;
            let checked = checked.map_err(|error| match error {
                // `/health` ran the change. If the machine is too busy now, or has ended, that can be its doing.
                PlatformError::Unknown { .. }
                | PlatformError::NotNow { .. }
                | PlatformError::Gone => no_answer(error),
                PlatformError::Refused { .. } | PlatformError::Full { .. } => later(error),
            })?;
            if checked.exit_code != 0 {
                said += String::from_utf8_lossy(&checked.output).trim();
                said += "\n";
            }
        }
        let said: String = said.trim_end().chars().take(2_000).collect();
        let why = if said.is_empty() {
            "The app does not start with this change, although its syntax is right. A page file must \
             return its array and print nothing, and each function may be declared only once."
                .to_owned()
        } else {
            format!("The app does not start with this change: {said}")
        };
        Err(NotUsable(why).into())
    }

    /// Everybody in the checks may use the version, and save. In a new test world the gate is closed, and
    /// all people are on the main app. This takes the ID of a test world, so it can never be the live
    /// one.
    async fn let_in(&self, world: &TestWorldId, checks: &[Check]) -> Result<(), Stop> {
        let ports = &self.tools.ports;
        let world = World::Test(world.clone());
        ports.release.open_gate(&world).await.map_err(later)?;
        let scenes = checks.iter().flat_map(|check| check.scenes.as_slice());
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
