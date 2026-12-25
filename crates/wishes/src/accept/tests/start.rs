//! From a checked wish to its trial (AC 1 to 5). These tests need only `start` and `trying`.

use super::outside::{TROUBLE, Trouble};
use super::stage::{
    CHANGE, Idea, NOTHING, Stage, WEEK, ana, both, calls_of_a_start, plans, play, steps,
};
use crate::accept::{Problem, Stands, Trying};
use crate::build::{Card, Misses, NoCard, OwnerChecks};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use yours_core::access::Role;
use yours_core::formats::Label;
use yours_core::formats::check::SavedCheck;
use yours_core::ids::{BuildHash, Epoch, VersionId};
use yours_core::ports::ledger::OperationLog;
use yours_core::ports::live::ReleaseState;
use yours_core::ports::platform::Points;
use yours_core::serves::{AppVersion, World};
use yours_core::version::{BuiltOn, WishState};
use yours_testkit::build::{epoch, file, main_app, person, school_time, version};
use yours_testkit::fleet::{FleetCall, FleetFault};
use yours_testkit::orders::in_every_order;
use yours_testkit::run;
use yours_testkit::school::School;

fn trying(stands: Result<Stands, Problem>) -> Trying {
    match stands {
        Ok(Stands::Trying(trying)) => *trying,
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_checked_wish_can_be_tried() {
    let stage = Stage::new();
    let checked = stage.checked("steps");
    let asked = stage.model.asked().len();
    let trials = stage.program();
    assert_eq!(run(trials.trying(&ana())), Ok(None));

    let first = trying(run(trials.start(&ana(), &steps())));
    let row = stage.row(&ana());
    let trial = row.stored_trial().unwrap().clone();
    let until = school_time().plus(WEEK);
    assert_eq!((trial.version, trial.until), (steps(), until));
    assert_eq!((first.wish.clone(), first.until), (steps(), until));
    assert_eq!(run(trials.trying(&ana())), Ok(Some(first.clone())));
    stage.is_trying("after the start");

    // Ana sees the change in their trial. Until they say yes, their app is the old one.
    assert_eq!(
        stage.opens(&stage.their_fork(), "/steps"),
        "My steps\nOne\n"
    );
    assert_eq!(stage.opens(&stage.their_fork(), "/"), "my home\n");
    assert_eq!(
        (row.version(), row.epoch()),
        (&AppVersion::Main, Epoch::FIRST)
    );
    assert_eq!(stage.opens(&main_app("release-1"), "/"), "home\n");

    let record = stage.record("steps");
    assert_eq!((record.author, record.parent), (ana(), AppVersion::Main));
    let build = record.build.unwrap();
    assert_eq!(build.release, checked.release);
    assert_eq!(build.change, checked.change);
    assert_eq!(build.files, checked.files);
    let check = SavedCheck::from(checked.check);
    assert_eq!(build.check, check);
    assert_eq!(build.made_by, checked.made_by);
    let on = BuiltOn::Release(checked.release);
    let hash = BuildHash::of(&on, &checked.files, &check);
    assert_eq!(build.hash, hash.unwrap());

    // A second click changes nothing, and nobody pays for a question.
    assert_eq!(trying(run(trials.start(&ana(), &steps()))), first);
    assert_eq!(stage.row(&ana()), row);
    assert_eq!(stage.model.asked().len(), asked);
}

/// No release has changed a label since its check was frozen. The value was counted by another program (Python's `json`
/// and `hashlib`), from what a build had before a label could change. If it is another one, no yes counts any more.
#[test]
fn a_first_build_has_no_new_label_and_the_hash_of_today() {
    let stage = Stage::new();
    trying(run(stage.program().start(&ana(), &steps())));
    let build = stage.record("steps").build.unwrap();
    assert!(build.check.labels().is_empty(), "{:?}", build.check);
    let counted = "92e144f4d8d2a32833ef4ee114f840ace1098f20ba6854a70ead25b277811706";
    assert_eq!(build.hash.0.as_str(), counted);
}

#[test]
fn the_same_files_are_checked_and_tried() {
    let stage = Stage::new();
    let checked = stage.checked("steps");
    trying(run(stage.program().start(&ana(), &steps())));
    let mut expected = stage.files(&main_app("release-1"));
    let changed = checked.files.into_iter();
    expected.extend(changed.map(|(path, hash)| (path.to_string(), hash)));
    assert_eq!(expected.len(), 3);
    assert_eq!(stage.files(&stage.their_fork()), expected);
}

#[test]
fn an_app_that_changed_ends_the_wish() {
    let parent_is_gone =
        |stage: &Stage| run(Points::remove(&*stage.platform, &stage.base)).unwrap();
    for change in [Stage::update, Stage::move_ana, parent_is_gone] {
        let stage = Stage::new();
        let asked = stage.model.asked().len();
        change(&stage);
        let trials = stage.program();
        for click in ["first", "second"] {
            let answer = run(trials.start(&ana(), &steps()));
            assert_eq!(answer, Err(Problem::Changed), "{click}");
            stage.is_ended(WishState::NotBuilt, click);
        }
        assert_eq!(stage.model.asked().len(), asked);
    }
}

/// A trial of the old build can begin right after an update, or after Ana moved. So the app is looked
/// at once more when the trial has begun.
#[test]
fn an_app_that_changes_meanwhile_ends_the_wish() {
    let calls = calls_of_a_start();
    for change in [Stage::update, Stage::move_ana] {
        let mut before_the_trial = 0;
        for (number, name) in calls.iter().enumerate() {
            let stage = Stage::new();
            let has_begun = Arc::new(AtomicBool::new(false));
            let (here, seen) = (stage.clone(), has_begun.clone());
            stage.outside.before(number, move || {
                seen.store(here.row(&ana()).stored_trial().is_some(), Ordering::Relaxed);
                change(&here);
            });
            let answer = run(stage.program().start(&ana(), &steps()));
            // Once the trial has begun, the change itself ends it.
            if !has_begun.load(Ordering::Relaxed) {
                before_the_trial += 1;
                let why = format!("before call {number}, {name}");
                assert_eq!(answer, Err(Problem::Changed), "{why}");
                stage.is_ended(WishState::NotBuilt, &why);
            }
        }
        assert!(before_the_trial > 5, "{before_the_trial} of {calls:?}");
    }
}

#[test]
fn another_build_is_refused() {
    let refuses = |stage: &Stage, why: &str| {
        let row = stage.row(&ana());
        let trials = stage.program();
        for _click in 0..2 {
            let answer = run(trials.start(&ana(), &steps()));
            assert!(
                matches!(answer, Err(Problem::Owner { .. })),
                "{why}: {answer:?}"
            );
            stage.is_ended(WishState::NotBuilt, why);
        }
        assert_eq!(stage.row(&ana()), row, "{why}");
    };
    // The files of the parent are not the ones that the check saw: the change fits and makes other
    // files, or it does not fit any more.
    for content in ["home\nmore\n", "something else\n"] {
        let stage = Stage::new();
        stage.outside.lie_about(file("pages/home.php", content));
        refuses(&stage, content);
        let calls = stage.outside.calls();
        assert!(!calls.contains(&"publish"), "{content}: {calls:?}");
    }
    let stage = Stage::new();
    let fault = FleetFault::CannotStart;
    stage.fleet.faults.next(FleetCall::Publish, fault);
    refuses(&stage, "it does not start");
    assert_eq!(stage.fleet.faults.left(), 0);
}

#[test]
fn one_trial_and_only_their_own() {
    let stage = Stage::with_plans();
    let trials = stage.program();
    let nothing_begins = |who: &str, wish: &VersionId, problem: Problem| {
        let before = (stage.row(&person(who)), stage.left(), stage.record("plans"));
        assert_eq!(run(trials.start(&person(who), wish)), Err(problem));
        let after = (stage.row(&person(who)), stage.left(), stage.record("plans"));
        assert_eq!(after, before);
    };
    nothing_begins("pupil-2", &steps(), Problem::NoSuchWish);
    nothing_begins("pupil-1", &version("nobodys"), Problem::NoSuchWish);

    // The first one is not ready yet. We said that we will go on with it, and then its trial would take
    // the place of the other one.
    let full = FleetFault::Full;
    stage.fleet.faults.next(FleetCall::Publish, full);
    let stuck = run(trials.start(&ana(), &steps()));
    assert!(matches!(stuck, Err(Problem::Later { .. })), "{stuck:?}");
    nothing_begins("pupil-1", &plans(), Problem::OtherTrial);

    let first = trying(run(trials.start(&ana(), &steps())));
    nothing_begins("pupil-1", &plans(), Problem::OtherTrial);
    nothing_begins("pupil-2", &steps(), Problem::NoSuchWish);
    assert_eq!(run(trials.trying(&ana())), Ok(Some(first)));
    assert_eq!(run(trials.trying(&person("pupil-2"))), Ok(None));
}

/// A build takes seconds. Meanwhile Ana clicks on another wish in another tab, and `StartTrial` takes
/// the place of a trial without asking.
#[test]
fn two_wishes_at_once_start_one_trial() {
    in_every_order(|order| {
        let stage = Stage::with_plans();
        let trials = stage.program();
        let (ana, steps, plans) = (ana(), steps(), plans());
        let (one, other) = (trials.start(&ana, &steps), trials.start(&ana, &plans));
        let (first, second) = both(&stage, order, one, other);
        let (told, refused, other) = match first {
            Ok(_) => (first, second, plans),
            Err(_) => (second, first, steps),
        };
        assert!(
            matches!(refused, Err(Problem::OtherTrial | Problem::Later { .. })),
            "{refused:?}"
        );
        assert_eq!(run(trials.trying(&ana)), Ok(Some(trying(told))));
        assert_eq!(stage.row(&ana).last_epoch(), epoch(2));

        // The other wish is still there. It gets its turn when the trial is over.
        stage.clock.pass(WEEK);
        let later = trying(run(trials.start(&ana, &other)));
        assert_eq!(later.wish, other);
    });
}

/// No room, or a slow start, says nothing about the build.
#[test]
fn a_fleet_in_trouble_does_not_end_the_wish() {
    for call in [FleetCall::Workspace, FleetCall::Publish] {
        for fault in [FleetFault::Full, FleetFault::StillStarting] {
            let why = format!("{fault:?} at {call:?}");
            let stage = Stage::new();
            stage.fleet.faults.next(call, fault);
            let trials = stage.program();
            let first = run(trials.start(&ana(), &steps()));
            assert!(
                matches!(first, Err(Problem::Later { .. })),
                "{why}: {first:?}"
            );
            trying(run(trials.start(&ana(), &steps())));
            stage.is_trying(&why);
        }
    }
}

#[test]
fn what_was_not_tested_is_told() {
    let page = |number: u8| format!("NEW pages/more{number}.php\nCONTENT\nmore\nEND\n");
    let more: String = (3..=10).map(page).collect();
    let idea = Idea {
        change: CHANGE.replace("DONE", &format!("{more}DONE")),
        ..Idea::steps()
    };
    let stage = Stage::with(School::invented(), std::slice::from_ref(&idea));
    let checked = stage.build(&idea);
    assert!(!checked.not_noticed.is_empty() && !checked.not_looked_at.is_empty());
    let shown = trying(run(stage.program().start(&ana(), &steps())));
    assert_eq!(shown.says, checked.says);
    assert_eq!(shown.not_noticed, checked.not_noticed);
    assert_eq!(shown.not_looked_at, checked.not_looked_at);
    // Also after a restart.
    assert_eq!(run(stage.program().trying(&ana())), Ok(Some(shown)));
}

/// The person reads the cards that the builder let through, and nothing about the others.
#[test]
fn what_the_ai_decided_is_told() {
    let idea = Idea::steps();
    let stage = Stage::with(School::invented(), std::slice::from_ref(&idea));
    let checked = stage.build(&idea);
    assert_eq!(checked.cards.missing, [NoCard::NotShown(2)]);
    let shown = trying(run(stage.program().start(&ana(), &steps())));
    let says: Vec<_> = shown.cards.iter().map(Card::as_str).collect();
    assert_eq!(says, ["It has One.", "It is a page of its own."]);
    // Also after a restart.
    assert_eq!(run(stage.program().trying(&ana())), Ok(Some(shown)));
}

/// It was written down by a program that knew no cards.
#[test]
fn a_start_without_cards_can_still_be_read() {
    let stage = Stage::new();
    trying(run(stage.program().start(&ana(), &steps())));
    let id = super::super::steps::id(&steps()).unwrap();
    let mut operation = run(stage.ledger.operation(&id)).unwrap().unwrap();
    assert!(
        operation
            .input
            .as_object_mut()
            .unwrap()
            .remove("cards")
            .is_some()
    );
    let asked = super::super::steps::Asked::read(&operation).unwrap();
    assert!(asked.shown(school_time()).cards.is_empty());
}

/// The page before the yes needs it, also after a restart.
#[test]
fn what_the_owners_checks_say_is_told() {
    // The change takes away the only place with this text.
    let gone = "FILE pages/tasks.php\nSEARCH\ntasks\nREPLACE\nlater\nEND\nDONE";
    let idea = Idea {
        change: CHANGE.replace("DONE", gone),
        ..Idea::steps()
    };
    let stage = Stage::with(School::invented(), std::slice::from_ref(&idea));
    stage.owner_follows("tasks");
    stage.build(&idea);
    let misses = Misses::Link(Label::new("tasks").unwrap());
    let role = Role::Teacher;
    let shown = trying(run(stage.program().start(&ana(), &steps())));
    assert_eq!(shown.owner_checks, OwnerChecks::Fails { role, misses });
    assert_eq!(run(stage.program().trying(&ana())), Ok(Some(shown)));
}

#[test]
fn a_start_that_was_cut_off_goes_on() {
    for (number, name) in calls_of_a_start().iter().enumerate() {
        for what in TROUBLE {
            let why = format!("{what:?} at call {number}, {name}");
            let stage = Stage::new();
            stage.outside.trouble(number, what);
            let first = play(stage.program().start(&ana(), &steps()));
            let has_crashed = matches!(what, Trouble::CrashBefore | Trouble::CrashAfter);
            assert_eq!(first.is_none(), has_crashed, "{why}");
            if let Some(Err(problem)) = first {
                assert!(
                    matches!(problem, Problem::Later { .. }),
                    "{why}: {problem:?}"
                );
            }
            let begun = stage.row(&ana());
            // The program starts again, and Ana clicks again.
            let second = run(stage.program().start(&ana(), &steps()));
            assert!(matches!(second, Ok(Stands::Trying(_))), "{why}: {second:?}");
            stage.is_trying(&why);
            // A trial that has begun is the same one afterwards. Ana may have saved something in it.
            if begun.stored_trial().is_some() {
                assert_eq!(stage.row(&ana()), begun, "{why}");
            }
        }
    }
}

#[test]
fn a_start_during_an_update_goes_on_afterwards() {
    let stage = Stage::new();
    let row = stage.row(&ana());
    run(stage.live.close_gate(&World::Live)).unwrap();
    let trials = stage.program();
    assert_eq!(run(trials.start(&ana(), &steps())), Err(Problem::Updating));
    assert_eq!(stage.row(&ana()), row);
    // Nobody updated in the end.
    run(stage.live.open_gate(&World::Live)).unwrap();
    trying(run(trials.start(&ana(), &steps())));
    stage.is_trying("after the gate");
    assert_ne!(stage.left(), NOTHING);
}
