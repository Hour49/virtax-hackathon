//! The live database can't be reached for a moment, and the switch did not happen. Everything goes back, people
//! work on, and the same update switches later (spec 05, "Switch").

use crate::outside::Strange;
use crate::stage::{Going, Stage, outcome};
use yours_core::formats::class_app_v1::{NewMessage, Write};
use yours_core::ids::OperationId;
use yours_core::ports::ledger::Ledger;
use yours_core::ports::live::{AccessChange, LiveStore, Saved};
use yours_core::ports::platform::{Points, Tag, Which};
use yours_core::serves::{AppVersion, World};
use yours_core::text::Text;
use yours_core::version::{UpdateState, WishState};
use yours_testkit::build::{operation, person, step, version, wish};
use yours_testkit::live::{LiveCall, LiveFault};
use yours_testkit::live_database::{DatabaseCall, DatabaseFault};
use yours_testkit::places::Places;
use yours_testkit::run;
use yours_testkit::school::School;
use yours_updates::plan::MOST_LOST_SWITCHES;
use yours_updates::switch::{Ended, Order};

/// One way in which a switch loses the live database.
struct Loses {
    name: &'static str,
    plan: fn(&Stage),
    /// How often the old database has to start again from the point.
    times_back: usize,
}

const LOSES: [Loses; 6] = [
    Loses {
        name: "pause saves",
        plan: |stage| {
            stage
                .live
                .faults
                .next(LiveCall::CloseGate, LiveFault::Fails)
        },
        times_back: 0,
    },
    // The first one who asks for everybody.
    Loses {
        name: "write down open yeses",
        plan: |stage| stage.live.faults.next(LiveCall::Everyone, LiveFault::Fails),
        times_back: 0,
    },
    Loses {
        name: "change the database",
        plan: |stage| stage.live.faults.next(LiveCall::Migrate, LiveFault::Fails),
        times_back: 1,
    },
    Loses {
        name: "read the people",
        plan: |stage| *stage.strange.lock().unwrap() = Some(Strange::LosesThePeople),
        times_back: 1,
    },
    Loses {
        name: "switch",
        plan: |stage| stage.live.faults.next(LiveCall::Switch, LiveFault::Fails),
        times_back: 1,
    },
    Loses {
        name: "switch, no answer",
        plan: |stage| stage.live.faults.next(LiveCall::Switch, LiveFault::Lost),
        times_back: 1,
    },
];

/// The program can end before the failure that was planned for it. That must not hit what follows.
fn forget_the_plan(stage: &Stage) {
    *stage.strange.lock().unwrap() = None;
    stage.live.faults.forget();
}

/// The way back fails too, with everything that it needs.
fn fails_on_the_way_back(stage: &Stage, loses: &Loses) {
    if loses.times_back == 0 {
        stage.live.faults.next(LiveCall::OpenGate, LiveFault::Fails);
    } else {
        let faults = &stage.database.faults;
        faults.next(DatabaseCall::GoBack, DatabaseFault::Fails);
    }
}

/// The state of the update, and how many switches it has lost.
fn stands(stage: &Stage) -> (UpdateState, u8) {
    let record = stage.record();
    (record.state, record.lost_switches)
}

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
fn loses(stage: &Stage, way: &Loses, number: u8) -> Ended {
    (way.plan)(stage);
    let program = stage.program(Places::default());
    let ended = run(program.switcher.switch(&order(stage, &numbered(number)))).unwrap();
    assert_eq!(stage.live.faults.left(), 0, "{}", way.name);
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
fn after_the_first(way: &Loses) -> Stage {
    let stage = Stage::new();
    assert!(matches!(sends(&stage, "before"), Saved::Now(_)));
    let ended = loses(&stage, way, 1);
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
    for way in &LOSES {
        let name = way.name;
        let before = Stage::new().record();
        let stage = after_the_first(way);
        assert_eq!(stage.times_back(), way.times_back, "{name}");
        assert_eq!(stands(&stage), (UpdateState::Ready, 1), "{name}");
        let record = stage.record();
        assert_eq!(record.versions, before.versions, "nothing is tested again");
        assert_eq!((record.switch, record.why_stopped), (None, None));
        assert_eq!(stage.access(), stage.before, "everybody keeps their page");

        let program = stage.program(Places::default());
        let ended = run(program.switcher.switch(&stage.order));
        assert_eq!(ended, Ok(Ended::NewRelease), "{name}");
        is_there_once(&stage);
        assert!(stage.check(&program));
        assert_eq!(stage.times_back(), way.times_back, "{name}");
    }
}

/// `control` ends at every place of the second switch.
#[test]
fn an_end_during_the_second_switch_leaves_the_old_state_or_the_new_one() {
    for way in &LOSES {
        let (mut old, mut new) = (0, 0);
        for place in 1.. {
            let stage = after_the_first(way);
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
        assert!(old > 10 && new > 5, "{}: {old}, {new}", way.name);
    }
}

/// It ends at every place of the first one, also on the way back. If the update can still be switched, that
/// works, and otherwise the old release goes on.
#[test]
fn an_end_during_the_first_switch_leaves_an_update_that_is_over_or_can_go_on() {
    for way in &LOSES {
        let (mut again, mut over) = (0, 0);
        for place in 1.. {
            let stage = Stage::new();
            sends(&stage, "before");
            (way.plan)(&stage);
            let program = stage.program(Places::ending_at(place));
            let first = order(&stage, &numbered(1));
            let ended = outcome(Going::new(program.switcher.switch(&first)).go_on());
            if program.places.passed() < place {
                assert!(matches!(ended, Some(Ended::PutOff { .. })), "{ended:?}");
                break;
            }
            forget_the_plan(&stage);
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
        assert!(again > 0 && over > 0, "{}: {again}, {over}", way.name);
    }
}

/// Each one held everybody's pages. The count is in the ledger, because each one is in a new program here.
#[test]
fn the_third_one_stops_the_update_and_says_what_was_wrong() {
    for last in &LOSES {
        let stage = Stage::new();
        for (way, number) in LOSES.iter().zip(1..MOST_LOST_SWITCHES) {
            let ended = loses(&stage, way, number);
            assert!(matches!(ended, Ended::PutOff { .. }), "{ended:?}");
        }
        let ended = loses(&stage, last, MOST_LOST_SWITCHES);
        assert!(matches!(ended, Ended::OldRelease { .. }), "{ended:?}");
        let expected = (UpdateState::Stopped, MOST_LOST_SWITCHES);
        assert_eq!(stands(&stage), expected, "{}", last.name);
        let why = stage.record().why_stopped.unwrap();
        assert!(why.contains("could not be reached"), "{why}");
        // It can also be a lock or a full disk, so the owner reads what it was.
        assert!(why.contains("planned"), "{why}");
        assert!(!stage.is_switched());
        assert_eq!(stage.access(), stage.before);
        assert!(stage.has("pupil-1", "kept"));
    }
}

/// The database answers and says that the change or the plan is wrong. It would say so again.
#[test]
fn what_the_database_refuses_does_not_come_again() {
    let change = |stage: &Stage| {
        let faults = &stage.live.faults;
        faults.next(LiveCall::Migrate, LiveFault::Refuses);
    };
    let plan = |stage: &Stage| {
        *stage.strange.lock().unwrap() = Some(Strange::ForgetsSomebody);
    };
    for refuses in [&change as &dyn Fn(&Stage), &plan] {
        let stage = Stage::new();
        refuses(&stage);
        let program = stage.program(Places::default());
        let ended = run(program.switcher.switch(&stage.order)).unwrap();
        assert!(matches!(ended, Ended::OldRelease { .. }), "{ended:?}");
        assert_eq!(stands(&stage), (UpdateState::Stopped, 0));
        assert!(!stage.check(&program));
    }
}

/// Nobody asks the database whether a pause or a change happened. So it ends as after a crash.
#[test]
fn an_earlier_step_without_an_answer_does_not_come_again() {
    for call in [LiveCall::CloseGate, LiveCall::Migrate] {
        for fault in [LiveFault::Lost, LiveFault::LostButDone, LiveFault::Late] {
            let stage = Stage::new();
            stage.live.faults.next(call, fault);
            let program = stage.program(Places::default());
            let ended = run(program.switcher.switch(&stage.order)).unwrap();
            assert!(matches!(ended, Ended::OldRelease { .. }), "{ended:?}");
            let expected = (UpdateState::Stopped, 0);
            assert_eq!(stands(&stage), expected, "{call:?}, {fault:?}");
        }
    }
}

/// The same program lost one switch, and still knows it. The second one ends for another reason, and that stops
/// the update.
#[test]
fn a_lost_switch_excuses_only_itself() {
    for way in &LOSES {
        for fault in [LiveFault::Refuses, LiveFault::Lost, LiveFault::LostButDone] {
            let stage = Stage::new();
            (way.plan)(&stage);
            let program = stage.program(Places::default());
            let first = run(program.switcher.switch(&order(&stage, &numbered(1))));
            assert!(matches!(first, Ok(Ended::PutOff { .. })), "{first:?}");
            stage.live.faults.next(LiveCall::Migrate, fault);
            let second = run(program.switcher.switch(&stage.order));
            assert!(matches!(second, Ok(Ended::OldRelease { .. })), "{second:?}");
            assert_eq!(stands(&stage), (UpdateState::Stopped, 1), "{}", way.name);
            assert_eq!(stage.record().why_stopped, None, "the run says the reason");
            assert!(!stage.check(&program));
        }
    }
}

/// Somebody said yes a moment before the first switch, and only the live database knows it. Whether the first
/// switch wrote it down or not, it is not lost.
#[test]
fn an_open_yes_outlives_a_lost_switch() {
    for way in &LOSES {
        let stage = Stage::new();
        let who = person("pupil-5");
        let trial = stage.access()[&who].stored_trial().unwrap().epoch;
        let yes = AccessChange::Accept {
            epoch: trial,
            copy_records: None,
        };
        stage.change("pupil-5", yes).unwrap();
        let ended = loses(&stage, way, 1);
        assert!(matches!(ended, Ended::PutOff { .. }), "{ended:?}");
        assert_eq!(*stage.access()[&who].version(), wish("draft"));
        let program = stage.program(Places::default());
        let ended = run(program.switcher.switch(&stage.order));
        assert_eq!(ended, Ok(Ended::NewRelease), "{}", way.name);
        // Nobody has tested it with the new release. The next update carries it over.
        assert_eq!(*stage.access()[&who].version(), AppVersion::Main);
        let draft = run(stage.ledger.version(&version("draft")));
        assert_eq!(draft.unwrap().unwrap().state, WishState::Accepted);
    }
}

/// So a step that was lost can't be refused later in the same switch. Not even if the way back has to be
/// tried again and again.
#[test]
fn no_step_that_was_lost_is_tried_again_in_the_same_switch() {
    for way in &LOSES {
        let stage = Stage::new();
        (way.plan)(&stage);
        for _ in 0..4 {
            fails_on_the_way_back(&stage, way);
        }
        let program = stage.program(Places::default());
        let mut ended = run(program.switcher.switch(&stage.order)).unwrap();
        let mut repairs = 0;
        while matches!(ended, Ended::NotOver { .. }) {
            repairs += 1;
            assert!(repairs < 10, "{}: {ended:?}", way.name);
            ended = run(program.switcher.recover()).unwrap().unwrap();
        }
        assert!(repairs > 1, "{}", way.name);
        assert!(matches!(ended, Ended::PutOff { .. }), "{ended:?}");
        let calls = program.places.calls();
        for step in ["pause saves", "write down yeses", "migrate", "switch"] {
            let times = calls.iter().filter(|call| *call == step).count();
            assert!(times < 2, "{}: {step} {times} times", way.name);
        }
    }
}

/// The database is away for longer, so the way back fails twice too, and everybody waits. As soon as it is
/// there again, the same program lets them in and knows that it was not the release.
#[test]
fn a_way_back_that_fails_too_does_not_make_it_the_fault_of_the_release() {
    for way in &LOSES {
        for restarts in [false, true] {
            let name = way.name;
            let stage = Stage::new();
            (way.plan)(&stage);
            fails_on_the_way_back(&stage, way);
            fails_on_the_way_back(&stage, way);
            let program = stage.program(Places::default());
            let ended = run(program.switcher.switch(&stage.order)).unwrap();
            assert!(matches!(ended, Ended::NotOver { .. }), "{name}: {ended:?}");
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
            assert_eq!(stands(&stage), expected, "{name}");
        }
    }
}

/// Whoever loses the switch often can't look either. Until the database answers, it is open what happened, and
/// nothing is counted. Then its answer decides, and not the failure before it.
#[test]
fn a_lost_switch_is_counted_only_when_the_database_says_that_it_never_happened() {
    use LiveFault::{Fails, Late, Lost, LostButDone};
    for (fault, happened) in [
        (Fails, false),
        (Lost, false),
        (LostButDone, true),
        (Late, true),
    ] {
        // The first looks are the step's and the runner's, and the third one belongs to the way back.
        for looks in 0..=3 {
            for restarts in [false, true] {
                let stage = Stage::new();
                stage.live.faults.next(LiveCall::Switch, fault);
                for _ in 0..looks {
                    stage.live.faults.next(LiveCall::Live, Fails);
                }
                let mut program = stage.program(Places::default());
                let mut ended = run(program.switcher.switch(&stage.order)).unwrap();
                assert_eq!(stage.live.faults.left(), 0);
                let is_open = matches!(ended, Ended::NotOver { .. });
                assert_eq!(is_open, looks == 3, "{fault:?}, {looks}: {ended:?}");
                if is_open {
                    assert!(program.pages.gate.is_closed(), "pages were let in");
                    assert_eq!(stands(&stage), (UpdateState::Switching, 0));
                    assert_eq!(stage.times_back(), 0);
                    if restarts {
                        program = stage.restart(Places::default());
                    }
                    ended = run(program.switcher.recover()).unwrap().unwrap();
                }
                let expected = if happened {
                    assert_eq!(ended, Ended::NewRelease);
                    (UpdateState::Done, 0)
                } else if is_open && restarts {
                    assert!(matches!(ended, Ended::OldRelease { .. }), "{ended:?}");
                    (UpdateState::Stopped, 0)
                } else {
                    assert!(matches!(ended, Ended::PutOff { .. }), "{ended:?}");
                    (UpdateState::Ready, 1)
                };
                assert_eq!(stands(&stage), expected, "{fault:?}, {looks}");
                assert_eq!(stage.check(&program), happened);
            }
        }
    }
}

/// The commit arrives, and its answer does not. `control` ends at every place around that.
#[test]
fn a_switch_that_happened_without_an_answer_goes_forward_and_is_never_counted() {
    for fault in [LiveFault::LostButDone, LiveFault::Late] {
        for looks in 0..=3 {
            let mut new = 0;
            for place in 1.. {
                let stage = Stage::new();
                stage.live.faults.next(LiveCall::Switch, fault);
                for _ in 0..looks {
                    stage.live.faults.next(LiveCall::Live, LiveFault::Fails);
                }
                let program = stage.program(Places::ending_at(place));
                drop(Going::new(program.switcher.switch(&stage.order)).go_on());
                if program.places.passed() < place {
                    break;
                }
                forget_the_plan(&stage);
                let program = stage.repair();
                if stage.check(&program) {
                    assert_eq!(stage.record().state, UpdateState::Done);
                    new += 1;
                }
                assert_eq!(stage.record().lost_switches, 0, "place {place}");
            }
            assert!(new > 0, "{fault:?}, {looks}");
        }
    }
}
