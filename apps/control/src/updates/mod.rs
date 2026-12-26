//! An update that the owner has begun goes on by itself (spec 05, "Who calls the run").

use crate::shell::task::contain;
use crate::shell::work::{Stop, Work, WorkError};
use std::future::poll_fn;
use std::pin::{Pin, pin};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::task::Poll;
use std::time::Duration;
use tokio::sync::{Notify, oneshot};
use tokio::time::{sleep, timeout};
use tracing::field::{debug, display};
use tracing::info;
use yours_core::Answer;
use yours_core::ids::{ReleaseId, UpdateId};
use yours_core::ports::ledger::{Ledger, LedgerError};
use yours_core::ports::system::Clock;
use yours_core::time::Time;
use yours_core::version::UpdateState;
use yours_updates::run::{How, NotBegun, NotDone, Now, OwnerSays, Question, Updates};

/// The pause after the first "not now". Each one after it is twice as long. (guess)
pub const FIRST_PAUSE: Duration = Duration::from_secs(5);
/// No pause is longer. (guess)
pub const LONGEST_PAUSE: Duration = Duration::from_secs(5 * 60);
/// The longest one while people wait at a closed door: as long as the router holds a page (`gate_time`). So whoever comes
/// when everything works again waits about once, and a database that is away for hours is tried six times a minute at most.
/// Each try may ask it twice.
pub const LONGEST_WHILE_PEOPLE_WAIT: Duration = Duration::from_secs(10);
/// How often it looks at the clock during a pause.
pub const LOOK: Duration = Duration::from_secs(1);

/// The run of an update, as this work sees it. `Connected` is the real one.
pub trait Run: Send + Sync {
    /// The update that is not cleared up yet. `None`: there is none.
    fn going(&self) -> Answer<'_, Option<(UpdateId, UpdateState)>, LedgerError>;
    fn begin<'a>(&'a self, to: &'a ReleaseId) -> Answer<'a, UpdateId, NotBegun>;
    fn go_on(&self) -> Pin<Box<dyn Future<Output = Now> + Send + '_>>;
    /// `Updates::is_pausing`.
    fn is_pausing(&self) -> bool;
    /// `Updates::keeps_people_waiting`.
    fn keeps_people_waiting(&self) -> Answer<'_, bool, LedgerError>;
    fn owner_says<'a>(&'a self, answer: &'a OwnerSays) -> Answer<'a, (), NotDone>;
    fn go_without_the_owner(&self) -> Answer<'_, (), NotDone>;
    fn stop<'a>(&'a self, why: &'a str) -> Answer<'a, (), NotDone>;
}

pub struct Connected {
    pub updates: Arc<Updates>,
    pub ledger: Arc<dyn Ledger>,
}

impl Run for Connected {
    fn going(&self) -> Answer<'_, Option<(UpdateId, UpdateState)>, LedgerError> {
        Box::pin(async {
            let all = self.ledger.updates().await?;
            let open = all.into_iter().find(|one| !one.cleared_up);
            Ok(open.map(|one| (one.id, one.state)))
        })
    }

    fn begin<'a>(&'a self, to: &'a ReleaseId) -> Answer<'a, UpdateId, NotBegun> {
        Box::pin(self.updates.begin(to))
    }

    fn go_on(&self) -> Pin<Box<dyn Future<Output = Now> + Send + '_>> {
        Box::pin(self.updates.go_on())
    }

    fn is_pausing(&self) -> bool {
        self.updates.is_pausing()
    }

    fn keeps_people_waiting(&self) -> Answer<'_, bool, LedgerError> {
        Box::pin(self.updates.keeps_people_waiting())
    }

    fn owner_says<'a>(&'a self, answer: &'a OwnerSays) -> Answer<'a, (), NotDone> {
        Box::pin(self.updates.owner_says(answer))
    }

    fn go_without_the_owner(&self) -> Answer<'_, (), NotDone> {
        Box::pin(self.updates.go_without_the_owner())
    }

    fn stop<'a>(&'a self, why: &'a str) -> Answer<'a, (), NotDone> {
        Box::pin(self.updates.stop(why))
    }
}

/// What the owner sees of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Standing {
    /// No update is going on, and none has ended since the program started.
    Nothing,
    /// A piece of work is running. Also right after the start, before the run was asked.
    Works,
    WaitsForOwner {
        questions: Vec<Question>,
    },
    /// Our own failure, or the platform's. Nothing was decided.
    TriesAgain {
        why: String,
        at: Time,
    },
    Over {
        update: UpdateId,
        how: How,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum NotStopped {
    #[error(transparent)]
    NotDone(#[from] NotDone),
    /// Look at the update after the next start: the stop may have been done or not.
    #[error("the program ends")]
    ProgramEnds,
}

/// One for the whole program. The owner's page calls it, and it is background work too.
pub struct OwnersUpdate {
    run: Arc<dyn Run>,
    clock: Arc<dyn Clock>,
    standing: Mutex<Standing>,
    /// The stops that the work has not taken yet. `None`: the work has ended, and nobody takes them.
    stops: Mutex<Option<Vec<AskedStop>>>,
    /// There is a new one in `stops`.
    stop_asked: Notify,
    /// The owner has begun or answered something.
    called: Notify,
    /// The run answers "busy" to the second of two callers. A stop waits for its turn here instead.
    turn: tokio::sync::Mutex<()>,
}

struct AskedStop {
    why: String,
    answer: oneshot::Sender<Result<(), NotDone>>,
}

impl OwnersUpdate {
    pub fn new(run: Arc<dyn Run>, clock: Arc<dyn Clock>) -> Self {
        Self {
            run,
            clock,
            standing: Mutex::new(Standing::Works),
            stops: Mutex::new(Some(Vec::new())),
            stop_asked: Notify::new(),
            called: Notify::new(),
            turn: tokio::sync::Mutex::default(),
        }
    }

    pub fn standing(&self) -> Standing {
        lock(&self.standing).clone()
    }

    /// Whoever calls this or one of the others makes sure before that it is the owner who asks.
    pub async fn begin(&self, to: &ReleaseId) -> Result<UpdateId, NotBegun> {
        let begun = self.calls(self.run.begin(to)).await;
        if let Ok(update) = &begun {
            info!(%update, release = %to, "an update begins");
        }
        begun
    }

    pub async fn owner_says(&self, answer: &OwnerSays) -> Result<(), NotDone> {
        self.calls(self.run.owner_says(answer)).await
    }

    pub async fn go_without_the_owner(&self) -> Result<(), NotDone> {
        self.calls(self.run.go_without_the_owner()).await
    }

    /// It is done also if this future is dropped after its first poll.
    pub async fn stop(&self, why: &str) -> Result<(), NotStopped> {
        let (answer, done) = oneshot::channel();
        let why = why.to_owned();
        match lock(&self.stops).as_mut() {
            Some(stops) => stops.push(AskedStop { why, answer }),
            None => return Err(NotStopped::ProgramEnds),
        }
        self.stop_asked.notify_one();
        Ok(done.await.map_err(|_| NotStopped::ProgramEnds)??)
    }

    async fn calls<T, E>(&self, call: Answer<'_, T, E>) -> Result<T, E> {
        let _turn = self.turn.lock().await;
        // Also if the owner closes the page before the answer: it may be stored all the same.
        let _wakes = Wakes(&self.called);
        let done = call.await;
        if done.is_ok() {
            self.stands(Standing::Works);
        }
        done
    }

    fn stands(&self, standing: Standing) {
        *lock(&self.standing) = standing;
    }

    /// One piece of the run. `None`: it was cut off for a stop.
    async fn piece(&self) -> Option<Now> {
        self.stands(Standing::Works);
        let mut piece = pin!(async {
            let now = contain(self.run.go_on()).await;
            now.unwrap_or_else(|panicked| Now::NotNow {
                why: panicked.to_string(),
            })
        });
        tokio::select! {
            biased;
            now = &mut piece => return Some(now),
            () = self.stop_is_asked() => {}
        }
        // The piece goes on meanwhile: it may hold what the ledger needs for the answer.
        let going = tokio::select! {
            biased;
            now = &mut piece => return Some(now),
            going = contain(self.run.going()) => going,
        };
        match going {
            Ok(Ok(Some((_, UpdateState::Copied | UpdateState::Migrated)))) => {
                // While versions are tested, a new copy may be taken, and people wait for that too.
                let until_nobody_waits = poll_fn(|context| match piece.as_mut().poll(context) {
                    Poll::Ready(now) => Poll::Ready(Some(now)),
                    Poll::Pending if self.run.is_pausing() => Poll::Pending,
                    Poll::Pending => Poll::Ready(None),
                });
                until_nobody_waits.await
            }
            _ => Some(piece.await),
        }
    }

    /// Does the stops that were asked for. `unheard` is the reason of one that failed when nobody waited
    /// for its answer any more. The error says that there is one again.
    async fn stop_update(&self, unheard: &mut Option<String>) -> Result<(), String> {
        let asked = lock(&self.stops).as_mut().map(std::mem::take);
        let asked = asked.unwrap_or_default();
        let first = asked.first().map(|one| one.why.clone());
        let Some(why) = unheard.take().or(first) else {
            return Ok(());
        };
        let done = {
            let _turn = self.turn.lock().await;
            contain(self.run.stop(&why)).await
        };
        let done = done.unwrap_or_else(|panicked| {
            let why = panicked.to_string();
            Err(LedgerError::Failed { why }.into())
        });
        let mut is_heard = false;
        for one in asked {
            is_heard |= one.answer.send(done.clone()).is_ok();
        }
        match done {
            Ok(()) | Err(NotDone::NoUpdate | NotDone::Refused(_)) => Ok(()),
            Err(_) if is_heard => Ok(()),
            Err(
                error @ (NotDone::Busy
                | NotDone::Versions(_)
                | NotDone::Ledger(_)
                | NotDone::Store(_)),
            ) => {
                *unheard = Some(why);
                Err(error.to_string())
            }
        }
    }

    async fn stop_is_asked(&self) {
        while lock(&self.stops).as_ref().is_none_or(Vec::is_empty) {
            self.stop_asked.notified().await;
        }
    }

    /// Waits, and writes down that it does. The line has no reason in it, because that can repeat what a guest or the AI
    /// said; the owner's page shows it. It may wait because the ledger is away, so the waiting doesn't wait for the ledger,
    /// and then the line has no ID. The answer is the ID.
    async fn waits(&self, on: On, waiting: impl Future<Output = ()> + Send) -> Option<UpdateId> {
        let mut waiting = pin!(waiting);
        let answer = tokio::select! {
            biased;
            going = contain(self.run.going()) => Some(going),
            () = &mut waiting => None,
        };
        let is_over = answer.is_none();
        let going = answer.and_then(Result::ok).and_then(Result::ok).flatten();
        let (id, state) = going.unzip();
        let (update, state) = (id.as_ref().map(display), state.map(debug));
        match on {
            On::NextTry(pause) => {
                let seconds = pause.as_secs();
                info!(update, state, seconds, "the update waits, and tries again");
            }
            On::Owner(questions) => {
                info!(update, state, questions, "the update waits for the owner");
            }
        }
        if !is_over {
            waiting.await;
        }
        id
    }

    /// Do people wait until the next try? If the ledger gives no answer, nobody knows. Then it counts as a yes: a pause
    /// that is too short costs one more try, and one that is too long keeps everybody out.
    async fn people_wait(&self) -> bool {
        let answer = timeout(LOOK, contain(self.run.keeps_people_waiting())).await;
        !matches!(answer, Ok(Ok(Ok(false))))
    }

    /// Until the owner or the end of the program wants something.
    async fn is_called(&self, ends: &mut Stop) {
        tokio::select! {
            () = ends.asked() => {}
            () = self.stop_is_asked() => {}
            () = self.called.notified() => {}
        }
    }

    /// It counts what has passed since the last look, so a clock that is set back costs one look.
    async fn pause(&self, why: &str, pause: Duration, ends: &mut Stop) {
        let mut left = pause.as_secs();
        let mut last = self.clock.now();
        while left > 0 {
            self.stands(Standing::TriesAgain {
                why: why.to_owned(),
                at: last.plus(left),
            });
            tokio::select! {
                biased;
                () = self.is_called(ends) => return,
                () = sleep(LOOK) => {}
            }
            let now = self.clock.now();
            left = left.saturating_sub(now.since(last));
            last = now;
        }
    }
}

impl Work for OwnersUpdate {
    fn name(&self) -> &'static str {
        "update"
    }

    fn run<'a>(&'a self, mut ends: Stop) -> Answer<'a, (), WorkError> {
        Box::pin(async move {
            lock(&self.stops).get_or_insert_default();
            let _nobody_after = NobodyAfter(&self.stops);
            let mut pauses = Pauses::default();
            let mut unheard = None;
            let mut last_end = Standing::Nothing;
            // The last piece ended with a wait, of this update if the ledger said which.
            let mut waited = None::<Option<UpdateId>>;
            loop {
                let stopped = self.stop_update(&mut unheard).await;
                if ends.is_asked() {
                    return Ok(());
                }
                let now = match stopped {
                    Ok(()) => self.piece().await,
                    Err(why) => Some(Now::NotNow { why }),
                };
                let Some(now) = now else { continue };
                let mut so_far = std::mem::take(&mut pauses);
                let waited_before = waited.take();
                match now {
                    Now::GoOn => {
                        if let Some(update) = waited_before {
                            info!(update = update.as_ref().map(display), "the update goes on");
                        }
                        continue;
                    }
                    Now::NotNow { why } => {
                        let pause = so_far.next(self.people_wait().await);
                        pauses = so_far;
                        let on = On::NextTry(pause);
                        let pause = self.pause(&why, pause, &mut ends);
                        waited = Some(self.waits(on, pause).await);
                        continue;
                    }
                    Now::WaitsForOwner(questions) => {
                        let on = On::Owner(questions.len());
                        self.stands(Standing::WaitsForOwner { questions });
                        waited = Some(self.waits(on, self.is_called(&mut ends)).await);
                        continue;
                    }
                    Now::Over { update, how } => {
                        let switched = how == How::Switched;
                        info!(%update, switched, "the update is over");
                        last_end = Standing::Over { update, how };
                        self.stands(last_end.clone());
                    }
                    Now::NoUpdate => self.stands(last_end.clone()),
                }
                self.is_called(&mut ends).await;
            }
        })
    }
}

/// The pauses between the tries of one piece.
struct Pauses {
    next: Duration,
    /// After the last try, people waited.
    people_waited: bool,
}

impl Default for Pauses {
    fn default() -> Self {
        Self {
            next: FIRST_PAUSE,
            people_waited: false,
        }
    }
}

impl Pauses {
    /// Only the next try lets in whoever waits. So for them it begins anew, however long the update had waited before.
    fn next(&mut self, people_wait: bool) -> Duration {
        if people_wait && !self.people_waited {
            self.next = FIRST_PAUSE;
        }
        self.people_waited = people_wait;
        let longest = if people_wait {
            LONGEST_WHILE_PEOPLE_WAIT
        } else {
            LONGEST_PAUSE
        };
        let pause = self.next.min(longest);
        self.next = (pause * 2).min(longest);
        pause
    }
}

/// What an update waits for.
enum On {
    /// After this pause.
    NextTry(Duration),
    /// And the answers to so many questions.
    Owner(usize),
}

struct Wakes<'a>(&'a Notify);

impl Drop for Wakes<'_> {
    fn drop(&mut self) {
        self.0.notify_one();
    }
}

/// When the work ends or is cut off, whoever waits for a stop is told so.
struct NobodyAfter<'a>(&'a Mutex<Option<Vec<AskedStop>>>);

impl Drop for NobodyAfter<'_> {
    fn drop(&mut self) {
        *lock(self.0) = None;
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
