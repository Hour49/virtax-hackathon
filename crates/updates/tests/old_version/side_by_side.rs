//! The worlds of the test of one old version, side by side (spec 05, "What runs side by side"). Every check
//! and every visit waits at a turnstile, so each order can be played.

use crate::stage::{ALL_WORLDS, App, Ends, OF_A_WORLD, OLD_CHECKS, Plan, Stage, Waits};
use std::collections::BTreeSet;
use yours_core::formats::check::FailureReason;
use yours_core::ids::TestWorldId;
use yours_core::ports::guest::DialError;
use yours_core::ports::live::StoreError;
use yours_core::ports::versions::{CheckError, VisitError};
use yours_core::version::OldVersionSafety::{self, Safe, Unsafe};
use yours_testkit::fleet::{FleetCall, FleetFault};
use yours_testkit::live::{LiveCall, LiveFault};
use yours_testkit::places::Places;

/// Somebody's own app.
const ONE_APP: u64 = 1;

fn why() -> String {
    "planned".to_owned()
}

fn silent() -> Ends {
    Ends::Fails(FailureReason::RequestFailed)
}

fn fails() -> Ends {
    Ends::Fails(FailureReason::ExpectationFailed)
}

fn gone() -> VisitError {
    DialError::NotReached { why: why() }.into()
}

fn store_failed() -> VisitError {
    StoreError::Failed { why: why() }.into()
}

/// Whose call goes on next, by the world that it is in.
#[derive(Debug, Clone, Copy)]
enum Next {
    /// All a little.
    Oldest,
    /// The world that was made first goes to its end, and then the next one.
    FirstWorld,
    LastWorld,
    /// The one in the middle comes to its end before all others.
    MiddleWorld,
}

const ORDERS: [Next; 4] = [
    Next::Oldest,
    Next::FirstWorld,
    Next::LastWorld,
    Next::MiddleWorld,
];

impl Next {
    fn of(self, stage: &Stage, waiting: &[Waits]) -> usize {
        let worlds: Vec<_> = waiting
            .iter()
            .map(|one| stage.world_of(&one.machine))
            .collect();
        // Their names sort in the order in which they were made.
        let there: Vec<_> = worlds.iter().collect::<BTreeSet<_>>().into_iter().collect();
        let which: &TestWorldId = match self {
            Self::Oldest => return 0,
            Self::FirstWorld => there[0],
            Self::LastWorld => there[there.len() - 1],
            Self::MiddleWorld => there[there.len() / 2],
        };
        worlds.iter().position(|world| world == which).unwrap()
    }
}

type Ended = Result<Option<OldVersionSafety>, CheckError>;
/// Two checks that go wrong: in which half, which one, and how.
type TwoEnds = [(usize, &'static str, Ends); 2];
type Changes = Box<dyn FnOnce(&mut Plan)>;

/// How the test ends in this order, and the most worlds that were there at the same time. `looks` is called with
/// their number each time that all of them wait.
fn plays(stage: &Stage, next: Next, mut looks: impl FnMut(usize)) -> (Ended, usize) {
    let mut most = 0;
    let ended = stage.test_held(Places::default(), |waiting| {
        let worlds = stage.worlds();
        most = most.max(worlds);
        looks(worlds);
        next.of(stage, waiting)
    });
    assert_eq!(stage.worlds(), 0, "a world is left after {ended:?}");
    (ended.unwrap(), most)
}

#[test]
fn all_worlds_are_there_at_the_same_time_if_there_is_room() {
    for next in ORDERS {
        let stage = Stage::new(|_| {});
        let (ended, most) = plays(&stage, next, |_| {});
        assert_eq!(ended, Ok(Some(Safe)), "{next:?}");
        assert_eq!(most, ALL_WORLDS, "{next:?}");
    }
}

/// As many as fit, and at least one. An app machine has to fit beside them, because somebody could come who
/// has none. A server that is too small for two worlds does what it always did. No world is asked for in vain.
#[test]
fn there_are_never_more_worlds_than_there_is_room_for() {
    for room in OF_A_WORLD..=ALL_WORLDS as u64 * OF_A_WORLD + ONE_APP {
        let fit = (room - ONE_APP) / OF_A_WORLD;
        let expected = usize::try_from(fit.max(1)).unwrap();
        for next in [Next::FirstWorld, Next::LastWorld] {
            let stage = Stage::new(|plan| plan.room = room);
            let (ended, most) = plays(&stage, next, |_| {});
            assert_eq!(ended, Ok(Some(Safe)), "room for {room}, {next:?}");
            assert_eq!(most, expected, "room for {room}, {next:?}");
            let calls = stage.calls().into_iter();
            let asked = calls.filter(|call| call == "copy_world").count();
            assert_eq!(asked, ALL_WORLDS, "room for {room}, {next:?}");
        }
    }
}

/// One of them has an app that is awake and idle, another one's app sleeps, and a third one begins to use the
/// version now. While the most worlds are there, all three open their app. Only a world that is alone may put an
/// app to sleep.
#[test]
fn nobody_is_kept_out_of_their_app_by_worlds_side_by_side() {
    let (awake, asleep, comes) = ("pupil-1", "pupil-2", "pupil-3");
    for worlds in 2..=ALL_WORLDS {
        // The one that is awake, the one that sleeps, and one more.
        let room = worlds as u64 * OF_A_WORLD + 3 * ONE_APP;
        let stage = Stage::new(|plan| plan.room = room);
        stage.moves(asleep);
        stage.everybody_sleeps();
        stage.moves(awake);
        let its_machine = stage.opens(awake).unwrap();
        let mut is_full = false;
        let (ended, most) = plays(&stage, Next::FirstWorld, |there| {
            assert!(
                stage.is_awake(&its_machine),
                "{worlds} worlds: put to sleep"
            );
            if there == worlds && !is_full {
                is_full = true;
                stage.moves(comes);
                stage.opens(asleep).unwrap();
            }
        });
        assert_eq!(ended, Ok(Some(Safe)), "{worlds} worlds");
        assert_eq!(most, worlds);
        assert!(
            stage.is_awake(&its_machine),
            "{worlds} worlds: put to sleep"
        );
    }
}

/// Two things go wrong in two worlds, and each alone would give another answer. The world that would come first
/// one after the other counts, whichever is over first.
#[test]
fn whatever_is_over_first_the_answer_is_the_same() {
    let ours = |error: VisitError| Ends::Error(error.into());
    let passed_on = |error: VisitError| Err(CheckError::Visit(error));
    let [own, parent, owner] = OLD_CHECKS;
    let cases: [(TwoEnds, Ended); 7] = [
        ([(0, own, silent()), (0, parent, fails())], Ok(None)),
        ([(0, own, fails()), (0, parent, silent())], Ok(Some(Unsafe))),
        ([(0, owner, silent()), (1, own, fails())], Ok(None)),
        ([(0, owner, fails()), (1, own, silent())], Ok(Some(Unsafe))),
        (
            [(0, parent, ours(gone())), (1, owner, fails())],
            passed_on(gone()),
        ),
        (
            [(1, own, ours(store_failed())), (1, owner, ours(gone()))],
            passed_on(store_failed()),
        ),
        (
            [(0, own, fails()), (1, owner, ours(gone()))],
            Ok(Some(Unsafe)),
        ),
    ];
    let little_room = |plan: &mut Plan| plan.room = OF_A_WORLD;
    let much_room = |_: &mut Plan| {};
    for (ends, expected) in cases {
        for room in [little_room as fn(&mut Plan), much_room] {
            for next in ORDERS {
                let stage = Stage::new(|plan| {
                    room(plan);
                    plan.ends = ends.clone().into();
                });
                let (ended, _) = plays(&stage, next, |_| {});
                assert_eq!(ended, expected, "{ends:?}, {next:?}");
            }
        }
    }
}

/// An app that shows a text before anybody types it proves nothing with it, in whichever world.
#[test]
fn what_stood_there_before_counts_in_every_world() {
    let name = "Mira Lumen";
    for next in ORDERS {
        for app in [App::Old, App::New] {
            let stage = Stage::new(|plan| {
                match app {
                    App::Old => plan.owner_old.types = name,
                    App::New => plan.owner_new.types = name,
                }
                plan.always.push((app.other(), name));
            });
            let (ended, _) = plays(&stage, next, |_| {});
            assert_eq!(ended, Ok(Some(Unsafe)), "{app:?}, {next:?}");
        }
    }
}

/// The worlds share one server, so nobody can say why one of them gave no clear answer. The same round does all
/// of them again, one after the other, and only that counts.
#[test]
fn trouble_beside_another_world_is_asked_again_alone() {
    let ways = || {
        let check = |ends: Ends| move |plan: &mut Plan| plan.ends.push((1, "/parent", ends));
        let page =
            |error: VisitError| move |plan: &mut Plan| plan.page = Some((0, App::New, Err(error)));
        let no_answer: VisitError = DialError::NoAnswer { why: why() }.into();
        let ways: [(&str, Changes); 6] = [
            ("silent", Box::new(check(silent()))),
            ("cut off", Box::new(check(Ends::CutOff))),
            ("gone", Box::new(check(Ends::Error(gone().into())))),
            ("ours", Box::new(check(Ends::Error(store_failed().into())))),
            ("a silent page", Box::new(page(no_answer))),
            ("a page of a machine that is gone", Box::new(page(gone()))),
        ];
        ways
    };
    for next in ORDERS {
        for (name, way) in ways() {
            let stage = Stage::new(|plan| {
                plan.only_beside_others = true;
                way(plan);
            });
            let (ended, most) = plays(&stage, next, |_| {});
            assert_eq!(ended, Ok(Some(Safe)), "{name}, {next:?}");
            assert_eq!(most, ALL_WORLDS, "{name}, {next:?}");
            all_again_one_after_the_other(&stage, name);
        }
    }
}

/// The last worlds are a whole test, and each of them had the server to itself.
#[track_caller]
fn all_again_one_after_the_other(stage: &Stage, name: &str) {
    let calls = stage.calls().into_iter();
    let made = calls.filter(|call| call == "copy_world").count();
    assert!(made > ALL_WORLDS, "{name}: nothing was asked again");
    let did = stage.did();
    let worlds: BTreeSet<_> = did.iter().map(|did| &did.world).collect();
    let again: BTreeSet<_> = worlds.into_iter().rev().take(ALL_WORLDS).collect();
    let its = did.iter().filter(|did| again.contains(&did.world));
    let most = its.map(|did| did.worlds).max();
    assert_eq!(most, Some(1), "{name}: something ran beside them");
}

/// It is there once, and not again when the worlds come one after the other.
#[test]
fn a_failure_that_does_not_come_again_changes_nothing() {
    type Fails = fn(&Stage);
    let ways: [(&str, Fails); 6] = [
        ("does not start", |stage| {
            let faults = &stage.fleet.faults;
            faults.next(FleetCall::CopyWorld, FleetFault::CannotStart);
        }),
        ("starts for ever", |stage| {
            let faults = &stage.fleet.faults;
            faults.next(FleetCall::CopyWorld, FleetFault::StillStarting);
        }),
        ("no room", |stage| {
            let faults = &stage.fleet.faults;
            faults.next(FleetCall::CopyWorld, FleetFault::Full);
        }),
        ("a world that nobody heard of", |stage| {
            let faults = &stage.fleet.faults;
            faults.next(FleetCall::CopyWorld, FleetFault::LostButDone);
        }),
        ("a world that cannot be removed", |stage| {
            stage.fleet.faults.next(FleetCall::Retire, FleetFault::Lost);
        }),
        ("database", |stage| {
            stage.live.faults.next(LiveCall::Migrate, LiveFault::Fails);
        }),
    ];
    for (name, fails) in ways {
        let stage = Stage::new(|_| {});
        fails(&stage);
        let left = || stage.fleet.faults.left() + stage.live.faults.left();
        assert_eq!(left(), 1);
        assert_eq!(stage.answer(), Ok(Some(Safe)), "{name}");
        assert_eq!(left(), 0, "{name}: it did not happen");
        all_again_one_after_the_other(&stage, name);
    }
}

/// Several worlds are there when the program ends, one of them half made perhaps. All are made for the update, so
/// its end finds them.
#[test]
fn an_end_with_several_worlds_leaves_none_after_the_clearing_up() {
    let mut most = 0;
    // Every third place is enough, and quicker.
    for place in (1..5000).step_by(3) {
        let stage = Stage::new(|_| {});
        let places = Places::ending_at(place);
        let ended = stage.test_held(places, |waiting| Next::Oldest.of(&stage, waiting));
        if ended.is_some() {
            assert_eq!(ended, Some(Ok(Some(Safe))));
            assert_eq!(most, ALL_WORLDS, "never all at the same time");
            return;
        }
        most = most.max(stage.worlds());
        stage.clear_up();
        assert_eq!(stage.worlds(), 0, "place {place}");
        stage.assert_live_as_before();
    }
    panic!("it never comes to an end");
}
