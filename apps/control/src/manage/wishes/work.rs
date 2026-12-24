//! What goes on with the wishes while nobody looks. **No page request ever works on a wish,** so a closed tab
//! stops nothing. Waiting uses tokio's time, so that a test can hold it.

use crate::shell::work::{Stop, Work, WorkError};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;
use tokio::sync::Notify;
use tokio::task::{Id, JoinError, JoinSet};
use tokio::time::{Instant, MissedTickBehavior, interval, sleep_until};
use yours_core::Answer;
use yours_core::ids::VersionId;
use yours_core::ports::ledger::{Ledger, LedgerError};
use yours_core::version::{VersionRecord, WishState};
use yours_wishes::accept::{Problem, Trials};
use yours_wishes::build::{Builder, End, No, NotYet};

/// Works on the open wishes, the oldest first and `at_once` of them at the same time. A wish that passed its
/// test gets its trial at once, also when the program ended in between.
///
/// When our own side is in trouble with a wish, or something panics, that wish waits: `PAUSE`, then twice as
/// long each time, and `LONGEST` at most. Then it comes after all that had no trouble, so it holds up nobody.
/// The pauses are only in memory: after a restart, everything is tried at once. At a stop it drops what runs,
/// and that is as safe as a crash.
///
/// **What it may log about trouble:** a warning with the ID of the wish and the kind of the trouble, so that
/// whoever runs this can see which wish waits. Never `why` or the text of an error, and never the `Debug` of a
/// `Problem`, a `Stands` or a `Trying`: they can repeat what the AI wrote, or a row.
pub struct Wishing {
    parts: Arc<Parts>,
    /// Somebody has sent a wish.
    new: Notify,
    pauses: Mutex<BTreeMap<VersionId, Pause>>,
}

pub struct Parts {
    pub builder: Arc<Builder>,
    pub trials: Arc<Trials>,
    /// For the author of a wish, and for those that passed their test and have no trial.
    pub ledger: Arc<dyn Ledger>,
    pub at_once: usize,
}

/// After trouble with a wish. It stays while the wish is tried again, because the next pause is longer.
struct Pause {
    next: Duration,
    /// `None`: somebody works on the wish again.
    until: Option<Instant>,
}

/// The wishes that somebody works on right now. Without it, nobody does.
#[derive(Default)]
struct Begun {
    tasks: JoinSet<Result<(), Kind>>,
    wishes: BTreeMap<Id, VersionId>,
}

/// The kind of a trouble. The log gets this and no reason.
type Kind = &'static str;

const PANICKED: Kind = "something panicked";

impl Wishing {
    pub const PAUSE: Duration = Duration::from_secs(5);
    pub const LONGEST: Duration = Duration::from_secs(5 * 60);

    pub fn new(parts: Parts) -> Self {
        Self {
            parts: Arc::new(parts),
            new: Notify::new(),
            pauses: Mutex::default(),
        }
    }

    /// A wish was taken. It is looked at now.
    pub fn wake(&self) {
        self.new.notify_one();
    }

    /// Our own side was in trouble with this wish, and it waits for the next try.
    pub fn waits(&self, wish: &VersionId) -> bool {
        let pauses = self.pauses();
        pauses.get(wish).is_some_and(|pause| pause.until.is_some())
    }

    fn pauses(&self) -> MutexGuard<'_, BTreeMap<VersionId, Pause>> {
        self.pauses.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// It never ends by itself.
    async fn goes_on(&self, begun: &mut Begun) {
        loop {
            let look_again = self.begins(begun).await;
            tokio::select! {
                Some(ended) = begun.tasks.join_next_with_id() => self.ends(begun, ended),
                () = self.new.notified() => {}
                () = sleep_until(look_again) => {}
            }
        }
    }

    /// Begins with as many wishes as there is room for. The answer is when to look again: at the latest after
    /// `LONGEST`, because a request can be dropped after its wish is written down and before it wakes us.
    async fn begins(&self, begun: &mut Begun) -> Instant {
        let latest = |pause| Instant::now() + pause;
        if begun.tasks.len() >= self.parts.at_once {
            return latest(Self::LONGEST);
        }
        let Ok(mut open) = self.parts.open().await else {
            let (work, kind) = (self.name(), "no list of the open wishes");
            tracing::warn!(work, kind, "tries again in some seconds");
            return latest(Self::PAUSE);
        };
        let (now, mut look_again) = (Instant::now(), latest(Self::LONGEST));
        let mut pauses = self.pauses();
        pauses.retain(|wish, _| open.iter().any(|row| row.id == *wish));
        // A try can take minutes until it fails. In the order of their age, the same few would come again and again.
        open.sort_by_key(|row| pauses.get(&row.id).and_then(|pause| pause.until));
        for row in open {
            if begun.wishes.values().any(|wish| *wish == row.id) {
                continue;
            }
            let pause = pauses.get_mut(&row.id);
            match pause.as_ref().and_then(|pause| pause.until) {
                Some(until) if until > now => look_again = look_again.min(until),
                _ if begun.tasks.len() >= self.parts.at_once => {}
                _ => {
                    if let Some(pause) = pause {
                        pause.until = None;
                    }
                    let (parts, wish) = (self.parts.clone(), row.id.clone());
                    let task = begun.tasks.spawn(async move { parts.go_on(&row).await });
                    begun.wishes.insert(task.id(), wish);
                }
            }
        }
        look_again
    }

    fn ends(&self, begun: &mut Begun, ended: Result<(Id, Result<(), Kind>), JoinError>) {
        let (task, ended) = match ended {
            Ok(ended) => ended,
            Err(error) => (error.id(), Err(PANICKED)),
        };
        let Some(wish) = begun.wishes.remove(&task) else {
            return;
        };
        let mut pauses = self.pauses();
        let Err(kind) = ended else {
            pauses.remove(&wish);
            return;
        };
        let first = Pause {
            next: Self::PAUSE,
            until: None,
        };
        let pause = pauses.entry(wish.clone()).or_insert(first);
        let seconds = pause.next.as_secs();
        pause.until = Some(Instant::now() + pause.next);
        pause.next = Self::LONGEST.min(pause.next * 2);
        tracing::warn!(%wish, kind, seconds, "this wish has to wait");
    }
}

impl Parts {
    /// Every wish that somebody has to go on with, the oldest first. When a wish has passed its test, its row
    /// says `Checking` until its clean point is there. From then on it says `Trying`, also if the trial itself
    /// could not begin, so the trials say which those are.
    async fn open(&self) -> Result<Vec<VersionRecord>, LedgerError> {
        let mut open = self.builder.waiting().await?;
        open.extend(self.trials.waiting().await?);
        let mut rows = self.ledger.versions().await?;
        rows.retain(|row| row.state == WishState::Checking || open.contains(&row.id));
        Ok(rows)
    }

    /// `Ok`: the wish has ended or its trial has begun, and its row says so. Anything else is trouble, or it would
    /// be begun again at once, for ever.
    async fn go_on(&self, wish: &VersionRecord) -> Result<(), Kind> {
        let needs_the_owner = || {
            tracing::warn!(wish = %wish.id, "a wish has ended, and the owner has to look at it");
            Ok(())
        };
        match self.builder.go_on(&wish.id).await {
            Ok(End::Checked(_)) => {}
            Ok(End::No(No::Owner { .. })) => return needs_the_owner(),
            Ok(End::No(_)) => return Ok(()),
            Err(NotYet::Later { .. }) => return Err("it can't be built now"),
            Err(NotYet::Running) => return Err("somebody else works on it"),
            Err(NotYet::NoSuchWish) => return Err("nobody knows it"),
            Err(NotYet::Ledger(_)) => return Err("no answer from the ledger"),
        }
        match self.trials.start(&wish.author, &wish.id).await {
            Ok(_) | Err(Problem::Changed) => Ok(()),
            Err(Problem::Owner { .. }) => needs_the_owner(),
            Err(problem) => Err(kind_of(&problem)),
        }
    }
}

fn kind_of(problem: &Problem) -> Kind {
    match problem {
        Problem::NoSuchWish => "nobody knows it",
        Problem::Changed => "the app has changed",
        Problem::OtherTrial => "there is another trial",
        Problem::Owner { .. } => "the owner has to look at it",
        Problem::Updating => "an update is going on",
        Problem::TooManyRecords => "too many records",
        Problem::Later { .. } => "a trial can't go on now",
    }
}

impl Work for Wishing {
    fn name(&self) -> &'static str {
        "wishing"
    }

    fn run<'a>(&'a self, mut stop: Stop) -> Answer<'a, (), WorkError> {
        Box::pin(async move {
            let mut begun = Begun::default();
            tokio::select! {
                biased;
                () = stop.asked() => {}
                () = self.goes_on(&mut begun) => {}
            }
            // It waits until they are really gone.
            begun.tasks.shutdown().await;
            Ok(())
        })
    }
}

/// Ends the trials whose time is up, and whatever a crash left of a trial or a yes (`Trials::tidy`): at once when
/// the program starts, and then every minute. After an error it logs a warning with its name and the kind of the
/// trouble, by the rule of `Wishing`.
///
/// `mount` doesn't wait for it. It also goes on with every trial that was about to begin, and one machine that
/// doesn't answer would keep everybody out. `mount` only waits until each open yes is written down
/// (`OpenYeses`), and starts also when that fails.
pub struct Settling(pub Arc<Trials>);

impl Settling {
    /// The bar of the trial counts in minutes.
    pub const EVERY: Duration = Duration::from_secs(60);

    /// It never ends by itself.
    async fn goes_on(&self) {
        let mut minute = interval(Self::EVERY);
        minute.set_missed_tick_behavior(MissedTickBehavior::Delay);
        loop {
            minute.tick().await;
            if let Err(kind) = self.tidies().await {
                tracing::warn!(work = self.name(), kind, "tries again in a minute");
            }
        }
    }

    /// In a task of its own, so that a panic ends only this one. It ends with us, too.
    async fn tidies(&self) -> Result<(), Kind> {
        let (trials, mut task) = (self.0.clone(), JoinSet::new());
        task.spawn(async move { trials.tidy().await });
        match task.join_next().await {
            // During an update everybody waits, and that is no trouble.
            Some(Ok(Ok(()) | Err(Problem::Updating))) | None => Ok(()),
            Some(Ok(Err(problem))) => Err(kind_of(&problem)),
            Some(Err(_)) => Err(PANICKED),
        }
    }
}

impl Work for Settling {
    fn name(&self) -> &'static str {
        "settling"
    }

    fn run<'a>(&'a self, mut stop: Stop) -> Answer<'a, (), WorkError> {
        Box::pin(async move {
            tokio::select! {
                biased;
                () = stop.asked() => {}
                () = self.goes_on() => {}
            }
            Ok(())
        })
    }
}
