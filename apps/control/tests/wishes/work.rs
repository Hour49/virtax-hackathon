//! What goes on while nobody looks: the wishes are built, and the trials end.

use crate::buttons::kept;
use crate::outside::Trouble;
use crate::porter::Bad;
use crate::restart::{Books, at_the_form, sent, undisturbed};
use crate::stage::{ANA, BEN, play, settle};
use crate::town::{CLOCK, Person, SCRIPTS, STEPS, Town, is};
use control::manage::wishes::work::{Settling, Wishing};
use control::shell::work::WorkState;
use control::wiring::{Ai, Ports};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use tokio::time::{Instant, sleep};
use yours_core::Answer;
use yours_core::formats::release::AppSource;
use yours_core::ids::{PointId, ReleaseId};
use yours_core::lease::Lease;
use yours_core::ports::fleet::{
    Fleet, FleetError, FreeRoom, NewBuild, Retire, TestWorld, WorldCopy,
};
use yours_core::ports::model::ModelError;
use yours_core::serves::{Serves, World};
use yours_core::version::WishState;
use yours_testkit::fleet::{FleetCall, FleetFault};

/// The pauses are 5, 10, 20, 40, 80 and 160 seconds, and then always 5 minutes.
const TRIES: [u64; 9] = [0, 5, 15, 35, 75, 155, 315, 615, 915];

/// So long the real fleet waits for a machine that doesn't answer.
pub const SLOW: Duration = Duration::from_secs(30);

/// Time goes by for the program. Its clock on the wall stands still.
pub async fn pass(seconds: u64) {
    sleep(Duration::from_secs(seconds)).await;
}

/// They send a wish from the form on their first page.
pub async fn sends(town: &Town, name: &str, words: &str) -> Person {
    let mut who = town.signs_in(name).await;
    let form = who.opens("/").await;
    who.sends(&form, words).await;
    who
}

/// The browser is gone in the middle of the request, after each call of it. If the wish was written down, it is
/// built, and nobody has to come back for that.
#[test]
fn a_closed_tab_stops_nothing() {
    let calls = play(async {
        let (town, ben, form) = at_the_form().await;
        town.answers(ben.wish(&form, STEPS)).await;
        town.outside.calls()
    });
    let last = calls.iter().position(|name| *name == "add_operation");
    let last = last.unwrap();
    for (number, name) in calls.iter().enumerate().take(last + 1) {
        play(async {
            let (town, mut ben, form) = at_the_form().await;
            let _works = town.works();
            settle().await;
            town.outside.forget();
            town.outside.trouble(number, Trouble::CrashAfter);
            town.is_cut_off(ben.wish(&form, STEPS)).await;
            let is_taken = !town.rows().await.open.is_empty();
            assert_eq!(is_taken, number == last, "after {name}");
            pass(Wishing::LONGEST.as_secs()).await;
            let shows = if is_taken {
                "ready"
            } else {
                "no wish, a pupil"
            };
            is(&ben.opens("/").await, shows);
        });
    }
}

/// Never more at the same time, and never fewer while a wish is in line.
#[test]
fn two_at_once() {
    let line = [
        (BEN, STEPS),
        ("teacher-1", CLOCK),
        ("parent-1", SCRIPTS),
        // The AI says the same about it.
        (ANA, &*format!("{SCRIPTS} Please.")),
    ];
    play(async {
        for at_once in [Ai::AT_ONCE, 1, 3] {
            let set = |ports: &mut Ports| ports.ai.as_mut().unwrap().at_once = at_once;
            let town = Town::with(set).await;
            for (name, words) in line {
                sends(&town, name, words).await;
            }
            let turns = &town.porter.turns;
            turns.hold(true);
            let _works = town.works();
            let mut begun: Vec<String> = Vec::new();
            loop {
                settle().await;
                let waiting = turns.waiting();
                let open = town.rows().await.open.len();
                assert_eq!(waiting.len(), at_once.min(open), "{waiting:?}");
                if waiting.is_empty() {
                    break;
                }
                let new = waiting.iter().filter(|wish| !begun.contains(wish));
                begun.extend(new.cloned().collect::<Vec<_>>());
                turns.let_go(0);
            }
            // The oldest first.
            assert_eq!(begun, line.map(|(_, words)| words));
        }
    });
}

#[test]
fn a_new_wish_is_begun_at_once() {
    play(async {
        let town = Town::new().await;
        let _works = town.works();
        pass(1_000).await;
        for (name, words) in [(BEN, STEPS), ("teacher-1", CLOCK)] {
            let mut who = sends(&town, name, words).await;
            settle().await;
            is(&who.opens("/").await, "ready");
        }
    });
}

/// Even if only one wish is worked on at a time, one that has to wait holds up nobody. And a new wish of somebody
/// else is no reason to try it earlier.
#[test]
fn trouble_waits_longer_each_time() {
    play(async {
        let town = Town::with(|ports| ports.ai.as_mut().unwrap().at_once = 1).await;
        town.porter.sends_away(STEPS, Bad::Says(ModelError::Busy));
        let _works = town.works();
        let mut ben = sends(&town, BEN, STEPS).await;
        pass(100).await;
        is(&ben.opens("/").await, "it waits");
        let mut teacher = sends(&town, "teacher-1", CLOCK).await;
        settle().await;
        is(&teacher.opens("/").await, "ready");
        pass(900).await;
        is(&ben.opens("/").await, "it waits");
        assert_eq!(town.porter.times(STEPS), TRIES);
        town.porter.is_kind();
        pass(Wishing::LONGEST.as_secs()).await;
        is(&ben.opens("/").await, "ready");
    });
}

/// So the works may repeat every "later", and no trouble makes a wish dearer.
#[test]
fn what_cost_nothing_waits_for_the_same_question() {
    type Plan = fn(&Town);
    let costs_nothing: [(&str, Plan); 5] = [
        ("busy", |town| town.model.faults.next((), ModelError::Busy)),
        ("the money is spent", |town| {
            town.model.faults.next((), ModelError::CapReached);
        }),
        ("refused", |town| {
            let why = "not today".to_owned();
            town.model.faults.next((), ModelError::Refused { why });
        }),
        ("nobody can ask the AI", |town| {
            let why = "the limit of the account is reached".to_owned();
            town.model.faults.next((), ModelError::Unavailable { why });
        }),
        ("no room for a test", |town| {
            let faults = &town.stage().fleet.faults;
            faults.next(FleetCall::CopyWorld, FleetFault::Full);
        }),
    ];
    let (_, books) = undisturbed();
    play(async {
        for (what, plan) in costs_nothing {
            let (town, mut ben) = sent().await;
            plan(&town);
            let _works = town.works();
            settle().await;
            is(&ben.opens("/").await, "it waits");
            pass(6).await;
            is(&ben.opens("/").await, "ready");
            let asked = town.model.asked();
            let again = match what {
                // It is about the test, and by then the wish is okay.
                "no room for a test" => 1,
                _ => 0,
            };
            assert_eq!(asked[again], asked[again + 1], "{what}");
            // Nobody asks more often than that: is it okay, the test, the code, what was decided.
            assert_eq!(asked.len(), 5, "{what}");
            assert_eq!(Books::of(&town).await, books, "{what}");
        }
    });
}

#[test]
fn what_was_paid_uses_up_a_try() {
    play(async {
        let why = "the connection broke".to_owned();
        for paid in [
            ModelError::NoText,
            ModelError::CutOff,
            ModelError::TimedOut,
            ModelError::Lost { why },
        ] {
            let (town, mut ben) = sent().await;
            town.model.faults.next((), paid);
            let _works = town.works();
            settle().await;
            is(&ben.opens("/").await, "ready");
            // It hit the first question of all.
            let asked = town.model.asked().into_iter();
            let asked: Vec<_> = asked
                .map(|one| (one.prompt, one.try_number))
                .filter(|(prompt, _)| prompt != "wish-cards")
                .collect();
            let next = [
                ("wish-okay", 1),
                ("wish-okay", 2),
                ("wish-check", 1),
                ("wish-code", 1),
            ];
            assert_eq!(
                asked,
                next.map(|(prompt, number)| (prompt.to_owned(), number))
            );
        }
    });
}

/// One call gets no answer, with its work done or not. That can be any call, also one with which the works only
/// look for something to do. The wish gets there by itself.
#[test]
fn a_lost_answer_only_takes_longer() {
    let (calls, books) = undisturbed();
    for (number, name) in calls.iter().enumerate() {
        for trouble in [Trouble::Lost, Trouble::LostButDone] {
            play(async {
                let (town, mut ben) = sent().await;
                town.outside.trouble(number, trouble);
                let _works = town.works();
                pass(2 * Wishing::LONGEST.as_secs()).await;
                is(&ben.opens("/").await, "ready");
                let mut left = Books::of(&town).await;
                if *name == "change_access" {
                    // The trials ask again at once, and that begins the same trial once more. Nobody has used it
                    // in between.
                    left.epochs.clone_from(&books.epochs);
                }
                let when = format!("{trouble:?} at call {number}, {name}");
                assert_eq!(left, books, "{when}");
            });
        }
    }
}

/// The work goes on, and it is not started again: that would drop the wishes of everybody, and after a few times
/// it would be given up.
#[test]
fn a_panic_holds_up_nobody() {
    play(async {
        let town = Town::new().await;
        town.porter.sends_away(STEPS, Bad::Panics);
        let mut ben = sends(&town, BEN, STEPS).await;
        let mut teacher = sends(&town, "teacher-1", CLOCK).await;
        let works = town.works();
        settle().await;
        is(&teacher.opens("/").await, "ready");
        is(&ben.opens("/").await, "it waits");
        pass(1_000).await;
        assert_eq!(town.porter.times(STEPS), TRIES);
        let states = works.states();
        assert!(
            states.contains(&("wishing", WorkState::Running)),
            "{states:?}"
        );
        town.porter.is_kind();
        pass(Wishing::LONGEST.as_secs()).await;
        is(&ben.opens("/").await, "ready");
    });
}

/// Nobody works on a wish any more, neither after a stop nor after a crash.
#[test]
fn a_stop_ends_at_once() {
    play(async {
        for is_asked in [true, false] {
            let town = Town::new().await;
            let mut ben = sends(&town, BEN, STEPS).await;
            let mut teacher = sends(&town, "teacher-1", CLOCK).await;
            let turns = &town.porter.turns;
            turns.hold(true);
            let works = town.works();
            settle().await;
            assert_eq!(turns.waiting(), [STEPS, CLOCK]);
            if is_asked {
                let before = Instant::now();
                let cut_off = works.stop(Duration::from_secs(10)).await;
                assert_eq!(cut_off, [""; 0]);
                assert!(before.elapsed() < Duration::from_secs(1));
            } else {
                drop(works);
            }
            settle().await;
            assert_eq!(turns.waiting(), [""; 0], "asked: {is_asked}");
            turns.hold(false);
            town.starts_with(|_| {}).await;
            let _works = town.works();
            settle().await;
            is(&ben.opens("/").await, "ready");
            is(&teacher.opens("/").await, "ready");
        }
    });
}

/// For a while, nobody can make or remove a clean point of a version. Test worlds work.
pub struct Stuck {
    fleet: Arc<dyn Fleet>,
    is_stuck: AtomicBool,
    /// So long it takes until it says so.
    takes: Duration,
}

impl Stuck {
    pub fn puts_itself_before(ports: &mut Ports, takes: Duration) -> Arc<Self> {
        let stuck = Arc::new(Self {
            fleet: ports.fleet.clone(),
            is_stuck: AtomicBool::new(true),
            takes,
        });
        ports.fleet = stuck.clone();
        stuck
    }

    fn is_repaired(&self) {
        self.is_stuck.store(false, Ordering::Relaxed);
    }

    async fn works(&self, or: FleetError) -> Result<(), FleetError> {
        if !self.is_stuck.load(Ordering::Relaxed) {
            return Ok(());
        }
        if !self.takes.is_zero() {
            sleep(self.takes).await;
        }
        Err(or)
    }
}

impl Fleet for Stuck {
    fn build_base<'a>(
        &'a self,
        release: &'a ReleaseId,
        app: &'a AppSource,
        school: &'a PointId,
    ) -> Answer<'a, PointId, FleetError> {
        self.fleet.build_base(release, app, school)
    }

    fn workspace<'a>(&'a self, from: &'a PointId) -> Answer<'a, Lease, FleetError> {
        self.fleet.workspace(from)
    }

    fn publish<'a>(&'a self, build: &'a NewBuild) -> Answer<'a, PointId, FleetError> {
        Box::pin(async move {
            self.works(FleetError::Full).await?;
            self.fleet.publish(build).await
        })
    }

    fn lease<'a>(&'a self, world: &'a World, serves: &'a Serves) -> Answer<'a, Lease, FleetError> {
        self.fleet.lease(world, serves)
    }

    fn copy_world<'a>(&'a self, copy: &'a WorldCopy) -> Answer<'a, TestWorld, FleetError> {
        self.fleet.copy_world(copy)
    }

    fn retire<'a>(&'a self, what: &'a Retire) -> Answer<'a, (), FleetError> {
        Box::pin(async move {
            if matches!(what, Retire::Version(_) | Retire::Machines(_)) {
                self.works(FleetError::StillStarting).await?;
            }
            self.fleet.retire(what).await
        })
    }

    fn free_room(&self) -> Answer<'_, FreeRoom, FleetError> {
        self.fleet.free_room()
    }
}

/// The trials begin nothing else for somebody whose last start is not done, also when they don't want that wish
/// any more. The page can't name a reason, but it says that the wish waits.
#[test]
fn a_start_without_room_keeps_their_next_wish_waiting() {
    play(async {
        let (town, mut ben) = kept().await;
        let mut fleet = None;
        town.starts_with(|ports| fleet = Some(Stuck::puts_itself_before(ports, Duration::ZERO)))
            .await;
        let _works = town.works();
        let old = ben.opens("/").await;
        ben.sends(&old, CLOCK).await;
        settle().await;
        is(&ben.opens("/").await, "it waits");
        let ends = ben.chooses(&old, "main").await;
        is(&ends, "another app ends the wish");
        is(&ben.presses(&ends, "/use").await, "the normal app");
        let page = ben.opens("/").await;
        is(&page, "out of date");
        ben.sends(&page, CLOCK).await;
        for seconds in [0, 1_000] {
            settle().await;
            pass(seconds).await;
            is(&ben.opens("/").await, "it waits");
        }
        fleet.unwrap().is_repaired();
        pass(Wishing::LONGEST.as_secs() + Settling::EVERY.as_secs()).await;
        is(&ben.opens("/").await, "ready");
        let newest = town.made().await.pop().unwrap();
        let row = town.row(BEN).await;
        assert_eq!(row.stored_trial().unwrap().version, newest.id);
    });
}

/// Nobody has to open a page for that. If it fails for a while, it is not given up.
#[test]
fn a_trial_is_cleared_away_within_a_minute_after_its_time() {
    play(async {
        let (town, _) = sent().await;
        let before = town.things();
        town.builds().await;
        let mut fleet = None;
        town.starts_with(|ports| fleet = Some(Stuck::puts_itself_before(ports, Duration::ZERO)))
            .await;
        let works = town.works();
        settle().await;
        town.stage().clock.pass(8 * 24 * 3600);
        let every = Settling::EVERY.as_secs();
        pass(every + 1).await;
        assert_eq!(town.row(BEN).await.stored_trial(), None);
        assert_ne!(town.things(), before);
        pass(10 * every).await;
        let states = works.states();
        assert!(
            states.contains(&("settling", WorkState::Running)),
            "{states:?}"
        );
        fleet.unwrap().is_repaired();
        pass(every + 1).await;
        assert_eq!(town.made().await[0].state, WishState::Refused);
        assert_eq!(town.things(), before);
    });
}
