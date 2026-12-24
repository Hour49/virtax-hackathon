//! What each open page asks every ten seconds: how a wish stands. Asking changes nothing.

use super::more::cut_off_in_the_trial;
use super::outside::Trouble;
use super::stage::{Stage, WEEK, ana, both, plans, play, steps, tried};
use crate::accept::{Problem, Stands, Trials};
use yours_core::ids::{PersonId, VersionId};
use yours_core::ports::ledger::Ledger;
use yours_core::ports::live::{AccessChange, LiveStore, ReleaseState};
use yours_core::serves::{AppVersion, World};
use yours_core::version::{VersionRecord, WishState};
use yours_testkit::build::{built, person, school_time, version, wish};
use yours_testkit::fleet::{FleetCall, FleetFault};
use yours_testkit::orders::in_every_order;
use yours_testkit::run;

/// None of these changes anything or waits for somebody.
const READS: [&str; 4] = ["access", "operation", "version", "versions"];

/// What the page of this person says about this wish. Afterwards everything is as it was before.
fn page_of(stage: &Stage, who: &PersonId, wish: &VersionId) -> Result<Option<Stands>, Problem> {
    let everything = || {
        let rows = (stage.row(&ana()), stage.others());
        let versions = run(stage.ledger.versions()).unwrap();
        let machines = run(stage.ledger.machines()).unwrap();
        (rows, versions, machines, stage.open(), stage.left())
    };
    let before = everything();
    let calls = stage.outside.calls().len();
    let seen = play(stage.program().look(who, wish));
    assert_eq!(everything(), before);
    let calls = stage.outside.calls().split_off(calls);
    assert!(calls.iter().all(|name| READS.contains(name)), "{calls:?}");
    seen.expect("a look waits for nobody")
}

fn look(stage: &Stage) -> Result<Option<Stands>, Problem> {
    page_of(stage, &ana(), &steps())
}

type Click = fn(&Trials) -> Result<Stands, Problem>;

/// Ana clicks, and then their page says the same as they were told.
fn after(stage: &Stage, click: Click) -> Result<Stands, Problem> {
    let told = click(&stage.program());
    assert_eq!(look(stage), told.clone().map(Some));
    told
}

/// An update ended the trial, and nobody has tidied yet.
fn after_an_update() -> Stage {
    let stage = tried();
    stage.update();
    stage
}

/// Ana says no to `steps`, and its machines can't be removed yet.
fn says_no(stage: &Stage) {
    let fault = FleetFault::Lost;
    stage.fleet.faults.next(FleetCall::Retire, fault);
    let told = run(stage.program().no(&ana(), &steps()));
    assert!(matches!(told, Err(Problem::Later { .. })), "{told:?}");
}

#[test]
fn before_the_trial_a_wish_stands_nowhere() {
    let waits_for_room = Stage::new();
    let full = FleetFault::Full;
    waits_for_room.fleet.faults.next(FleetCall::Publish, full);
    let told = run(waits_for_room.program().start(&ana(), &steps()));
    assert!(matches!(told, Err(Problem::Later { .. })), "{told:?}");
    // In the last one, the row has the trial already. But until the start is done, nobody can answer.
    for (stage, why) in [
        (Stage::new(), "nobody has begun to prepare it"),
        (waits_for_room, "it waits for room"),
        (cut_off_in_the_trial(), "its start is not done"),
    ] {
        assert_eq!(look(&stage), Ok(None), "{why}");
    }
}

#[test]
fn a_page_says_what_the_click_was_told() {
    let start: Click = |trials| run(trials.start(&ana(), &steps()));
    let yes: Click = |trials| run(trials.yes(&ana(), &steps()));
    let no: Click = |trials| run(trials.no(&ana(), &steps()));

    let stage = Stage::new();
    let told = after(&stage, start);
    assert!(matches!(told, Ok(Stands::Trying(_))), "{told:?}");
    assert_eq!(after(&stage, yes), Ok(Stands::Accepted));
    // It stays theirs, also while they use the main app.
    run(stage.program().go_to(&ana(), &AppVersion::Main)).unwrap();
    assert_eq!(look(&stage), Ok(Some(Stands::Accepted)));

    assert_eq!(after(&tried(), no), Ok(Stands::Ended));

    let stage = Stage::new();
    stage.update();
    assert_eq!(after(&stage, start), Err(Problem::Changed));

    let stage = Stage::new();
    let fault = FleetFault::CannotStart;
    stage.fleet.faults.next(FleetCall::Publish, fault);
    let told = after(&stage, start);
    assert!(matches!(told, Err(Problem::Owner { .. })), "{told:?}");
}

/// `tidy` comes once a minute. Until then the row still has the trial.
#[test]
fn a_trial_is_over_as_soon_as_its_time_is_up() {
    let stage = tried();
    stage.clock.pass(WEEK - 1);
    let seen = look(&stage);
    assert!(matches!(seen, Ok(Some(Stands::Trying(_)))), "{seen:?}");
    stage.clock.pass(1);
    assert_eq!(look(&stage), Ok(Some(Stands::Ended)));
    assert!(stage.row(&ana()).stored_trial().is_some());
}

/// Whoever clicked on yes waits for the true answer. A look waits for nobody, so another page can say for a
/// moment that the trial is over.
#[test]
fn a_yes_that_arrives_after_the_end_is_shown_from_then_on() {
    let undisturbed = tried();
    run(undisturbed.program().yes(&ana(), &steps())).unwrap();
    let yes = undisturbed.number_of("change_access");
    let stage = tried();
    stage.is_late_at(yes);
    stage.outside.trouble(yes + 1, Trouble::CrashBefore);
    assert_eq!(play(stage.program().yes(&ana(), &steps())), None);
    stage.clock.pass(WEEK);
    assert_eq!(look(&stage), Ok(Some(Stands::Ended)));
    // It lands when somebody takes the lock.
    run(stage.live.live(&World::Live)).unwrap();
    assert_eq!(look(&stage), Ok(Some(Stands::Accepted)));
}

#[test]
fn the_row_counts_before_the_ledger() {
    let said_yes = tried();
    said_yes.lose_the_record_of_a_yes(Trouble::Lost);
    let went_on = tried();
    went_on.lose_the_record_of_a_yes(Trouble::Lost);
    let next = VersionRecord {
        parent: wish("steps"),
        ..built("plans")
    };
    run(went_on.ledger.save_version(&next)).unwrap();
    let to = AccessChange::MoveTo(wish("plans"));
    let now = school_time();
    run(went_on.live.change_access(&World::Live, &ana(), &to, now)).unwrap();
    let said_no = tried();
    says_no(&said_no);
    let tries_another = Stage::with_plans();
    run(tries_another.program().start(&ana(), &steps())).unwrap();
    says_no(&tries_another);
    run(tries_another.program().start(&ana(), &plans())).unwrap();
    for (stage, stands, why) in [
        (said_yes, Stands::Accepted, "they use it"),
        (went_on, Stands::Accepted, "they use one built on it"),
        (said_no, Stands::Ended, "its machines are still there"),
        (tries_another, Stands::Ended, "the trial is of another wish"),
        (after_an_update(), Stands::Ended, "an update came"),
    ] {
        assert_eq!(stage.record("steps").state, WishState::Trying, "{why}");
        assert_eq!(look(&stage), Ok(Some(stands)), "{why}");
    }
}

#[test]
fn nobody_sees_the_wish_of_somebody_else() {
    for stage in [Stage::new(), tried()] {
        for (who, wish) in [(person("pupil-2"), steps()), (ana(), version("nobodys"))] {
            let seen = page_of(&stage, &who, &wish);
            assert_eq!(seen, Err(Problem::NoSuchWish), "{who} at {wish}");
        }
    }
}

/// An update gives an accepted wish a new version. Nobody tries that one, because its author said yes before.
#[test]
fn a_version_that_an_update_built_again_is_accepted() {
    let stage = tried();
    run(stage.program().yes(&ana(), &steps())).unwrap();
    let new = VersionRecord {
        id: version("steps-2"),
        ..stage.record("steps")
    };
    run(stage.ledger.save_version(&new)).unwrap();
    let seen = page_of(&stage, &ana(), &new.id);
    assert_eq!(seen, Ok(Some(Stands::Accepted)));
}

/// The page starts the trial by itself and goes on asking meanwhile.
#[test]
fn a_look_disturbs_no_start() {
    in_every_order(|order| {
        let stage = Stage::new();
        let trials = stage.program();
        let (ana, steps) = (ana(), steps());
        let (start, look) = (trials.start(&ana, &steps), trials.look(&ana, &steps));
        let (told, seen) = both(&stage, order, start, look);
        assert!(matches!(told, Ok(Stands::Trying(_))), "{told:?}");
        assert!(seen == Ok(None) || seen == told.map(Some), "{seen:?}");
        stage.is_trying("a page asked meanwhile");
    });
}

/// A yes in one tab, and back to the main app. The other tab must not say in between that the trial is over.
#[test]
fn a_look_never_loses_a_yes() {
    in_every_order(|order| {
        let stage = tried();
        let trials = stage.program();
        let (ana, steps) = (ana(), steps());
        let there_and_back = async {
            trials.yes(&ana, &steps).await?;
            trials.go_to(&ana, &AppVersion::Main).await
        };
        let look = trials.look(&ana, &steps);
        let (went, seen) = both(&stage, order, there_and_back, look);
        assert_eq!(went, Ok(()));
        let is_true = matches!(seen, Ok(Some(Stands::Trying(_) | Stands::Accepted)));
        assert!(is_true, "{seen:?}");
        stage.is_kept(WishState::Accepted, "a page asked meanwhile");
    });
}

/// If the row or the ledger gives no answer, the page must not take that for a state.
#[test]
fn trouble_is_never_told_as_a_state() {
    let undisturbed = after_an_update();
    assert_eq!(look(&undisturbed), Ok(Some(Stands::Ended)));
    let calls = undisturbed.outside.calls();
    for (number, name) in calls.iter().enumerate() {
        let stage = after_an_update();
        stage.outside.trouble(number, Trouble::Lost);
        let seen = look(&stage);
        let is_later = matches!(seen, Err(Problem::Later { .. }));
        assert!(is_later, "no answer to call {number}, {name}: {seen:?}");
    }
}
