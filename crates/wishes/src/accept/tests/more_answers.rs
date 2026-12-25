//! What the tests for the acceptance criteria leave open about the answers: updates that come in between,
//! and clicks at a bad moment.

use super::outside::Trouble;
use super::stage::{Idea, Stage, WEEK, ana, both, calls_of_a_start, plans, play, steps, tried};
use crate::accept::{Problem, Stands, Trials};
use std::collections::BTreeMap;
use yours_core::ids::{PersonId, VersionId};
use yours_core::ports::ledger::Ledger;
use yours_core::ports::live::{AccessChange, LiveStore, ReleaseState};
use yours_core::ports::updates::{OpenYeses, YesNotWritten};
use yours_core::serves::{AppVersion, World};
use yours_core::version::{
    OldVersionSafety, OldVersionTest, Sharing, TestedVersion, UpdateRecord, UpdateState,
    VersionRecord, WishState,
};
use yours_testkit::build::{epoch, person, release, school_time, update, version, wish};
use yours_testkit::fleet::{FleetCall, FleetFault};
use yours_testkit::live::{LiveCall, LiveFault};
use yours_testkit::orders::in_every_order;
use yours_testkit::run;
use yours_testkit::school::School;

/// Ana said yes to `steps`. The calls that it took do not count.
fn uses_steps() -> Stage {
    let stage = tried();
    run(stage.program().yes(&ana(), &steps())).unwrap();
    stage.outside.forget();
    stage
}

/// And then they went back to the main app.
fn back_on_the_main_app() -> Stage {
    let stage = uses_steps();
    run(stage.program().go_to(&ana(), &AppVersion::Main)).unwrap();
    stage.outside.forget();
    stage
}

/// `steps` of Ana and `plans` of somebody else have passed their checks.
fn wishes_of_two_people() -> (Stage, PersonId) {
    let theirs = Idea {
        author: "pupil-2",
        ..Idea::plans()
    };
    let stage = Stage::with(School::invented(), &[Idea::steps(), theirs.clone()]);
    stage.build(&Idea::steps());
    stage.build(&theirs);
    (stage, person("pupil-2"))
}

/// The update to `release-2`, when it is this far.
fn the_update(state: UpdateState, cleared_up: bool) -> UpdateRecord {
    UpdateRecord {
        id: update("to-2"),
        from: release("release-1"),
        to: release("release-2"),
        state,
        switch: None,
        versions: BTreeMap::new(),
        used_before: BTreeMap::new(),
        lost_switches: 0,
        later_copies: 0,
        without_the_owner: false,
        why_stopped: None,
        cleared_up,
    }
}

fn is_updating(stage: &Stage, state: UpdateState, cleared_up: bool) {
    run(stage.ledger.save_update(&the_update(state, cleared_up))).unwrap();
}

/// The update has built `steps` again for its release, as `steps-2`. Nobody has said yet if it passed.
fn built_again(stage: &Stage) -> VersionRecord {
    let old = stage.record("steps");
    let mut build = old.build.clone().unwrap();
    build.release = release("release-2");
    let new = VersionRecord {
        id: version("steps-2"),
        build: Some(build),
        ..old
    };
    run(stage.ledger.save_version(&new)).unwrap();
    new
}

/// An update builds a version again with the state of the old one: accepted. So the state says nothing
/// about its tests.
#[test]
fn during_an_update_nobody_opens_a_version_that_was_not_tested() {
    let stage = back_on_the_main_app();
    let trials = stage.program();
    let new = built_again(&stage);
    let is_refused = |to: &str, problem: Problem, why: &str| {
        let row = stage.row(&ana());
        let answer = run(trials.go_to(&ana(), &wish(to)));
        assert_eq!(answer, Err(problem), "{to}, {why}");
        assert_eq!(stage.row(&ana()), row, "{to}, {why}");
    };
    for state in [
        UpdateState::Planned,
        UpdateState::Copied,
        UpdateState::Migrated,
        UpdateState::VersionsTested,
        UpdateState::Ready,
    ] {
        is_updating(&stage, state, false);
        is_refused("steps-2", Problem::Updating, &format!("{state:?}"));
        // The old one works as before.
        assert_eq!(run(trials.go_to(&ana(), &wish("steps"))), Ok(()));
        assert_eq!(run(trials.go_to(&ana(), &AppVersion::Main)), Ok(()));
    }
    is_updating(&stage, UpdateState::Switching, false);
    is_refused("steps-2", Problem::Updating, "switching");
    is_refused("steps", Problem::Updating, "switching");

    // It is for the live release now, and nobody has looked yet if it passed.
    stage.update();
    is_updating(&stage, UpdateState::Done, false);
    is_refused("steps-2", Problem::Updating, "not cleared up");
    is_refused("steps", Problem::Updating, "not cleared up");
    is_updating(&stage, UpdateState::Done, true);
    is_refused("steps", Problem::Changed, "cleared up");
    assert_eq!(run(trials.go_to(&ana(), &wish("steps-2"))), Ok(()));
    assert_eq!(*stage.row(&ana()).version(), wish("steps-2"));
    assert_eq!(run(trials.go_to(&ana(), &AppVersion::Main)), Ok(()));
    let failed = VersionRecord { build: None, ..new };
    run(stage.ledger.save_version(&failed)).unwrap();
    is_refused("steps-2", Problem::Changed, "it failed");
}

/// What failed loses its build, and after that the update is cleared up. Whoever looks at the version first
/// can still find the build, and then no update in its way.
#[test]
fn a_version_that_failed_is_not_opened_while_an_update_is_cleared_up() {
    let not_cleared_up = || {
        let stage = back_on_the_main_app();
        let new = built_again(&stage);
        stage.update();
        is_updating(&stage, UpdateState::Done, false);
        (stage, VersionRecord { build: None, ..new })
    };
    let (undisturbed, _) = not_cleared_up();
    let answer = run(undisturbed.program().go_to(&ana(), &wish("steps-2")));
    assert_eq!(answer, Err(Problem::Updating));
    for (number, name) in undisturbed.outside.calls().iter().enumerate() {
        let why = format!("before call {number}, {name}");
        let (stage, failed) = not_cleared_up();
        let row = stage.row(&ana());
        let here = stage.clone();
        stage.outside.before(number, move || {
            run(here.ledger.save_version(&failed)).unwrap();
            is_updating(&here, UpdateState::Done, true);
        });
        let answer = run(stage.program().go_to(&ana(), &wish("steps-2")));
        let is_no = matches!(answer, Err(Problem::Updating | Problem::Changed));
        assert!(is_no, "{why}: {answer:?}");
        assert_eq!(stage.row(&ana()), row, "{why}");
    }
}

/// It is still theirs, so "there is no such wish" would be wrong.
#[test]
fn a_version_that_an_update_left_behind_has_changed() {
    let stage = back_on_the_main_app();
    let record = VersionRecord {
        cannot_start: true,
        ..stage.record("steps")
    };
    run(stage.ledger.save_version(&record)).unwrap();
    let answer = run(stage.program().go_to(&ana(), &wish("steps")));
    assert_eq!(answer, Err(Problem::Changed));
    assert_eq!(*stage.row(&ana()).version(), AppVersion::Main);
}

/// The update could not build `steps` again, or it could. Then the old one is still there because another
/// version is built on it, and nobody has tested it with the new data.
#[test]
fn an_old_version_is_opened_only_if_the_update_found_it_safe() {
    for safety in [
        Some(OldVersionSafety::Safe),
        Some(OldVersionSafety::Unsafe),
        None,
    ] {
        let stage = back_on_the_main_app();
        stage.update();
        let build = stage.record("steps").build.unwrap().hash;
        let tested = TestedVersion {
            old_version: safety.map(|safety| OldVersionTest { build, safety }),
            ..TestedVersion::default()
        };
        let update = UpdateRecord {
            versions: [(steps(), tested)].into(),
            ..the_update(UpdateState::Done, true)
        };
        run(stage.ledger.save_update(&update)).unwrap();

        let trials = stage.program();
        let row = stage.row(&ana());
        let went = run(trials.go_to(&ana(), &wish("steps")));
        if safety != Some(OldVersionSafety::Safe) {
            assert_eq!(went, Err(Problem::Changed), "{safety:?}");
            assert_eq!(stage.row(&ana()), row, "{safety:?}");
            continue;
        }
        assert_eq!(went, Ok(()));
        assert_eq!(stage.opens(&stage.their_fork(), "/"), "my home\n");
        // Whoever leaves it can come back.
        assert_eq!(run(trials.go_to(&ana(), &AppVersion::Main)), Ok(()));
        assert_eq!(run(trials.go_to(&ana(), &wish("steps"))), Ok(()));
        assert_eq!(*stage.row(&ana()).version(), wish("steps"));
    }
}

/// An update copies the state of the old version, and the ledger does not know of the yes yet. So the new
/// one says `Trying`, and it has no start that could end.
#[test]
fn a_version_that_was_copied_before_the_yes_gets_it_too() {
    let stage = tried();
    stage.lose_the_record_of_a_yes(Trouble::Lost);
    let new = built_again(&stage);
    assert_eq!(new.state, WishState::Trying);
    // The update asks for every open yes, and that helps only the version in use.
    run(stage.program().write_down()).unwrap();
    stage.update();
    let to = AccessChange::MoveTo(wish("steps-2"));
    let now = school_time();
    run(stage.live.change_access(&World::Live, &ana(), &to, now)).unwrap();
    assert_eq!(run(stage.program().tidy()), Ok(()));
    for id in ["steps", "steps-2"] {
        assert_eq!(stage.record(id).state, WishState::Accepted, "{id}");
    }
}

/// `control` runs each of these in a task of its own, or a closed page would stop it in the middle.
#[test]
fn every_call_can_move_to_a_task() {
    fn can_move(_: &impl Send) {}
    let trials = Stage::new().program();
    let (ana, steps, main) = (ana(), steps(), AppVersion::Main);
    can_move(&trials.start(&ana, &steps));
    can_move(&trials.trying(&ana));
    can_move(&trials.look(&ana, &steps));
    can_move(&trials.yes(&ana, &steps));
    can_move(&trials.no(&ana, &steps));
    can_move(&trials.go_to(&ana, &main));
    can_move(&trials.tidy());
}

/// Its name, how it begins, and what the person or the clock does.
type Click = (
    &'static str,
    fn() -> Stage,
    fn(&Trials) -> Result<(), Problem>,
);

/// What Ana can say. Each of these is one change of their row.
const ANSWERS: [Click; 4] = [
    ("yes", tried, |trials| {
        run(trials.yes(&ana(), &steps())).map(drop)
    }),
    ("no", tried, |trials| {
        run(trials.no(&ana(), &steps())).map(drop)
    }),
    ("back in a trial", tried, |trials| {
        run(trials.go_to(&ana(), &AppVersion::Main))
    }),
    ("back after a yes", uses_steps, |trials| {
        run(trials.go_to(&ana(), &AppVersion::Main))
    }),
];

/// Nothing is stored then, and nobody goes on with it. So their page has to tell them to send it again.
#[test]
fn an_answer_that_the_database_did_not_take_is_sent_again_by_the_person() {
    for (what, new, click) in ANSWERS {
        let stage = new();
        let row = stage.row(&ana());
        let fails = LiveFault::Fails;
        stage.live.faults.next(LiveCall::ChangeAccess, fails);
        let trials = stage.program();
        let told = click(&trials).unwrap_err().to_string();
        let asks = told.ends_with("Please try again in a minute.");
        assert!(asks, "{what}: {told}");
        assert_eq!(run(trials.tidy()), Ok(()), "{what}");
        assert_eq!(stage.row(&ana()), row, "{what}");
        assert_eq!(click(&trials), Ok(()), "{what}");
        assert_ne!(stage.row(&ana()), row, "{what}");
    }
}

/// A copy for an update closes the gate for up to 5 seconds, at any moment of a click. Nothing is stored
/// then, and the same click works afterwards.
#[test]
fn a_gate_that_closes_in_the_middle_is_no_failure() {
    let at_the_end = || {
        let stage = tried();
        stage.clock.pass(WEEK);
        stage
    };
    let others: [Click; 2] = [
        ("start", Stage::new, |trials| {
            run(trials.start(&ana(), &steps())).map(drop)
        }),
        ("the end", at_the_end, |trials| run(trials.tidy())),
    ];
    for (what, new, click) in ANSWERS.into_iter().chain(others) {
        let ends = |stage: &Stage| {
            let row = stage.row(&ana());
            let trial = row.stored_trial().is_some();
            let state = stage.record("steps").state;
            (row.version().clone(), trial, state, stage.open().len())
        };
        let undisturbed = new();
        assert_eq!(click(&undisturbed.program()), Ok(()), "{what}");
        for (number, name) in undisturbed.outside.calls().iter().enumerate() {
            let why = format!("{what}, before call {number}, {name}");
            let stage = new();
            let live = stage.live.clone();
            let closes = move || run(live.close_gate(&World::Live)).unwrap();
            stage.outside.before(number, closes);
            let answer = click(&stage.program());
            let is_fine = matches!(answer, Ok(()) | Err(Problem::Updating));
            assert!(is_fine, "{why}: {answer:?}");
            run(stage.live.open_gate(&World::Live)).unwrap();
            assert_eq!(click(&stage.program()), Ok(()), "{why}");
            assert_eq!(ends(&stage), ends(&undisturbed), "{why}");
        }
    }
}

/// Everybody waits when an update asks for this. So it reads the rows and writes into the ledger, and
/// nothing else.
#[test]
fn an_update_gets_every_open_yes_written_down() {
    let (stage, other) = wishes_of_two_people();
    let trials = stage.program();
    let says_yes = |who: &PersonId| {
        let epoch = epoch(2);
        let copy_records = None;
        let yes = AccessChange::Accept {
            epoch,
            copy_records,
        };
        let now = school_time();
        run(stage.live.change_access(&World::Live, who, &yes, now)).unwrap();
    };
    for (who, wish) in [(ana(), steps()), (other, plans())] {
        run(trials.start(&who, &wish)).unwrap();
        says_yes(&who);
    }
    run(stage.live.close_gate(&World::Live)).unwrap();
    let is_written = || {
        let states = ["steps", "plans"].map(|id| stage.record(id).state);
        let states = states.into_iter();
        states.filter(|state| *state == WishState::Accepted).count()
    };

    // `everyone`, then a look and a save for each. An update can come again after the first kind of error.
    stage.outside.forget();
    stage.outside.trouble(0, Trouble::Lost);
    let told = run(trials.write_down());
    assert!(matches!(told, Err(YesNotWritten::NotRead(_))), "{told:?}");
    assert_eq!(is_written(), 0);
    stage.outside.forget();
    stage.outside.trouble(2, Trouble::Lost);
    let told = run(trials.write_down());
    let is_told = matches!(told, Err(YesNotWritten::NotStored { .. }));
    assert!(
        is_told,
        "without an error, the update would go on: {told:?}"
    );
    assert_eq!(is_written(), 1);
    assert_eq!(run(trials.write_down()), Ok(()));
    assert_eq!(is_written(), 2);
    let calls = stage.outside.calls();
    let is_quick = |name: &&str| ["everyone", "version", "replace_version"].contains(name);
    assert!(calls.iter().all(is_quick), "{calls:?}");
    // Once more changes nothing.
    stage.outside.forget();
    assert_eq!(run(trials.write_down()), Ok(()));
    assert_eq!(stage.outside.saved(), []);
}

/// The start of somebody else is still open, and each call to their machine can take half a minute.
/// `control` lets nobody in before every yes is written down.
#[test]
fn a_yes_is_written_down_before_any_machine_is_asked() {
    let a_yes_and_a_start = || {
        let (stage, other) = wishes_of_two_people();
        run(stage.program().start(&ana(), &steps())).unwrap();
        let full = FleetFault::Full;
        stage.fleet.faults.next(FleetCall::Publish, full);
        run(stage.program().start(&other, &plans())).unwrap_err();
        stage.outside.forget();
        stage.lose_the_record_of_a_yes(Trouble::Lost);
        stage.outside.forget();
        stage
    };
    let undisturbed = a_yes_and_a_start();
    assert_eq!(run(undisturbed.program().tidy()), Ok(()));
    let calls = undisturbed.outside.calls();
    let first = |name: &str| calls.iter().position(|one| *one == name).unwrap();
    for slow in ["workspace", "read_all", "retire", "publish"] {
        let stage = a_yes_and_a_start();
        // It never answers.
        let hangs = Trouble::CrashBefore;
        stage.outside.trouble(first(slow), hangs);
        assert_eq!(play(stage.program().tidy()), None, "{slow}");
        assert_eq!(stage.record("steps").state, WishState::Accepted, "{slow}");
    }

    // Also if nobody can say how the gate stands.
    let stage = a_yes_and_a_start();
    let fails = LiveFault::Fails;
    stage.live.faults.next(LiveCall::Gate, fails);
    let told = run(stage.program().tidy());
    assert!(matches!(told, Err(Problem::Later { .. })), "{told:?}");
    assert_eq!(stage.record("steps").state, WishState::Accepted);

    // While the gate is closed, an error still says that the ledger did not take it.
    let stage = a_yes_and_a_start();
    run(stage.live.close_gate(&World::Live)).unwrap();
    let save = first("replace_version");
    stage.outside.trouble(save, Trouble::Lost);
    let told = run(stage.program().tidy());
    assert!(matches!(told, Err(Problem::Later { .. })), "{told:?}");
    assert_eq!(run(stage.program().tidy()), Ok(()));
    assert_eq!(stage.record("steps").state, WishState::Accepted);
}

/// In two tabs. The first one counts: a yes that the database has taken is never lost.
#[test]
fn going_back_at_the_same_moment_hides_no_yes() {
    in_every_order(|order| {
        let stage = tried();
        let trials = stage.program();
        let (ana, steps) = (ana(), steps());
        let (yes, back) = (
            trials.yes(&ana, &steps),
            trials.go_to(&ana, &AppVersion::Main),
        );
        let (told, went) = both(&stage, order, yes, back);
        assert_eq!(went, Ok(()));
        assert_eq!(run(trials.tidy()), Ok(()));
        let row = stage.row(&ana);
        assert_eq!(*row.version(), AppVersion::Main);
        // The trial had epoch 2, and only a yes gives another one before they go back.
        if row.last_epoch() > epoch(2) {
            assert_eq!(told, Ok(Stands::Accepted));
            stage.is_kept(WishState::Accepted, "the yes came first");
        } else {
            assert_eq!(told, Ok(Stands::Ended));
            stage.is_ended(WishState::Refused, "going back came first");
        }
    });
}

/// The commit of the yes is still on its way when the program ends. Then Ana goes back.
#[test]
fn going_back_waits_for_a_yes_that_is_late() {
    let undisturbed = tried();
    run(undisturbed.program().yes(&ana(), &steps())).unwrap();
    let yes = undisturbed.number_of("change_access");
    let stage = tried();
    stage.is_late_at(yes);
    stage.outside.trouble(yes + 1, Trouble::CrashBefore);
    assert_eq!(play(stage.program().yes(&ana(), &steps())), None);
    stage.outside.forget();
    let trials = stage.program();
    assert_eq!(run(trials.go_to(&ana(), &AppVersion::Main)), Ok(()));
    assert_eq!(run(trials.tidy()), Ok(()));
    assert_eq!(*stage.row(&ana()).version(), AppVersion::Main);
    stage.is_kept(WishState::Accepted, "a late yes");
}

/// A new epoch would mean a new fork, and a refusal for each page that they have open.
#[test]
fn a_second_click_on_going_back_changes_nothing() {
    let stage = back_on_the_main_app();
    let trials = stage.program();
    for to in [AppVersion::Main, wish("steps")] {
        assert_eq!(run(trials.go_to(&ana(), &to)), Ok(()));
        let row = stage.row(&ana());
        assert_eq!(run(trials.go_to(&ana(), &to)), Ok(()));
        assert_eq!(stage.row(&ana()), row, "{to}");
    }
}

/// An old page still asks about a wish that Ana took back.
#[test]
fn a_wish_that_was_taken_back_stays_accepted() {
    let stage = back_on_the_main_app();
    let row = stage.row(&ana());
    let trials = stage.program();
    for answer in [
        run(trials.yes(&ana(), &steps())),
        run(trials.no(&ana(), &steps())),
        run(trials.start(&ana(), &steps())),
    ] {
        assert_eq!(answer, Ok(Stands::Accepted));
        assert_eq!(stage.row(&ana()), row);
        stage.is_kept(WishState::Accepted, "after an old page");
    }
}

/// It has already taken them to where they belong, for example to the version that it built again.
#[test]
fn an_update_right_after_the_move_has_the_last_word() {
    let undisturbed = back_on_the_main_app();
    run(undisturbed.program().go_to(&ana(), &wish("steps"))).unwrap();
    let after_the_move = undisturbed.number_of("change_access") + 1;
    let calls = undisturbed.outside.calls();
    assert!(calls.len() > after_the_move);
    for (number, name) in calls.iter().enumerate().skip(after_the_move) {
        let why = format!("before call {number}, {name}");
        let stage = back_on_the_main_app();
        let here = stage.clone();
        stage.outside.before(number, move || {
            here.update();
            here.move_ana();
        });
        let answer = run(stage.program().go_to(&ana(), &wish("steps")));
        assert_eq!(answer, Ok(()), "{why}");
        assert_eq!(*stage.row(&ana()).version(), wish("another"), "{why}");
    }
}

/// If nobody can say whether an update came in between, they go back to the main app.
#[test]
fn trouble_after_the_move_leaves_nobody_on_the_version() {
    let undisturbed = back_on_the_main_app();
    run(undisturbed.program().go_to(&ana(), &wish("steps"))).unwrap();
    let the_move = undisturbed.number_of("change_access");
    let calls = undisturbed.outside.calls();
    assert!(calls.len() > the_move + 1);
    for (number, name) in calls.iter().enumerate().skip(the_move + 1) {
        let why = format!("no answer to call {number}, {name}");
        let stage = back_on_the_main_app();
        stage.outside.trouble(number, Trouble::Lost);
        let trials = stage.program();
        let answer = run(trials.go_to(&ana(), &wish("steps")));
        assert!(
            matches!(answer, Err(Problem::Later { .. })),
            "{why}: {answer:?}"
        );
        assert_eq!(*stage.row(&ana()).version(), AppVersion::Main, "{why}");
        assert_eq!(run(trials.go_to(&ana(), &wish("steps"))), Ok(()), "{why}");
    }
}

/// Until there is room, `tidy` tries again every minute. Meanwhile the wishes of all others go on.
#[test]
fn a_start_that_waits_for_room_holds_up_nobody() {
    let no_room = |stage: &Stage| {
        let full = FleetFault::Full;
        stage.fleet.faults.next(FleetCall::Publish, full);
    };
    let waits = |stage: &Stage, who: &PersonId, wish: &VersionId| {
        no_room(stage);
        let told = run(stage.program().start(who, wish));
        assert!(matches!(told, Err(Problem::Later { .. })), "{told:?}");
    };
    let tidies = |stage: &Stage| {
        no_room(stage);
        let told = run(stage.program().tidy());
        assert!(matches!(told, Err(Problem::Later { .. })), "{told:?}");
    };
    let is_trying = |stage: &Stage, who: &PersonId| stage.row(who).stored_trial().is_some();

    // Another start: there is room for one of them.
    let (stage, other) = wishes_of_two_people();
    waits(&stage, &ana(), &steps());
    waits(&stage, &other, &plans());
    tidies(&stage);
    assert_ne!(is_trying(&stage, &ana()), is_trying(&stage, &other));

    // A trial whose time is up.
    let (stage, other) = wishes_of_two_people();
    run(stage.program().start(&ana(), &steps())).unwrap();
    waits(&stage, &other, &plans());
    stage.clock.pass(WEEK);
    tidies(&stage);
    assert!(!is_trying(&stage, &ana()));
}

/// Nobody can say any more what the second wish is built on. If it waited, Ana could try no other one.
#[test]
fn a_wish_on_a_version_that_lost_its_build_has_changed() {
    let second = Idea {
        parent: wish("steps"),
        ..Idea::plans()
    };
    let stage = Stage::with(School::invented(), &[Idea::steps(), second.clone()]);
    stage.build(&Idea::steps());
    let trials = stage.program();
    run(trials.start(&ana(), &steps())).unwrap();
    run(trials.yes(&ana(), &steps())).unwrap();
    stage.build(&second);
    let lost = VersionRecord {
        build: None,
        ..stage.record("steps")
    };
    run(stage.ledger.save_version(&lost)).unwrap();
    let answer = run(trials.start(&ana(), &plans()));
    assert_eq!(answer, Err(Problem::Changed));
    assert_eq!(stage.record("plans").state, WishState::NotBuilt);
}

/// Before each of the first two tries to write this record, somebody else changes something else in it.
fn others_change_it_twice(stage: &Stage, first: usize) {
    let changes: [fn(&mut VersionRecord); 2] = [
        |row| row.sharing = Sharing::OwnerRefused,
        |row| row.cannot_start = true,
    ];
    // Between two tries it is read again.
    for (number, change) in [first, first + 2].into_iter().zip(changes) {
        let ledger = stage.ledger.clone();
        stage.outside.before(number, move || {
            let mut row = run(ledger.version(&steps())).unwrap().unwrap();
            change(&mut row);
            run(ledger.save_version(&row)).unwrap();
        });
    }
}

fn nothing_is_lost(stage: &Stage, state: WishState) {
    let row = stage.record("steps");
    let says = (row.state, row.sharing, row.cannot_start);
    assert_eq!(says, (state, Sharing::OwnerRefused, true));
}

#[test]
fn two_changes_in_a_row_are_not_lost_when_a_trial_begins_or_ends() {
    // The wish becomes a version that can be tried.
    let first = calls_of_a_start();
    let first = first.iter().position(|one| *one == "replace_version");
    let stage = Stage::new();
    others_change_it_twice(&stage, first.unwrap());
    run(stage.program().start(&ana(), &steps())).unwrap();
    nothing_is_lost(&stage, WishState::Trying);
    assert!(stage.record("steps").build.is_some());

    for (is_yes, state) in [(true, WishState::Accepted), (false, WishState::Refused)] {
        let answer = |stage: &Stage| {
            let trials = stage.program();
            match is_yes {
                true => run(trials.yes(&ana(), &steps())),
                false => run(trials.no(&ana(), &steps())),
            }
        };
        let undisturbed = tried();
        answer(&undisturbed).unwrap();
        let stage = tried();
        others_change_it_twice(&stage, undisturbed.number_of("replace_version"));
        answer(&stage).unwrap();
        nothing_is_lost(&stage, state);
    }

    // The yes that the update asks for.
    let with_an_open_yes = || {
        let stage = tried();
        stage.lose_the_record_of_a_yes(Trouble::Lost);
        stage.outside.forget();
        stage
    };
    let undisturbed = with_an_open_yes();
    run(undisturbed.program().write_down()).unwrap();
    let stage = with_an_open_yes();
    others_change_it_twice(&stage, undisturbed.number_of("replace_version"));
    run(stage.program().write_down()).unwrap();
    nothing_is_lost(&stage, WishState::Accepted);
}

/// Whoever ends a wish has read its record before the yes was written.
#[test]
fn an_end_never_takes_the_place_of_a_yes() {
    let undisturbed = tried();
    run(undisturbed.program().no(&ana(), &steps())).unwrap();
    let stage = tried();
    let ledger = stage.ledger.clone();
    let says_yes = move || {
        let mut row = run(ledger.version(&steps())).unwrap().unwrap();
        row.state = WishState::Accepted;
        run(ledger.save_version(&row)).unwrap();
    };
    stage
        .outside
        .before(undisturbed.number_of("replace_version"), says_yes);
    let told = run(stage.program().no(&ana(), &steps()));
    assert!(matches!(told, Err(Problem::Later { .. })), "{told:?}");
    assert_eq!(stage.record("steps").state, WishState::Accepted);
}
