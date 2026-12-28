//! A run that does what a test wrote down, and notes who asked what.

use control::shell::settings::Restarts;
use control::shell::work::{Background, WorkState};
use control::updates::{LOOK, OwnersUpdate, Run, Standing};
use std::collections::VecDeque;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::Notify;
use tokio::time::sleep;
use yours_core::Answer;
use yours_core::ids::{BuildHash, Hash, ReleaseId, UpdateId};
use yours_core::ports::ledger::LedgerError;
use yours_core::version::UpdateState;
use yours_testkit::build::{person, release, school_time, version};
use yours_testkit::system::FakeClock;
use yours_updates::run::{How, NotBegun, NotDone, Now, OwnerSays, Question};

/// How one piece goes.
pub enum Piece {
    Says(Now),
    /// It runs until the test lets it end.
    Runs(Now),
    /// The same, but before that it takes a copy, until the test lets that end.
    CopiesAndRuns(Now),
    Panics,
}

/// What the run answers when it is asked if people wait.
#[derive(Clone, Copy, Default)]
pub enum Door {
    #[default]
    Open,
    Closed,
    /// The ledger is away: it says so, or nothing at all.
    NobodyKnows,
    Hangs,
}

#[derive(Default)]
pub struct Script {
    pub door: Mutex<Door>,
    pieces: Mutex<VecDeque<Piece>>,
    /// What was asked, in order. `ended` and `cut off` are about a piece that runs.
    said: Mutex<Vec<String>>,
    pub state: Mutex<Option<Result<UpdateState, LedgerError>>>,
    /// The answer to each `stop`, `owner_says` and `go_without_the_owner`.
    pub refuses: Mutex<Option<NotDone>>,
    lets_end: Notify,
    is_pausing: AtomicBool,
}

struct Cut<'a>(&'a Script, bool);

impl Drop for Cut<'_> {
    fn drop(&mut self) {
        self.0.note(if self.1 { "ended" } else { "cut off" });
    }
}

impl Script {
    fn note(&self, what: impl Into<String>) {
        self.said.lock().unwrap().push(what.into());
    }

    pub fn add(&self, pieces: impl IntoIterator<Item = Piece>) {
        self.pieces.lock().unwrap().extend(pieces);
    }

    pub fn lets_the_piece_end(&self) {
        self.lets_end.notify_one();
    }

    fn answer(&self) -> Result<(), NotDone> {
        self.refuses.lock().unwrap().clone().map_or(Ok(()), Err)
    }
}

impl Run for Script {
    fn going(&self) -> Answer<'_, Option<(UpdateId, UpdateState)>, LedgerError> {
        let state = self.state.lock().unwrap().clone();
        Box::pin(async move { Ok(state.transpose()?.map(|state| (update(), state))) })
    }

    fn begin<'a>(&'a self, to: &'a ReleaseId) -> Answer<'a, UpdateId, NotBegun> {
        Box::pin(async move {
            self.note(format!("begin {to}"));
            Ok(update())
        })
    }

    fn go_on(&self) -> Pin<Box<dyn Future<Output = Now> + Send + '_>> {
        Box::pin(async move {
            self.note("go on");
            let piece = self.pieces.lock().unwrap().pop_front();
            match piece {
                None => Now::NoUpdate,
                Some(Piece::Says(now)) => now,
                Some(Piece::Panics) => panic!("a mistake of ours"),
                Some(Piece::CopiesAndRuns(now)) => {
                    let mut cut = Cut(self, false);
                    self.is_pausing.store(true, Ordering::Relaxed);
                    self.lets_end.notified().await;
                    self.is_pausing.store(false, Ordering::Relaxed);
                    self.note("the copy is over");
                    self.lets_end.notified().await;
                    cut.1 = true;
                    now
                }
                Some(Piece::Runs(now)) => {
                    let mut cut = Cut(self, false);
                    self.lets_end.notified().await;
                    cut.1 = true;
                    now
                }
            }
        })
    }

    fn is_pausing(&self) -> bool {
        self.is_pausing.load(Ordering::Relaxed)
    }

    fn keeps_people_waiting(&self) -> Answer<'_, bool, LedgerError> {
        let door = *self.door.lock().unwrap();
        Box::pin(async move {
            match door {
                Door::Open => Ok(false),
                Door::Closed => Ok(true),
                Door::NobodyKnows => Err(LedgerError::Missing),
                Door::Hangs => std::future::pending().await,
            }
        })
    }

    fn owner_says<'a>(&'a self, answer: &'a OwnerSays) -> Answer<'a, (), NotDone> {
        Box::pin(async move {
            self.note(format!("owner says {}", answer.is_fine));
            self.answer()
        })
    }

    fn go_without_the_owner(&self) -> Answer<'_, (), NotDone> {
        Box::pin(async {
            self.note("without the owner");
            self.answer()
        })
    }

    /// It takes a moment, as the real one does.
    fn stop<'a>(&'a self, why: &'a str) -> Answer<'a, (), NotDone> {
        Box::pin(async move {
            sleep(Duration::from_millis(1)).await;
            self.note(format!("stop: {why}"));
            self.answer()
        })
    }
}

pub struct Stage {
    pub script: Arc<Script>,
    pub clock: Arc<FakeClock>,
    pub work: Arc<OwnersUpdate>,
    pub background: Option<Background>,
}

impl Stage {
    /// The program starts, with these pieces to do.
    pub async fn new(pieces: impl IntoIterator<Item = Piece>) -> Self {
        Self::in_state(UpdateState::Migrated, pieces).await
    }

    pub async fn in_state(state: UpdateState, pieces: impl IntoIterator<Item = Piece>) -> Self {
        Self::with(Ok(state), pieces).await
    }

    pub async fn with(
        state: Result<UpdateState, LedgerError>,
        pieces: impl IntoIterator<Item = Piece>,
    ) -> Self {
        let script = Arc::new(Script::default());
        *script.state.lock().unwrap() = Some(state);
        script.add(pieces);
        let clock = Arc::new(FakeClock::new(school_time()));
        let work = Arc::new(OwnersUpdate::new(script.clone(), clock.clone()));
        // A work that fails even once is given up here, so a test sees it.
        let restarts = Restarts {
            most: 0,
            within: Duration::from_secs(60),
        };
        let background = Background::start(vec![work.clone()], restarts);
        let stage = Self {
            script,
            clock,
            work,
            background: Some(background),
        };
        stage.a_moment().await;
        stage
    }

    /// Everything that can go on now has gone on. The clock stands still.
    pub async fn a_moment(&self) {
        sleep(Duration::from_millis(20)).await;
    }

    /// The clock and the time of the tests go on together.
    pub async fn passes(&self, seconds: u64) {
        for _ in 0..seconds {
            self.clock.pass(1);
            sleep(LOOK).await;
        }
        self.a_moment().await;
    }

    /// What was asked since the last look.
    pub fn said(&self) -> Vec<String> {
        std::mem::take(&mut *self.script.said.lock().unwrap())
    }

    pub fn standing(&self) -> Standing {
        self.work.standing()
    }

    pub fn is_running(&self) -> bool {
        let states = self.background.as_ref().unwrap().states();
        states == [("update", WorkState::Running)]
    }
}

pub fn update() -> UpdateId {
    UpdateId::new("a".repeat(32)).unwrap()
}

pub fn over(how: How) -> Piece {
    let update = update();
    Piece::Says(Now::Over { update, how })
}

pub fn stopped() -> How {
    How::Stopped {
        why: "as the owner said".to_owned(),
    }
}

pub fn not_now(why: &str) -> Piece {
    let why = why.to_owned();
    Piece::Says(Now::NotNow { why })
}

pub fn go_on() -> Piece {
    Piece::Says(Now::GoOn)
}

fn build() -> BuildHash {
    BuildHash(Hash::of(b"a build"))
}

pub fn question() -> Question {
    Question {
        version: version("steps"),
        new: version("steps-2"),
        build: build(),
    }
}

pub fn is_fine() -> OwnerSays {
    OwnerSays {
        version: version("steps"),
        build: build(),
        by: person("owner-1"),
        is_fine: true,
        also_unseen: false,
    }
}

pub fn next_release() -> ReleaseId {
    release("release-2")
}
