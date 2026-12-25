//! One run of a check, in a test world of its own.

use super::app::App;
use super::steps::{Job, Stop, later, left};
use super::{No, NotUsable};
use crate::kind::HasKind;
use crate::owner::ForOwner;
use std::collections::BTreeSet;
use std::future::poll_fn;
use std::task::Poll;
use std::time::Duration;
use yours_core::formats::change::SourceFile;
use yours_core::formats::check::Check;
use yours_core::ids::{FamilyId, MachineId, PointId, TestWorldId};
use yours_core::ports::fleet::{FleetError, MadeFor, Retire, TestWorld, WorldCopy};
use yours_core::ports::guest::{DialError, Limits, Method, PageRequest};
use yours_core::ports::live::{AccessChange, ChangeError};
use yours_core::ports::platform::PlatformError;
use yours_core::ports::versions::{CheckError, CheckRun, VisitError};
use yours_core::serves::{AppVersion, Serves, World};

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

impl Job {
    /// The check in the app with these changed files, or without the wish if there are none. The family is
    /// the one that the check was made for.
    pub(super) async fn run(
        &self,
        app: &App,
        files: &[SourceFile],
        family: &FamilyId,
        check: &Check,
    ) -> Result<CheckRun, Stop> {
        let mut run = self.run_once(app, files, family, check).await;
        let mut is_silent = matches!(run, Err(Stop::NoAnswer { .. }));
        let mut never_starts = matches!(run, Err(Stop::NoStart { .. }));
        for _ in 1..RUNS {
            if !matches!(
                run,
                Err(Stop::Visit { .. } | Stop::NoAnswer { .. } | Stop::NoStart { .. })
            ) {
                break;
            }
            run = self.run_once(app, files, family, check).await;
            is_silent &= matches!(run, Err(Stop::NoAnswer { .. }));
            never_starts &= matches!(run, Err(Stop::NoStart { .. }));
        }
        if let Err(Stop::NoStart { why, .. }) = &run
            && never_starts
        {
            let no = self.below_never_starts(app, why).await?;
            return Err(Stop::Below(no));
        }
        // As our own trouble, a version that hangs up on purpose would keep its wish waiting for ever. One run
        // or two can still be our own trouble.
        if let Err(silent @ Stop::NoAnswer { .. }) = &run
            && is_silent
            && !files.is_empty()
        {
            let (wish, kind) = (&self.asked.wish.version, silent.kind());
            tracing::warn!(%wish, kind, "a changed app gave no answer in any run");
            let why = format!(
                "With this change, a request of the test got no whole answer, or one that is too large. The \
                 test ran {RUNS} times."
            );
            return Err(NotUsable(why).into());
        }
        run
    }

    async fn run_once(
        &self,
        app: &App,
        files: &[SourceFile],
        family: &FamilyId,
        check: &Check,
    ) -> Result<CheckRun, Stop> {
        let copy = self.world_with(app.parent.clone(), app);
        let run = match self.tools.ports.fleet.copy_world(&copy).await {
            Ok(world) => match self.tools.databases.connect(&copy.made_for, &world).await {
                Ok(()) => self.run_in(&world, files, family, check).await,
                Err(error) => Err(later(error)),
            },
            Err(error) => Err(self.no_world(error)),
        };
        // Also after trouble, and if `copy_world` gave no answer: the wish may wait for hours, and two
        // machines with it.
        self.remove_worlds().await?;
        run
    }

    /// A test world with the app from this clean point, and with the test school.
    fn world_with(&self, app: PointId, App { school, .. }: &App) -> WorldCopy {
        let version = self.asked.wish.version.clone();
        WorldCopy {
            made_for: self.made_for(),
            app,
            serves: Serves::Shared { version },
            database: school.clone(),
            beside: None,
        }
    }

    /// Whoever made the version below can let its app hang or end its machine. Nobody can do that with the main app, so
    /// a wish on that one just waits.
    fn no_world(&self, error: FleetError) -> Stop {
        let can_be_the_parent = matches!(
            error,
            FleetError::CannotStart { .. } | FleetError::Platform(PlatformError::Refused { .. })
        );
        if can_be_the_parent && self.asked.wish.parent != AppVersion::Main {
            let (kind, why) = (error.kind(), error.to_string());
            return Stop::NoStart { kind, why };
        }
        error.into()
    }

    /// `why` is what the fleet said the last time. It can be our own side as well: virtax doesn't take our key, say, or
    /// the database of the world doesn't start. So the same world is made once with the main app in it. If that works, it
    /// is the version below, and the wish ends.
    async fn below_never_starts(&self, app: &App, why: &str) -> Result<No, Stop> {
        let ports = &self.tools.ports;
        let base = ports.ledger.base(&app.release).await.map_err(later)?;
        let main = base.ok_or(FleetError::NotBuilt)?.point;
        let made = ports.fleet.copy_world(&self.world_with(main, app)).await;
        self.remove_worlds().await?;
        made?;
        let below = &self.asked.wish.parent;
        let why = format!(
            "The version {below}, which it is built on, started in none of {RUNS} test worlds, and the main app \
             did. The last time: {why}"
        );
        let reason = ForOwner::BelowDoesNotWork;
        Ok(No::Owner { reason, why })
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

    async fn run_in(
        &self,
        world: &TestWorld,
        files: &[SourceFile],
        family: &FamilyId,
        check: &Check,
    ) -> Result<CheckRun, Stop> {
        let ports = &self.tools.ports;
        let is_with_it = !files.is_empty();
        if is_with_it {
            let written = ports.workspace.write(&world.app, files).await;
            written.map_err(later)?;
            self.starts(&world.app, files).await?;
        }
        self.let_in(&world.id, check).await?;
        let clock = &ports.clock;
        let started = clock.now();
        let mut run = ports.checks.run(check, Some(family), world);
        let ended = poll_fn(|context| {
            if clock.now().since(started) > LONGEST_RUN {
                return Poll::Ready(None);
            }
            run.as_mut().poll(context).map(Some)
        });
        let steps = check.count_steps();
        let stops = |kind, why| Err(Stop::Visit { kind, why });
        match ended.await {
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
            // With the change, `/health` was fine in this world. If the machine is gone now, that can be the
            // version's doing, too.
            Some(Err(CheckError::Visit(error @ VisitError::Dial(_)))) => Err(Stop::NoAnswer {
                kind: error.kind(),
                why: error.to_string(),
            }),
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

    /// Does the app start with these files? If not, the AI reads why.
    async fn starts(&self, machine: &MachineId, files: &[SourceFile]) -> Result<(), Stop> {
        let (ports, wish) = (&self.tools.ports, &self.asked.wish.version);
        let request = PageRequest {
            method: Method::Get,
            path: "/health".to_owned(),
            headers: vec![],
            body: vec![],
        };
        match ports.dialer.send(machine, &request, LIMITS).await {
            Ok(page) if page.status == 200 => return Ok(()),
            // Only this one is our own trouble: nothing of the change has run yet. A page file that never ends
            // is no reason to wait.
            Err(error @ DialError::NotReached { .. }) => return Err(later(error)),
            // The AI hears only that the app does not start. It can be our own trouble all the same, so the log
            // says what `/health` did.
            Ok(page) => tracing::warn!(%wish, status = page.status, "a changed app is not healthy"),
            Err(error @ (DialError::NoAnswer { .. } | DialError::TooLarge)) => {
                tracing::warn!(%wish, kind = error.kind(), "a changed app is not healthy");
            }
        }
        let mut said = String::new();
        for file in files {
            let command = ["php", "-l", file.path.as_str()].map(str::to_owned);
            let checked = ports.workspace.run(machine, &command, LIMITS).await;
            let checked = checked.map_err(|error| match error {
                // `/health` ran the change. If the machine is too busy now, or has ended, that can be its doing.
                PlatformError::Unknown { .. }
                | PlatformError::NotNow { .. }
                | PlatformError::Gone => Stop::NoAnswer {
                    kind: error.kind(),
                    why: error.to_string(),
                },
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
