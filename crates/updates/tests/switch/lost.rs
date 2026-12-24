//! The live database can't be reached for a moment, before anything was decided. Everything goes back, people
//! work on, and the same update switches later (spec 05, "Switch").

use crate::stage::{Going, Stage, outcome};
use yours_core::formats::class_app_v1::{NewMessage, Write};
use yours_core::ids::OperationId;
use yours_core::ports::live::{LiveStore, ReleaseState, Saved};
use yours_core::ports::platform::{Points, Tag, Which};
use yours_core::serves::World;
use yours_core::text::Text;
use yours_core::version::UpdateState;
use yours_testkit::build::{operation, person, step};
use yours_testkit::live::{LiveCall, LiveFault};
use yours_testkit::live_database::{DatabaseCall, DatabaseFault};
use yours_testkit::places::Places;
use yours_testkit::run;
use yours_testkit::school::School;
use yours_updates::plan::MOST_LOST_SWITCHES;
use yours_updates::switch::{Ended, Order};

/// Both calls to the live database before the switch, and how often it has to start again from the point.
const CALLS: [(LiveCall, usize); 2] = [(LiveCall::CloseGate, 0), (LiveCall::Migrate, 1)];

fn order(stage: &Stage, switch: &OperationId) -> Order {
    Order {
        operation: switch.clone(),
        ..stage.order.clone()
    }
}

fn numbered(number: u8) -> OperationId {
    operation(&format!("lost-{number}"))
}

/// The next switch loses the database there. Each time it is a new program.
fn loses(stage: &Stage, call: LiveCall, number: u8) -> Ended {
    stage.live.faults.next(call, LiveFault::Fails);
    let program = stage.program(Places::default());
    let ended = run(program.switcher.switch(&order(stage, &numbered(number)))).unwrap();
    assert_eq!(stage.live.faults.left(), 0);
    assert!(!program.pages.gate.is_closed(), "pages wait");
    let points = run(Points::list(&*stage.platform, &Which::AllOurs)).unwrap();
    let its = |tag: &Tag| tag.operation == numbered(number);
    let left = points
        .iter()
        .filter(|one| one.tag.as_ref().is_some_and(its));
    assert_eq!(left.count(), 0, "its point is still there");
    ended
}

/// A message counts twice if it is saved twice, unlike a small record. The same form again is a repeat.
fn sends(stage: &Stage, text: &str) -> Saved {
    let who = stage.visitor("pupil-1", text);
    let write = Write::CreateMessage(NewMessage {
        to: person("teacher-1"),
        about_pupil: person("pupil-1"),
        text: Text::new(text).unwrap(),
    });
    run(stage.live.save(&who.arrive(), step(1), &write, who.now)).unwrap()
}

fn times(stage: &Stage, text: &str) -> usize {
    let mut times = 0;
    let look = |school: &mut School| {
        let its = school
            .messages
            .iter()
            .filter(|one| one.text.as_str() == text);
        times = its.count();
    };
    stage.live.change_school(&World::Live, look).unwrap();
    times
}

/// What people save in the old release: before the first switch, and between the two.
fn is_there_once(stage: &Stage) {
    for text in ["before", "between"] {
        assert_eq!(times(stage, text), 1, "{text}");
    }
    assert!(stage.has("pupil-1", "kept"));
    assert!(stage.has("pupil-1", "between"));
}

/// A stage on which the first switch has lost the database, and people have worked since.
fn after_the_first(call: LiveCall) -> Stage {
    let stage = Stage::new();
    assert!(matches!(sends(&stage, "before"), Saved::Now(_)));
    let ended = loses(&stage, call, 1);
    assert!(matches!(ended, Ended::PutOff { .. }), "{ended:?}");
    assert!(matches!(sends(&stage, "between"), Saved::Now(_)));
    // The way back has kept that this was saved.
    assert!(matches!(sends(&stage, "before"), Saved::Before(_)));
    let who = stage.visitor("pupil-1", "a record between");
    assert!(matches!(stage.save(&who, "between"), Ok(Saved::Now(_))));
    stage
}

#[test]
fn a_switch_that_could_not_reach_the_database_comes_again_and_no_save_is_lost() {
    for (call, times_back) in CALLS {
        let before = Stage::new().record();
        let stage = after_the_first(call);
        assert_eq!(stage.times_back(), times_back, "{call:?}");
        let record = stage.record();
        assert_eq!(
            (record.state, record.lost_switches),
            (UpdateState::Ready, 1)
        );
        assert_eq!(record.versions, before.versions, "nothing is tested again");
        assert_eq!((record.switch, record.why_stopped), (None, None));
        assert_eq!(stage.access(), stage.before, "everybody keeps their page");

        let program = stage.program(Places::default());
        let ended = run(program.switcher.switch(&stage.order));
        assert_eq!(ended, Ok(Ended::NewRelease), "{call:?}");
        is_there_once(&stage);
        assert!(stage.check(&program));
        assert_eq!(stage.times_back(), times_back, "{call:?}");
    }
}

/// `control` ends at every place of the second switch.
#[test]
fn an_end_during_the_second_switch_leaves_the_old_state_or_the_new_one() {
    for (call, _) in CALLS {
        let (mut old, mut new) = (0, 0);
        for place in 1.. {
            let stage = after_the_first(call);
            let program = stage.program(Places::ending_at(place));
            let ended = outcome(Going::new(program.switcher.switch(&stage.order)).go_on());
            if program.places.passed() < place {
                assert_eq!(ended, Some(Ended::NewRelease));
                break;
            }
            let program = stage.repair();
            is_there_once(&stage);
            if stage.check(&program) {
                new += 1;
            } else {
                old += 1;
            }
        }
        assert!(old > 10 && new > 5, "{call:?}: {old}, {new}");
    }
}

/// It ends at every place of the first one, also on the way back. If the update can still be switched, that
/// works, and otherwise the old release goes on.
#[test]
fn an_end_during_the_first_switch_leaves_an_update_that_is_over_or_can_go_on() {
    for (call, _) in CALLS {
        let (mut again, mut over) = (0, 0);
        for place in 1.. {
            let stage = Stage::new();
            sends(&stage, "before");
            stage.live.faults.next(call, LiveFault::Fails);
            let program = stage.program(Places::ending_at(place));
            let first = order(&stage, &numbered(1));
            let ended = outcome(Going::new(program.switcher.switch(&first)).go_on());
            if program.places.passed() < place {
                assert!(matches!(ended, Some(Ended::PutOff { .. })), "{ended:?}");
                break;
            }
            // It can have ended before the call that was to fail. That must not hit what follows.
            while stage.live.faults.left() > 0 {
                if call == LiveCall::CloseGate {
                    run(stage.live.close_gate(&World::Live)).unwrap_err();
                } else {
                    run(stage.live.migrate(&World::Live, &[])).unwrap_err();
                }
            }
            stage.repair();
            assert!(!stage.is_switched());
            sends(&stage, "between");
            assert_eq!(times(&stage, "before"), 1);
            match stage.record().state {
                UpdateState::Stopped => over += 1,
                UpdateState::Ready => {
                    let program = stage.program(Places::default());
                    let ended = run(program.switcher.switch(&stage.order));
                    assert_eq!(ended, Ok(Ended::NewRelease));
                    assert!(stage.check(&program));
                    again += 1;
                }
                other @ (UpdateState::Planned
                | UpdateState::Copied
                | UpdateState::Migrated
                | UpdateState::VersionsTested
                | UpdateState::Switching
                | UpdateState::Done) => panic!("{other:?}"),
            }
            assert_eq!((times(&stage, "before"), times(&stage, "between")), (1, 1));
        }
        assert!(again > 0 && over > 0, "{call:?}: {again}, {over}");
    }
}

/// Each one held everybody's pages. The count is in the ledger, because each one is in a new program here.
#[test]
fn the_third_one_stops_the_update_and_says_what_was_wrong() {
    let stage = Stage::new();
    for number in 1..MOST_LOST_SWITCHES {
        let (call, _) = CALLS[usize::from(number) % 2];
        let ended = loses(&stage, call, number);
        assert!(matches!(ended, Ended::PutOff { .. }), "{ended:?}");
    }
    let ended = loses(&stage, LiveCall::Migrate, MOST_LOST_SWITCHES);
    assert!(matches!(ended, Ended::OldRelease { .. }), "{ended:?}");
    let record = stage.record();
    assert_eq!(record.state, UpdateState::Stopped);
    assert_eq!(record.lost_switches, MOST_LOST_SWITCHES);
    let why = record.why_stopped.unwrap();
    assert!(why.contains("could not be reached"), "{why}");
    assert!(!stage.is_switched());
    assert_eq!(stage.access(), stage.before);
    assert!(stage.has("pupil-1", "kept"));
}

/// The database answers and says that the change is wrong. It would say so again.
#[test]
fn a_change_that_is_refused_does_not_come_again() {
    let stage = Stage::new();
    stage
        .live
        .faults
        .next(LiveCall::Migrate, LiveFault::Refuses);
    let program = stage.program(Places::default());
    let ended = run(program.switcher.switch(&stage.order)).unwrap();
    assert!(matches!(ended, Ended::OldRelease { .. }), "{ended:?}");
    assert_eq!(stage.record().state, UpdateState::Stopped);
    assert_eq!(stage.record().lost_switches, 0);
    assert!(!stage.check(&program));
}

/// The database is away for longer, so the way back fails twice too, and everybody waits. As soon as it is
/// there again, the same program lets them in and knows that it was not the release.
#[test]
fn a_way_back_that_fails_too_does_not_make_it_the_fault_of_the_release() {
    let opens = |stage: &Stage| stage.live.faults.next(LiveCall::OpenGate, LiveFault::Fails);
    let goes_back = |stage: &Stage| {
        let faults = &stage.database.faults;
        faults.next(DatabaseCall::GoBack, DatabaseFault::Fails);
    };
    for (call, fails) in [
        (LiveCall::CloseGate, &opens as &dyn Fn(&Stage)),
        (LiveCall::Migrate, &goes_back),
    ] {
        for restarts in [false, true] {
            let stage = Stage::new();
            stage.live.faults.next(call, LiveFault::Fails);
            fails(&stage);
            fails(&stage);
            let program = stage.program(Places::default());
            let ended = run(program.switcher.switch(&stage.order)).unwrap();
            assert!(
                matches!(ended, Ended::NotOver { .. }),
                "{call:?}: {ended:?}"
            );
            assert!(program.pages.gate.is_closed());
            let program = if restarts {
                stage.repair()
            } else {
                let ended = run(program.switcher.recover());
                assert!(matches!(ended, Ok(Some(Ended::PutOff { .. }))), "{ended:?}");
                program
            };
            assert!(!stage.check(&program));
            // Nobody knows after a restart what ended the program.
            let expected = if restarts {
                (UpdateState::Stopped, 0)
            } else {
                (UpdateState::Ready, 1)
            };
            let record = stage.record();
            assert_eq!((record.state, record.lost_switches), expected, "{call:?}");
        }
    }
}
