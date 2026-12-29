//! A story with a crash or with trouble at every moment. It must come to the end that it has without: the same
//! answer for the same money, and nothing left behind.

use super::runs::{Run, Setup, wish};
use super::support::{NOTHING, settings};
use crate::build::{End, NotYet, Settings};
use std::collections::VecDeque;
use std::future::poll_fn;
use std::pin::pin;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll, Waker};
use yours_core::Answer;
use yours_core::formats::check::Check;
use yours_core::ids::FamilyId;
use yours_core::operation::{Go, Hook, Moment};
use yours_core::ports::fleet::TestWorld;
use yours_core::ports::model::ModelError;
use yours_core::ports::updates::ReleaseError;
use yours_core::ports::versions::{CheckError, CheckRun, Checks};
use yours_testkit::connections::{ConnectionsCall, ConnectionsFault};
use yours_testkit::fleet::{FleetCall, FleetFault};
use yours_testkit::ledger::{LedgerCall, LedgerFault};
use yours_testkit::live::{LiveCall, LiveFault};
use yours_testkit::platform::{PlatformCall, PlatformFault};
use yours_testkit::run;

/// Something goes wrong with the next call of one kind.
pub type Trouble = (&'static str, fn(&Setup));

/// Our own side fails. After each of these the wish waits, and nothing may be left behind. The four from the
/// AI cost nothing.
pub const OURS: [Trouble; 19] = [
    ("the AI is busy", |s| {
        s.fakes.model.faults.next((), ModelError::Busy)
    }),
    ("the money is spent", |s| {
        s.fakes.model.faults.next((), ModelError::CapReached)
    }),
    ("the AI refuses", |s| {
        let why = "not today".to_owned();
        s.fakes.model.faults.next((), ModelError::Refused { why });
    }),
    ("nobody can ask the AI", |s| {
        let why = "the limit of the account is reached".to_owned();
        s.fakes
            .model
            .faults
            .next((), ModelError::Unavailable { why });
    }),
    ("three visits fail", |s| s.break_runs(3)),
    ("nobody can read the release", |s| {
        let why = "no disk".to_owned();
        let error = ReleaseError::Failed { why };
        s.fakes.releases.faults.next((), error);
    }),
    ("no workspace", |s| {
        s.fakes
            .fleet
            .faults
            .next(FleetCall::Workspace, FleetFault::Lost)
    }),
    ("a nameless workspace", |s| {
        s.fakes
            .fleet
            .faults
            .next(FleetCall::Workspace, FleetFault::LostButDone);
    }),
    ("no world", |s| {
        s.fakes
            .fleet
            .faults
            .next(FleetCall::CopyWorld, FleetFault::Lost)
    }),
    ("a nameless world", |s| {
        s.fakes
            .fleet
            .faults
            .next(FleetCall::CopyWorld, FleetFault::LostButDone);
    }),
    ("a slow world", |s| {
        s.fakes
            .fleet
            .faults
            .next(FleetCall::CopyWorld, FleetFault::StillStarting);
    }),
    ("a world that cannot start", |s| {
        s.fakes
            .fleet
            .faults
            .next(FleetCall::CopyWorld, FleetFault::CannotStart);
    }),
    ("no database", |s| {
        s.fakes
            .connections
            .faults
            .next(ConnectionsCall::Connect, ConnectionsFault::Fails);
    }),
    ("a database that nobody lets go", |s| {
        s.fakes
            .connections
            .faults
            .next(ConnectionsCall::Disconnect, ConnectionsFault::Fails);
    }),
    ("no files", |s| {
        s.fakes
            .platform
            .faults
            .next(PlatformCall::Files, PlatformFault::Lost)
    }),
    ("files without an answer", |s| {
        s.fakes
            .platform
            .faults
            .next(PlatformCall::Files, PlatformFault::LostButDone);
    }),
    ("no live release", |s| {
        s.fakes.live.faults.next(LiveCall::Live, LiveFault::Fails)
    }),
    ("a gate that stays closed", |s| {
        s.fakes
            .live
            .faults
            .next(LiveCall::OpenGate, LiveFault::Fails);
    }),
    ("a person who stays", |s| {
        s.fakes
            .live
            .faults
            .next(LiveCall::ChangeAccess, LiveFault::Fails);
    }),
];

/// There is no room for a machine.
pub const FULL: [Trouble; 2] = [
    ("no room for a workspace", |s| {
        s.fakes
            .fleet
            .faults
            .next(FleetCall::Workspace, FleetFault::Full);
    }),
    ("no room for a world", |s| {
        s.fakes
            .fleet
            .faults
            .next(FleetCall::CopyWorld, FleetFault::Full);
    }),
];

/// An answer gets lost, or our own books fail. Then a world can stay until the wish goes on.
pub const LOST: [Trouble; 11] = [
    ("a world that stays", |s| {
        s.fakes
            .fleet
            .faults
            .next(FleetCall::Retire, FleetFault::Lost)
    }),
    ("a removal without an answer", |s| {
        s.fakes
            .fleet
            .faults
            .next(FleetCall::Retire, FleetFault::LostButDone);
    }),
    ("a gate without an answer", |s| {
        s.fakes
            .live
            .faults
            .next(LiveCall::OpenGate, LiveFault::LostButDone);
    }),
    ("a move without an answer", |s| {
        s.fakes
            .live
            .faults
            .next(LiveCall::ChangeAccess, LiveFault::LostButDone);
    }),
    ("a late move", |s| {
        s.fakes
            .live
            .faults
            .next(LiveCall::ChangeAccess, LiveFault::Late)
    }),
    ("a row that cannot be read", |s| {
        s.fakes
            .ledger
            .faults
            .next(LedgerCall::Read, LedgerFault::Fails);
    }),
    ("a row that is not saved", |s| {
        s.fakes
            .ledger
            .faults
            .next(LedgerCall::Save, LedgerFault::Fails);
    }),
    ("a row that is saved without an answer", |s| {
        s.fakes
            .ledger
            .faults
            .next(LedgerCall::Save, LedgerFault::FailsButDone);
    }),
    ("a step that cannot be read", |s| {
        s.fakes
            .ledger
            .faults
            .next(LedgerCall::ReadOperation, LedgerFault::Fails);
    }),
    ("a step that is not saved", |s| {
        s.fakes
            .ledger
            .faults
            .next(LedgerCall::SaveOperation, LedgerFault::Fails);
    }),
    ("a step that is saved without an answer", |s| {
        s.fakes
            .ledger
            .faults
            .next(LedgerCall::SaveOperation, LedgerFault::FailsButDone);
    }),
];

/// Does something at one moment of the runner, counted from 1.
pub struct At<Act> {
    number: usize,
    count: AtomicUsize,
    act: Act,
}

impl<Act: Fn() -> Go> At<Act> {
    pub fn new(number: usize, act: Act) -> Arc<Self> {
        let count = AtomicUsize::new(0);
        Arc::new(Self { number, count, act })
    }

    /// Was there such a moment?
    pub fn has_come(&self) -> bool {
        self.count.load(Ordering::Relaxed) >= self.number
    }
}

impl<Act: Fn() -> Go + Send + Sync> Hook for At<Act> {
    fn at(&self, _: &Moment<'_>) -> Go {
        if self.count.fetch_add(1, Ordering::Relaxed) + 1 == self.number {
            (self.act)()
        } else {
            Go::On
        }
    }
}

/// The story as it goes without trouble.
struct Calm {
    end: End,
    asked: Vec<String>,
    spent: u64,
    runs: usize,
}

impl Calm {
    fn new(story: fn() -> Setup) -> Self {
        let setup = story();
        let end = setup.start().unwrap();
        assert_eq!(setup.fakes.left(), NOTHING);
        Self {
            end,
            asked: setup.asked(),
            spent: setup.fakes.model.spent_micro_dollars(),
            runs: setup.runs().len(),
        }
    }

    fn is_like(&self, setup: &Setup, end: &Result<End, NotYet>, when: &str) {
        assert_eq!(end.as_ref(), Ok(&self.end), "{when}");
        let mut asked = setup.asked();
        // The same question again is not another try, and it costs nothing.
        asked.dedup();
        assert_eq!(asked, self.asked, "{when}");
        let spent = setup.fakes.model.spent_micro_dollars();
        assert_eq!(spent, self.spent, "{when}");
        assert_eq!(setup.fakes.left(), NOTHING, "{when}");
        assert_eq!(setup.fakes.connections.count(), 0, "connected: {when}");
        // Not even beside a world that a crash has left behind.
        let is_alone = |found: &Run| found.machines == 2;
        assert!(setup.runs().iter().all(is_alone), "two worlds: {when}");
    }
}

/// The result of a future that ends soon. `None` if it waits: then it is dropped, as in a crash.
pub fn soon<T>(future: impl Future<Output = T>) -> Option<T> {
    let mut future = pin!(future);
    let mut context = Context::from_waker(Waker::noop());
    (0..100).find_map(|_| match future.as_mut().poll(&mut context) {
        Poll::Ready(value) => Some(value),
        Poll::Pending => None,
    })
}

/// The program ends in the middle of the next `copy_world`: one machine is there, and nobody has
/// written it down.
pub fn crash_in_a_world(setup: &Setup) {
    setup
        .fakes
        .fleet
        .faults
        .next(FleetCall::CopyWorld, FleetFault::Crash);
}

/// The program ends at every moment of the runner, and in the middle of every `copy_world`.
pub fn crash_everywhere(story: fn() -> Setup) {
    let calm = Calm::new(story);
    // The program comes back with other settings. A wish keeps those that it began with.
    let new_settings = Settings {
        model: "another-model".to_owned(),
        max_answer_tokens: 9,
    };
    for number in 1.. {
        let setup = story();
        let stop = At::new(number, || Go::Stop);
        let builder = setup.builder_with(stop.clone(), settings());
        let stopped = run(builder.start(wish()));
        if !stop.has_come() {
            break;
        }
        assert!(stopped.is_err(), "{stopped:?}");
        let builder = setup.builder_with(At::new(0, || Go::On), new_settings.clone());
        let end = run(builder.go_on(&wish().version));
        calm.is_like(&setup, &end, &format!("stopped at moment {number}"));
    }
    for number in 0..calm.runs {
        let setup = story();
        setup.after_run(number, crash_in_a_world);
        let builder = setup.builder();
        assert_eq!(
            soon(builder.start(wish())),
            None,
            "no world after run {number}"
        );
        let end = setup.go_on();
        calm.is_like(&setup, &end, &format!("crashed after run {number}"));
    }
}

/// Each trouble once at every moment of the runner and after every run. `is_clean` says that nothing
/// may be left behind even while the wish waits.
pub fn trouble_everywhere(story: fn() -> Setup, troubles: &[Trouble], is_clean: bool) {
    let calm = Calm::new(story);
    for (what, plan) in troubles {
        let mut happened = 0;
        let mut goes_on = |setup: &Setup, mut end: Result<End, NotYet>, when: String| {
            if end.is_err() {
                happened += 1;
                assert!(
                    !is_clean || setup.fakes.left().is_empty(),
                    "left behind: {when}"
                );
                end = match setup.go_on() {
                    // It was never written down, so the person sends it again.
                    Err(NotYet::NoSuchWish) => setup.start(),
                    other => other,
                };
            }
            calm.is_like(setup, &end, &when);
        };
        for number in 0..=calm.runs {
            let setup = story();
            setup.after_run(number, *plan);
            goes_on(&setup, setup.start(), format!("{what} after run {number}"));
        }
        for number in 1.. {
            let setup = story();
            let plan_it = {
                let (setup, plan) = (setup.clone(), *plan);
                At::new(number, move || {
                    plan(&setup);
                    Go::On
                })
            };
            let builder = setup.builder_with(plan_it.clone(), settings());
            let end = run(builder.start(wish()));
            if !plan_it.has_come() {
                break;
            }
            goes_on(&setup, end, format!("{what} at moment {number}"));
        }
        assert!(happened > 0, "{what} never happened");
    }
}

/// So many seconds that somebody has to end the run.
pub const FOR_EVER: u64 = 100_000;

/// Runs that take their time: the clock moves while they wait.
pub struct Slow {
    setup: Setup,
    checks: Arc<dyn Checks>,
    /// How long each run takes, in order. The ones after them take no time.
    seconds: Mutex<VecDeque<u64>>,
}

impl Slow {
    pub fn new(setup: &Setup, seconds: &[u64]) -> Arc<Self> {
        Arc::new(Self {
            setup: setup.clone(),
            checks: setup.checks(),
            seconds: Mutex::new(seconds.iter().copied().collect()),
        })
    }
}

impl Checks for Slow {
    fn run<'a>(
        &'a self,
        check: &'a Check,
        family: Option<&'a FamilyId>,
        world: &'a TestWorld,
    ) -> Answer<'a, CheckRun, CheckError> {
        Box::pin(async move {
            let seconds = self.seconds.lock().unwrap().pop_front().unwrap_or(0);
            let mut passed = 0;
            poll_fn(|context| {
                if passed >= seconds {
                    return Poll::Ready(());
                }
                passed += 10;
                self.setup.fakes.clock.pass(10);
                context.waker().wake_by_ref();
                Poll::Pending
            })
            .await;
            assert!(seconds < FOR_EVER, "nobody ended the run");
            self.checks.run(check, family, world).await
        })
    }
}
