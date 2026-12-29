//! What the trials of own wishes have to know about shared versions (spec 06, "Joining"). `steps` of Ana is
//! shared, and Ben joins it. Trying a shared version is not their job: that is `Joins` in `crates/sharing`.

use super::outside::Trouble;
use super::stage::{FAMILY, Idea, Stage, WEEK, ana, calls_of_a_start, steps};
use crate::accept::{Problem, Stands};
use std::collections::BTreeSet;
use yours_core::access::Role;
use yours_core::ids::PersonId;
use yours_core::ports::ledger::Ledger;
use yours_core::ports::live::{AccessChange, LiveStore};
use yours_core::ports::updates::OpenYeses;
use yours_core::serves::{AppVersion, World};
use yours_core::sharing::{NamedWish, Open, OwnersNo, SharedWish};
use yours_core::version::WishState;
use yours_testkit::build::{family, person, school_time, version, wish};
use yours_testkit::fleet::private;
use yours_testkit::live::{LiveCall, LiveFault};
use yours_testkit::run;
use yours_testkit::school::School;

fn ben() -> PersonId {
    person("pupil-2")
}

/// Ana uses `steps`, and the ledger has it as a shared wish that Ben's was named with.
fn is_shared(stage: &Stage) {
    let trials = stage.program();
    run(trials.start(&ana(), &steps())).unwrap();
    assert_eq!(run(trials.yes(&ana(), &steps())), Ok(Stands::Accepted));
    let build = stage.record("steps").build.unwrap().hash;
    let named = |id: &str, of: &str, author: PersonId| NamedWish {
        version: version(id),
        family: family(of),
        build: build.clone(),
        author,
    };
    let shared = SharedWish {
        family: family(FAMILY),
        wishes: vec![named("steps", FAMILY, ana()), named("bens", "bens", ben())],
        joined: BTreeSet::new(),
        factory: None,
        open: None,
    };
    run(stage.ledger.add_shared_wish(&shared)).unwrap();
    stage.outside.forget();
}

fn shared() -> Stage {
    let stage = Stage::new();
    is_shared(&stage);
    stage
}

/// Past `Joins`. The ledger has not heard of it.
fn uses(stage: &Stage, who: &PersonId, to: AppVersion) {
    let change = AccessChange::MoveTo(to);
    let now = school_time();
    run(stage.live.change_access(&World::Live, who, &change, now)).unwrap();
}

fn gets_the_role(stage: &Stage, who: &PersonId, role: Role) {
    let change = |school: &mut School| {
        let mut people = school.people.iter_mut();
        people.find(|one| one.id == *who).unwrap().role = role;
    };
    stage.live.change_school(&World::Live, change).unwrap();
}

fn has_joined(stage: &Stage, who: &PersonId) -> bool {
    let shared = run(stage.ledger.shared_wish(&family(FAMILY))).unwrap();
    shared.unwrap().joined.contains(who)
}

/// Before an update hides the row, and in the background.
#[test]
fn whoever_uses_a_shared_version_is_written_down() {
    let stage = shared();
    uses(&stage, &ben(), wish("steps"));
    assert_eq!(run(stage.program().write_down()), Ok(()));
    assert!(has_joined(&stage, &ben()));
    assert!(!has_joined(&stage, &person("pupil-3")), "she never came");

    let stage = shared();
    uses(&stage, &ben(), wish("steps"));
    assert_eq!(run(stage.program().tidy()), Ok(()));
    assert!(has_joined(&stage, &ben()));
    // It is written once, and not with every call.
    stage.outside.forget();
    assert_eq!(run(stage.program().tidy()), Ok(()));
    let calls = stage.outside.calls();
    assert!(!calls.contains(&"add_joined"), "{calls:?}");
}

/// The ledger fails, or doesn't answer. Then an update must not go on, because it could hide the yes.
#[test]
fn a_yes_that_cannot_be_written_down_is_an_error() {
    let number = {
        let stage = shared();
        uses(&stage, &ben(), wish("steps"));
        run(stage.program().write_down()).unwrap();
        stage.number_of("add_joined")
    };
    let stage = shared();
    uses(&stage, &ben(), wish("steps"));
    stage.outside.trouble(number, Trouble::Lost);
    run(stage.program().write_down()).unwrap_err();
    assert_eq!(run(stage.program().write_down()), Ok(()));
    assert!(has_joined(&stage, &ben()));
}

/// Once he is on another version, nobody could know it any more.
#[test]
fn whoever_joined_can_go_and_come_back() {
    let stage = shared();
    let trials = stage.program();
    // His wish was only named. He has never said yes to this one.
    let there = wish("steps");
    assert_eq!(run(trials.go_to(&ben(), &there)), Err(Problem::NoSuchWish));
    uses(&stage, &ben(), there.clone());
    assert_eq!(run(trials.go_to(&ben(), &AppVersion::Main)), Ok(()));
    assert_eq!(*stage.row(&ben()).version(), AppVersion::Main);
    assert!(has_joined(&stage, &ben()), "nobody wrote it down before");
    assert_eq!(run(trials.go_to(&ben(), &there)), Ok(()));
    assert_eq!(*stage.row(&ben()).version(), there);
    // Nobody else may.
    let cleo = person("pupil-3");
    assert_eq!(run(trials.go_to(&cleo, &there)), Err(Problem::NoSuchWish));

    // An update brings another release. It alone can carry the version over.
    stage.update();
    assert_eq!(run(trials.go_to(&ben(), &there)), Err(Problem::Changed));
}

/// **Going back is a way into somebody else's version too** (spec 13, rule 1). They joined with Ana's role and have another
/// one now, or Ana has. A pupil's version is never for a teacher.
#[test]
fn whoever_has_another_role_now_cannot_go_back() {
    for changes in [ben(), ana()] {
        let stage = shared();
        let (trials, there) = (stage.program(), wish("steps"));
        uses(&stage, &ben(), there.clone());
        assert_eq!(run(trials.go_to(&ben(), &AppVersion::Main)), Ok(()));
        gets_the_role(&stage, &changes, Role::Teacher);
        assert_eq!(
            run(trials.go_to(&ben(), &there)),
            Err(Problem::NoSuchWish),
            "{changes}"
        );
        assert_eq!(*stage.row(&ben()).version(), AppVersion::Main);
        gets_the_role(&stage, &changes, Role::Pupil);
        assert_eq!(run(trials.go_to(&ben(), &there)), Ok(()));
        // Ana goes back to her own wish, whatever she is now.
        gets_the_role(&stage, &ana(), Role::Teacher);
        assert_eq!(run(trials.go_to(&ana(), &AppVersion::Main)), Ok(()));
        assert_eq!(run(trials.go_to(&ana(), &there)), Ok(()));
    }
}

/// Without an answer about the role nobody goes back, and nobody is moved.
#[test]
fn a_role_that_cannot_be_read_is_no_way_back() {
    let stage = shared();
    let (trials, there) = (stage.program(), wish("steps"));
    uses(&stage, &ben(), there.clone());
    assert_eq!(run(trials.go_to(&ben(), &AppVersion::Main)), Ok(()));
    stage.live.faults.next(LiveCall::Role, LiveFault::Fails);
    let answer = run(trials.go_to(&ben(), &there));
    assert!(matches!(answer, Err(Problem::Later { .. })), "{answer:?}");
    assert_eq!(*stage.row(&ben()).version(), AppVersion::Main);
}

/// An owner has taken it back for ever. Its author can still go there.
#[test]
fn nobody_goes_back_to_what_an_owner_has_taken_back() {
    let stage = shared();
    let (trials, there) = (stage.program(), wish("steps"));
    uses(&stage, &ben(), there.clone());
    assert_eq!(run(trials.go_to(&ben(), &AppVersion::Main)), Ok(()));
    let open = Open {
        offered: Some(school_time()),
        approved: None,
        taken_back: Some(OwnersNo {
            by: person("teacher-1"),
            at: school_time(),
        }),
    };
    run(stage.ledger.change_open(&family(FAMILY), None, &open)).unwrap();
    assert_eq!(run(trials.go_to(&ben(), &there)), Err(Problem::NoSuchWish));
    assert_eq!(run(trials.go_to(&ana(), &AppVersion::Main)), Ok(()));
    assert_eq!(run(trials.go_to(&ana(), &there)), Ok(()));
}

/// His own change on top. It is built, tried and accepted like any other wish, and nobody else sees it.
#[test]
fn a_wish_on_top_of_a_shared_version_is_a_personal_layer() {
    let layer = Idea {
        author: "pupil-2",
        parent: wish("steps"),
        ..Idea::plans()
    };
    let ideas = [Idea::steps(), layer.clone()];
    let stage = Stage::with(School::invented(), &ideas);
    stage.build(&Idea::steps());
    is_shared(&stage);
    uses(&stage, &ben(), wish("steps"));
    stage.build(&layer);
    let (trials, plans) = (stage.program(), version("plans"));
    run(trials.start(&ben(), &plans)).unwrap();
    assert_eq!(run(trials.yes(&ben(), &plans)), Ok(Stands::Accepted));

    let fork = private(&plans, &ben(), stage.row(&ben()).epoch());
    assert_eq!(stage.opens(&fork, "/plans"), "My plans\nOne\n");
    assert_eq!(stage.opens(&fork, "/steps"), "My steps\nOne\n");
    assert_eq!(*stage.row(&ana()).version(), wish("steps"));
    let anas = stage.files(&private(&steps(), &ana(), stage.row(&ana()).epoch()));
    assert!(!anas.contains_key("pages/plans.php"), "{anas:?}");
    // The row names only the layer. That he said yes to what is below it must not get lost.
    assert_eq!(run(trials.write_down()), Ok(()));
    assert!(has_joined(&stage, &ben()));
    assert_eq!(run(trials.go_to(&ben(), &wish("steps"))), Ok(()));
}

/// Preparing a wish takes seconds. Meanwhile Ana begins to try a shared version in another tab. That trial
/// goes on, and the wish gets its turn when it is over.
#[test]
fn a_wish_waits_for_the_trial_of_a_shared_version() {
    let calls = calls_of_a_start();
    let begins = calls.iter().position(|name| *name == "change_access");
    for (number, name) in calls.iter().enumerate().take(begins.unwrap() + 1) {
        let why = format!("before call {number}, {name}");
        let stage = Stage::new();
        let there = stage.clone();
        stage.outside.before(number, move || {
            let start = AccessChange::StartTrial {
                version: version("shared"),
                until: school_time().plus(WEEK),
                copies: None,
            };
            let (ana, now) = (ana(), school_time());
            let row = there.live.change_access(&World::Live, &ana, &start, now);
            run(row).unwrap();
        });
        let trials = stage.program();
        let answer = run(trials.start(&ana(), &steps()));
        assert_eq!(answer, Err(Problem::OtherTrial), "{why}");
        let trial = stage.row(&ana()).stored_trial().cloned().unwrap();
        assert_eq!(trial.version, version("shared"), "{why}");
        let build = stage.record("steps").state;
        let is_waiting = matches!(build, WishState::Checking | WishState::Trying);
        assert!(is_waiting, "{why}: {build:?}");

        let end = AccessChange::EndTrial { epoch: trial.epoch };
        let now = school_time();
        run(stage.live.change_access(&World::Live, &ana(), &end, now)).unwrap();
        run(trials.start(&ana(), &steps())).unwrap();
        stage.is_trying(&why);
    }
}
