//! One run of a check, in a test world of its own.

use super::app::App;
use super::steps::{Job, Stop, later};
use super::{No, NotUsable};
use std::collections::BTreeSet;
use std::future::poll_fn;
use std::task::Poll;
use std::time::Duration;
use yours_core::formats::change::SourceFile;
use yours_core::formats::check::Check;
use yours_core::ids::{FamilyId, MachineId, TestWorldId, VersionId};
use yours_core::ports::fleet::{MadeFor, Retire, TestWorld, WorldCopy};
use yours_core::ports::guest::{DialError, Limits, Method, PageRequest};
use yours_core::ports::live::{AccessChange, ChangeError, StoreError};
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
        for _ in 1..RUNS {
            if !matches!(run, Err(Stop::Visit { .. } | Stop::NoAnswer { .. })) {
                break;
            }
            run = self.run_once(app, files, family, check).await;
            is_silent &= matches!(run, Err(Stop::NoAnswer { .. }));
        }
        // As our own trouble, a version that hangs up on purpose would keep its wish waiting for ever. One run
        // or two can still be our own trouble.
        if is_silent && !files.is_empty() {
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
        let version = &self.asked.wish.version;
        let copy = WorldCopy {
            made_for: self.made_for(),
            app: app.parent.clone(),
            serves: Serves::Shared {
                version: version.clone(),
            },
            database: app.school.clone(),
            beside: None,
        };
        let run = match self.tools.ports.fleet.copy_world(&copy).await {
            Ok(world) => match self.connect(&world).await {
                Ok(()) => self.run_in(&world, files, family, check).await,
                Err(stop) => Err(stop),
            },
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

    /// Without it, `store` and `release` know no database for this world. If its machine has the database of another
    /// world, such as the live one, that is an error and nothing in it is touched.
    async fn connect(&self, world: &TestWorld) -> Result<(), Stop> {
        // First, because a call that is cut off can have done it.
        let ours = (self.asked.wish.version.clone(), world.id.clone());
        self.tools.connected().push(ours);
        let connections = &self.tools.ports.connections;
        let id = World::Test(world.id.clone());
        connections
            .connect(&id, &world.database)
            .await
            .map_err(later)
    }

    /// Every test world of this wish, also one that nobody can name. The database goes before its machine, and if
    /// that fails, the machine goes anyway.
    pub(super) async fn remove_worlds(&self) -> Result<(), Stop> {
        let left = |why: String| Stop::Left { why };
        let disconnected = self.disconnect().await;
        let worlds = Retire::Worlds(self.made_for());
        let removed = self.tools.ports.fleet.retire(&worlds).await;
        removed.map_err(|error| left(error.to_string()))?;
        disconnected.map_err(|error| left(error.to_string()))
    }

    /// One that fails is tried again the next time.
    async fn disconnect(&self) -> Result<(), StoreError> {
        let version = &self.asked.wish.version;
        let ours = |(of, _): &&(VersionId, TestWorldId)| of == version;
        let ours: Vec<_> = self
            .tools
            .connected()
            .iter()
            .filter(ours)
            .cloned()
            .collect();
        let mut all = Ok(());
        for one in ours {
            let world = World::Test(one.1.clone());
            match self.tools.ports.connections.disconnect(&world).await {
                Ok(()) => self.tools.connected().retain(|other| *other != one),
                Err(error) => all = Err(error),
            }
        }
        all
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
        match ended.await {
            // `without_the_wish` takes a step without a result for one that went well.
            Some(Ok(run)) if run.steps.len() != steps => {
                let results = run.steps.len();
                Err(later(format!(
                    "a run has {results} results for {steps} steps"
                )))
            }
            Some(Ok(run)) => Ok(run),
            // It cannot change any more, and the code is not at fault.
            Some(Err(CheckError::BadCheck { why })) if is_with_it => {
                Err(Stop::No(No::Owner { why }))
            }
            Some(Err(CheckError::NotTyped { why })) if is_with_it => Err(Stop::NotTyped { why }),
            Some(Err(CheckError::BadCheck { why } | CheckError::NotTyped { why })) => {
                Err(NotUsable(why).into())
            }
            // With the change, `/health` was fine in this world. If the machine is gone now, that can be the
            // version's doing, too.
            Some(Err(CheckError::Visit(error @ VisitError::Dial(_)))) => Err(Stop::NoAnswer {
                why: error.to_string(),
            }),
            // The app answered, so another run would show the same.
            Some(Err(CheckError::Visit(error @ VisitError::NotShown { .. }))) if is_with_it => {
                Err(NotUsable(format!("With this change, {error}")).into())
            }
            Some(Err(CheckError::Visit(error))) => Err(Stop::Visit {
                why: error.to_string(),
            }),
            None if is_with_it => Err(NotUsable(format!(
                "The test did not end within {LONGEST_RUN} seconds. The pages are too slow."
            ))
            .into()),
            // A slow app is not the fault of the check.
            None => Err(Stop::Visit {
                why: format!("a run without the wish took more than {LONGEST_RUN} seconds"),
            }),
        }
    }

    /// Does the app start with these files? If not, the AI reads why.
    async fn starts(&self, machine: &MachineId, files: &[SourceFile]) -> Result<(), Stop> {
        let ports = &self.tools.ports;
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
            Ok(_) | Err(DialError::NoAnswer { .. } | DialError::TooLarge) => {}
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
