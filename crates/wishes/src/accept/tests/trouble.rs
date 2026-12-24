//! Whatever goes wrong, and wherever the program stops: a wish is in exactly one state, and nothing
//! that is in use goes away (AC 10 and 11).

use super::outside::{TROUBLE, Trouble};
use super::stage::{Idea, Stage, WEEK, ana, both, calls_of_a_start, plans, play, steps, tried};
use crate::accept::{Problem, Stands, Trials};
use serde_json::json;
use yours_core::operation::{Operation, OperationState};
use yours_core::ports::ledger::{Ledger, OperationLog};
use yours_core::ports::live::{AccessChange, LiveStore, ReleaseState};
use yours_core::serves::{AppVersion, World};
use yours_core::version::{VersionRecord, WishState};
use yours_testkit::build::{built, epoch, operation, person, school_time, version, wish};
use yours_testkit::fleet::{FleetCall, FleetFault};
use yours_testkit::orders::in_every_order;
use yours_testkit::run;
use yours_testkit::school::School;

/// What Ana does, or what happens to their app.
#[derive(Debug, Clone, Copy)]
enum Does {
    Try,
    Yes,
    No,
    Back,
    TimePasses,
    Update,
}

/// How a story has to end.
#[derive(Debug, Clone, Copy)]
enum Ends {
    Trying,
    /// They use it.
    Theirs,
    /// They said yes, and are back on the main app.
    Kept,
    Refused,
}

const STORIES: [(&[Does], Ends); 9] = [
    (&[Does::Try], Ends::Trying),
    (&[Does::Try, Does::Yes], Ends::Theirs),
    (&[Does::Try, Does::No], Ends::Refused),
    (&[Does::Try, Does::Yes, Does::No], Ends::Theirs),
    (&[Does::Try, Does::No, Does::Yes], Ends::Refused),
    (&[Does::Try, Does::Yes, Does::Back], Ends::Kept),
    (&[Does::Try, Does::Back], Ends::Refused),
    (&[Does::Try, Does::TimePasses], Ends::Refused),
    (&[Does::Try, Does::Update], Ends::Refused),
];

/// One click. `None`: the program ended in the middle.
fn click(trials: &Trials, does: Does) -> Option<Result<(), Problem>> {
    let (ana, steps) = (ana(), steps());
    match does {
        Does::Try => play(trials.start(&ana, &steps)).map(|told| told.map(drop)),
        Does::Yes => play(trials.yes(&ana, &steps)).map(|told| told.map(drop)),
        Does::No => play(trials.no(&ana, &steps)).map(|told| told.map(drop)),
        Does::Back => play(trials.go_to(&ana, &AppVersion::Main)),
        Does::TimePasses | Does::Update => panic!("nobody clicks on {does:?}"),
    }
}

/// Plays a story. Whoever gets no clear answer clicks again. After a crash the program starts again
/// and tidies first, and it tidies every minute, as `control` does.
fn tell(stage: &Stage, story: &[Does]) {
    let mut trials = stage.program();
    for does in story {
        match does {
            Does::TimePasses => stage.clock.pass(WEEK),
            Does::Update => stage.update(),
            Does::Try | Does::Yes | Does::No | Does::Back => {
                for _click in 0..4 {
                    match click(&trials, *does) {
                        Some(Err(Problem::Later { .. })) => {}
                        Some(_) => break,
                        None => {
                            trials = stage.program();
                            let _ended = play(trials.tidy());
                        }
                    }
                }
            }
        }
    }
    for _minute in 0..3 {
        if play(trials.tidy()).is_none() {
            trials = stage.program();
        }
    }
    // A commit that is still on its way lands when somebody takes the lock.
    run(stage.live.live(&World::Live)).unwrap();
}

fn has_ended(stage: &Stage, ends: Ends, why: &str) {
    let uses = stage.row(&ana()).version().clone();
    match ends {
        Ends::Trying => stage.is_trying(why),
        Ends::Theirs => {
            assert_eq!(uses, wish("steps"), "{why}");
            stage.is_kept(WishState::Accepted, why);
        }
        Ends::Kept => {
            assert_eq!(uses, AppVersion::Main, "{why}");
            stage.is_kept(WishState::Accepted, why);
        }
        Ends::Refused => stage.is_ended(WishState::Refused, why),
    }
}

/// Every call of the program goes wrong once, in every way.
#[test]
fn every_story_ends_in_one_state() {
    let calls = |story: &[Does], ends: Ends| {
        let stage = Stage::new();
        tell(&stage, story);
        has_ended(&stage, ends, &format!("{story:?}, undisturbed"));
        stage.outside.calls()
    };
    let start = calls_of_a_start().len();
    let mut runs = 0;
    for (story, ends) in STORIES {
        // What goes wrong in the first part is the same in every story.
        let from = if story.len() == 1 { 0 } else { start };
        for (number, name) in calls(story, ends).into_iter().enumerate().skip(from) {
            for what in TROUBLE {
                let stage = Stage::new();
                stage.outside.trouble(number, what);
                tell(&stage, story);
                has_ended(
                    &stage,
                    ends,
                    &format!("{story:?}, {what:?} at call {number}, {name}"),
                );
                runs += 1;
            }
            if name == "change_access" {
                let stage = Stage::new();
                stage.is_late_at(number);
                tell(&stage, story);
                has_ended(&stage, ends, &format!("{story:?}, late at call {number}"));
                runs += 1;
            }
        }
    }
    println!("{runs} runs");
}

/// Ana clicks once and closes the page. Whatever has begun, `tidy` ends it.
#[test]
fn a_start_needs_no_second_click() {
    for (number, name) in calls_of_a_start().iter().enumerate() {
        for what in TROUBLE {
            let why = format!("{what:?} at call {number}, {name}");
            let stage = Stage::new();
            let before = (stage.row(&ana()), stage.record("steps"));
            stage.outside.trouble(number, what);
            let _told = play(stage.program().start(&ana(), &steps()));
            let is_on_trial = stage.row(&ana()).stored_trial().is_some();
            let has_begun = is_on_trial || !stage.open().is_empty();
            assert_eq!(run(stage.program().tidy()), Ok(()), "{why}");
            if has_begun {
                stage.is_trying(&why);
            } else {
                let now = (stage.row(&ana()), stage.record("steps"));
                assert_eq!((now, stage.left()), (before, vec![]), "{why}");
            }
        }
    }
}

/// The commit of a yes is still on its way when the program ends, and at the restart the time is up.
#[test]
fn a_late_yes_keeps_its_version() {
    let yes = {
        let stage = tried();
        run(stage.program().yes(&ana(), &steps())).unwrap();
        stage.number_of("change_access")
    };
    let stage = tried();
    stage.is_late_at(yes);
    stage.outside.trouble(yes + 1, Trouble::CrashBefore);
    let _cut_off = play(stage.program().yes(&ana(), &steps()));
    stage.outside.forget();
    stage.clock.pass(WEEK);
    let trials = stage.program();
    assert_eq!(run(trials.tidy()), Ok(()));
    run(stage.live.live(&World::Live)).unwrap();
    has_ended(&stage, Ends::Theirs, "a late yes");
}

#[test]
fn nothing_in_use_is_removed() {
    // The ledger doesn't know of the yes yet.
    let stage = tried();
    stage.lose_the_record_of_a_yes(Trouble::Lost);
    assert_eq!(run(stage.program().tidy()), Ok(()));
    has_ended(&stage, Ends::Theirs, "a version in use");

    // And they have gone on already, to a version that is built on it.
    let stage = tried();
    stage.lose_the_record_of_a_yes(Trouble::Lost);
    let next = VersionRecord {
        parent: wish("steps"),
        ..built("plans")
    };
    run(stage.ledger.save_version(&next)).unwrap();
    let to = AccessChange::MoveTo(wish("plans"));
    let now = school_time();
    run(stage.live.change_access(&World::Live, &ana(), &to, now)).unwrap();
    assert_eq!(run(stage.program().tidy()), Ok(()));
    stage.is_kept(WishState::Accepted, "another one is built on it");
}

/// `tidy` runs every minute, whatever else happens.
#[test]
fn tidying_disturbs_no_start() {
    in_every_order(|order| {
        let stage = Stage::new();
        let trials = stage.program();
        let (ana, steps) = (ana(), steps());
        let (told, tidied) = both(&stage, order, trials.start(&ana, &steps), trials.tidy());
        assert!(matches!(told, Ok(Stands::Trying(_))), "{told:?}");
        assert_eq!(tidied, Ok(()));
        stage.is_trying("tidied meanwhile");
    });
}

/// A start got stuck. `tidy` goes on with it and is done, all between two calls of a start of another
/// wish. That one must see it, or its trial takes the place of the first one.
#[test]
fn a_start_that_goes_on_is_seen_by_the_next_one() {
    let stuck = || {
        let stage = Stage::with_plans();
        let full = FleetFault::Full;
        stage.fleet.faults.next(FleetCall::Publish, full);
        let told = run(stage.program().start(&ana(), &steps()));
        assert!(matches!(told, Err(Problem::Later { .. })), "{told:?}");
        stage.outside.forget();
        stage
    };
    let undisturbed = stuck();
    let told = run(undisturbed.program().start(&ana(), &plans()));
    assert_eq!(told, Err(Problem::OtherTrial));
    for (number, name) in undisturbed.outside.calls().iter().enumerate() {
        let why = format!("before call {number}, {name}");
        let stage = stuck();
        let here = stage.clone();
        let tidies = move || run(here.program().tidy()).unwrap();
        stage.outside.before(number, tidies);
        let told = run(stage.program().start(&ana(), &plans()));
        assert_eq!(told, Err(Problem::OtherTrial), "{why}");
        stage.is_trying(&why);
        assert_eq!(stage.row(&ana()).last_epoch(), epoch(2), "{why}");
    }
}

#[test]
fn a_double_click_starts_one_trial() {
    in_every_order(|order| {
        let stage = Stage::new();
        let trials = stage.program();
        let (ana, steps) = (ana(), steps());
        let clicks = (trials.start(&ana, &steps), trials.start(&ana, &steps));
        let (one, other) = both(&stage, order, clicks.0, clicks.1);
        for told in [&one, &other] {
            // Whoever comes second may have to ask again.
            let is_fine = matches!(told, Ok(Stands::Trying(_)) | Err(Problem::Later { .. }));
            assert!(is_fine, "{told:?}");
        }
        assert!(one.is_ok() || other.is_ok(), "{one:?}, {other:?}");
        stage.is_trying("after a double click");
        assert_eq!(stage.row(&ana).last_epoch(), epoch(2));
    });
}

#[test]
fn one_wish_in_trouble_does_not_stop_the_others() {
    let theirs = Idea {
        author: "pupil-2",
        ..Idea::plans()
    };
    let stage = Stage::with(School::invented(), &[Idea::steps(), theirs.clone()]);
    stage.build(&Idea::steps());
    stage.build(&theirs);
    let trials = stage.program();
    run(trials.start(&ana(), &steps())).unwrap();
    run(trials.start(&person("pupil-2"), &version("plans"))).unwrap();
    stage.clock.pass(WEEK);
    let ended = || {
        let states = ["steps", "plans"].map(|id| stage.record(id).state);
        states
            .iter()
            .filter(|state| **state == WishState::Refused)
            .count()
    };
    stage.fleet.faults.next(FleetCall::Retire, FleetFault::Lost);
    let tidied = run(trials.tidy());
    assert!(matches!(tidied, Err(Problem::Later { .. })), "{tidied:?}");
    assert_eq!(ended(), 1);
    assert_eq!(run(trials.tidy()), Ok(()));
    assert_eq!(ended(), 2);
}

#[test]
fn the_work_of_others_is_left_alone() {
    let stage = tried();
    let theirs = Operation {
        id: operation("somebody-elses"),
        kind: "copy-world".to_owned(),
        input: json!({}),
        steps: vec![],
        state: OperationState::Open,
    };
    run(stage.ledger.add_operation(&theirs)).unwrap();
    assert_eq!(run(stage.program().tidy()), Ok(()));
    let found = run(stage.ledger.operation(&theirs.id)).unwrap();
    assert_eq!(found, Some(theirs));
}

/// `publish` has made a fork by then, and nobody has written it down.
#[test]
fn a_crash_inside_publish_leaves_nothing_behind() {
    for (story, ends) in STORIES {
        let stage = Stage::new();
        let fault = FleetFault::Crash;
        stage.fleet.faults.next(FleetCall::Publish, fault);
        tell(&stage, story);
        assert_eq!(stage.fleet.faults.left(), 0);
        let why = format!("{story:?}, a crash inside `publish`");
        has_ended(&stage, ends, &why);
    }
}
