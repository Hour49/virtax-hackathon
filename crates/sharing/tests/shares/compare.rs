//! The owner names wishes, and one is picked.

use crate::outside::Trouble;
use crate::stage::{Going, OWNER, Shows, Stage, hash, ids, one_run, test_worlds};
use std::sync::atomic::Ordering;
use yours_core::ports::guest::DialError;
use yours_core::ports::ledger::Ledger;
use yours_core::ports::live::StoreError;
use yours_core::ports::versions::{CheckError, VisitError};
use yours_core::sharing::Outcome;
use yours_core::version::{Sharing, UpdateState};
use yours_sharing::alike::{Alike, NotNamed};
use yours_sharing::shares::{LONGEST_RUN, Problem};
use yours_testkit::build::{family, person, release, update, version};
use yours_testkit::connections::{ConnectionsCall, ConnectionsFault};
use yours_testkit::fleet::{FleetCall, FleetFault};
use yours_testkit::places::{Hangs, Places};
use yours_testkit::run;

const ALL: [&str; 3] = ["steps", "plan", "list"];

fn same(id: &str) -> Alike {
    Alike::Same { pick: version(id) }
}

#[test]
fn the_picked_wish_becomes_a_candidate_with_its_own_family() {
    let stage = Stage::new();
    let before = ALL.map(|id| stage.row(id));
    let compared = stage.compare(&["plan", "steps", "list"]).unwrap();
    assert_eq!(compared.alike, same("plan"));
    assert_eq!(compared.found.len(), 18);
    assert!(compared.found.values().all(|it| *it == Outcome::Passed));
    assert_eq!(stage.made().len(), 18);

    let wish = stage.wish("plan").unwrap();
    assert_eq!(wish.family, family("plan"));
    let named: Vec<_> = wish.wishes.iter().map(|one| one.version.as_str()).collect();
    assert_eq!(named, ["plan", "steps", "list"]);
    assert_eq!(wish.wishes[1].author, person("pupil-1"));
    assert_eq!(wish.wishes[1].build, hash("steps"));
    assert_eq!((wish.joined.len(), wish.factory), (0, None));
    // Nothing else about the versions has changed: same build, same clean point, same author.
    for (id, before) in ALL.into_iter().zip(before) {
        let mut row = stage.row(id);
        let expected = if id == "plan" {
            Sharing::Candidate
        } else {
            Sharing::Private
        };
        assert_eq!(row.sharing, expected, "{id}");
        row.sharing = Sharing::Private;
        assert_eq!(row, before);
    }
    assert_eq!(test_worlds(&stage.ledger), []);
    let again = run(stage
        .start()
        .shares
        .compared(&ids(&["plan", "steps", "list"])));
    assert_eq!(again.unwrap().unwrap().alike, same("plan"));
}

/// Whoever fails or is silent, the comparison goes on to its end.
#[test]
fn what_a_run_shows() {
    let error = |error: VisitError| Shows::Error(CheckError::Visit(error));
    let why = || "a planned failure".to_owned();
    let cases = [
        (Shows::Passes, Outcome::Passed),
        (Shows::Fails, Outcome::Failed),
        // This version built the field as a list, or its page is one that nobody would see.
        (
            Shows::Error(CheckError::NotTyped { why: why() }),
            Outcome::Failed,
        ),
        (error(VisitError::NotShown { why: why() }), Outcome::Failed),
        (
            Shows::Error(CheckError::BadCheck { why: why() }),
            Outcome::Failed,
        ),
        // This can be our own trouble.
        (Shows::CutOff, Outcome::Unsure),
        (
            error(DialError::NoAnswer { why: why() }.into()),
            Outcome::Unsure,
        ),
        (error(VisitError::NotATest), Outcome::Unsure),
        (
            Shows::Error(CheckError::NotBegun(StoreError::Failed { why: why() })),
            Outcome::Unsure,
        ),
    ];
    for (shows, expected) in cases {
        let stage = Stage::new();
        stage.shows("steps", "plan", &[Shows::Passes, shows.clone()]);
        let compared = stage.compare(&["steps", "plan"]).unwrap();
        let found = compared.found[&one_run("steps", "plan", 2)];
        assert_eq!(found, expected, "{shows:?}");
        assert_eq!(stage.made().len(), 8, "{shows:?}");
        let is_same = expected == Outcome::Passed;
        let pick = version("plan");
        let covers = Alike::Covers { pick };
        assert_eq!(compared.alike, if is_same { same("steps") } else { covers });
        assert_eq!(test_worlds(&stage.ledger), []);
    }
}

/// A world that we don't get says nothing about the version.
#[test]
fn a_run_without_a_world_is_unsure() {
    for fault in [
        FleetFault::Full,
        FleetFault::CannotStart,
        FleetFault::StillStarting,
        FleetFault::Lost,
        FleetFault::LostButDone,
    ] {
        let stage = Stage::new();
        stage.fleet.faults.next(FleetCall::CopyWorld, fault);
        let compared = stage.compare(&["steps", "plan"]).unwrap();
        let first = one_run("steps", "steps", 1);
        assert_eq!(compared.found[&first], Outcome::Unsure, "{fault:?}");
        assert_eq!(compared.found.len(), 8);
        assert_eq!(test_worlds(&stage.ledger), [], "{fault:?}");
    }
}

/// The same, but there is a world, and we don't get to its database.
#[test]
fn a_run_without_a_database_is_unsure() {
    let stage = Stage::new();
    let program = stage.start();
    let faults = &program.connections.faults;
    faults.next(ConnectionsCall::Connect, ConnectionsFault::Fails);
    let wishes = ids(&["steps", "plan"]);
    let compared = run(program.shares.compare(&person(OWNER), &wishes)).unwrap();
    let first = one_run("steps", "steps", 1);
    assert_eq!(compared.found[&first], Outcome::Unsure);
    assert_eq!((compared.found.len(), stage.made().len()), (8, 7));
    assert_eq!(program.connections.count(), 0);
    assert_eq!(test_worlds(&stage.ledger), []);
}

/// The program goes on after a panic or a stop in the middle of a run.
#[test]
fn a_run_that_is_cut_off_leaves_no_database_connected() {
    let stage = Stage::new();
    let program = stage.program(Places::hanging_at("run a check", Hangs::Before), None);
    let (owner, wishes) = (person(OWNER), ids(&["steps", "plan"]));
    let mut going = Going::new(program.shares.compare(&owner, &wishes));
    assert!(going.go_on().is_none() && program.places.is_hanging());
    assert_eq!(program.connections.count(), 1);
    drop(going);
    assert_eq!(run(program.shares.tidy()), Ok(()));
    assert!(stage.wish("steps").is_some());
    assert_eq!(program.connections.count(), 0);
    assert_eq!(test_worlds(&stage.ledger), []);
}

/// Its machine goes anyway, and the next try lets go of the same database before it does anything else.
#[test]
fn a_database_that_nobody_let_go_is_not_forgotten() {
    let stage = Stage::new();
    let program = stage.start();
    let faults = &program.connections.faults;
    for _ in 0..2 {
        faults.next(ConnectionsCall::Disconnect, ConnectionsFault::Fails);
    }
    let wishes = ids(&["steps", "plan"]);
    let compared = run(program.shares.compare(&person(OWNER), &wishes));
    assert!(
        matches!(compared, Err(Problem::Later { .. })),
        "{compared:?}"
    );
    assert_eq!((stage.made().len(), faults.left()), (1, 1));
    assert_eq!(test_worlds(&stage.ledger), []);
    let _ = run(program.shares.tidy());
    assert_eq!((stage.made().len(), faults.left()), (1, 0));
    assert_eq!(run(program.shares.tidy()), Ok(()));
    let compared = run(program.shares.compared(&wishes)).unwrap();
    assert_eq!(compared.unwrap().alike, same("steps"));
    assert_eq!(program.connections.count(), 0);
}

/// A hostile version can answer so slowly that a check never ends.
#[test]
fn a_run_that_takes_too_long_is_unsure() {
    let stage = Stage::new();
    stage.is_slow.store(true, Ordering::Relaxed);
    let before = stage.clock_seconds();
    let compared = stage.compare(&["steps", "plan"]).unwrap();
    let first = one_run("steps", "steps", 1);
    assert_eq!(compared.found[&first], Outcome::Unsure);
    let took = stage.clock_seconds() - before;
    assert!((LONGEST_RUN..LONGEST_RUN + 60).contains(&took), "{took}");
    assert_eq!(test_worlds(&stage.ledger), []);
}

/// The room of the world would be lost. So this waits, and the next `tidy` goes on.
#[test]
fn a_world_that_does_not_go_away_keeps_the_comparison_open() {
    let stage = Stage::new();
    for _ in 0..4 {
        stage.fleet.faults.next(FleetCall::Retire, FleetFault::Lost);
    }
    let compared = stage.compare(&["steps", "plan"]);
    assert!(
        matches!(compared, Err(Problem::Later { .. })),
        "{compared:?}"
    );
    assert!(stage.wish("steps").is_none());
    while stage.fleet.faults.left() > 0 {
        let _ = run(stage.start().shares.tidy());
    }
    let program = stage.repair();
    let compared = run(program.shares.compared(&ids(&["steps", "plan"])));
    assert_eq!(compared.unwrap().unwrap().alike, same("steps"));
}

#[test]
fn only_the_runs_that_can_change_the_answer_are_made_again() {
    let stage = Stage::new();
    stage.shows("steps", "plan", &[Shows::CutOff, Shows::Passes]);
    stage.shows("plan", "steps", &[Shows::Fails, Shows::CutOff]);
    let two = ["steps", "plan"];
    let first = stage.compare(&two).unwrap();
    let again = vec![one_run("steps", "plan", 1)];
    assert_eq!(first.alike, Alike::NotKnown { again });
    assert!(stage.wish("steps").is_none());
    assert_eq!(stage.sharing("steps"), Sharing::Private);

    // Still unsure, and then it passes.
    stage.shows("steps", "plan", &[Shows::CutOff]);
    assert_eq!(stage.compare(&two).unwrap().alike, first.alike);
    let third = stage.compare(&two).unwrap();
    assert_eq!(stage.made().len(), 8 + 1 + 1);
    let pick = version("steps");
    assert_eq!(third.alike, Alike::Covers { pick });
    assert_eq!(third.found.len(), 8);
    assert_eq!(stage.sharing("steps"), Sharing::Candidate);
    let stored = run(stage.start().shares.compared(&ids(&two)));
    assert_eq!(stored, Ok(Some(third)));
}

/// Builds never change, so the answer doesn't either.
#[test]
fn an_answer_is_not_paid_for_twice() {
    let stage = Stage::new();
    stage.shows("steps", "plan", &[Shows::Fails]);
    stage.shows("plan", "steps", &[Shows::Fails]);
    let first = stage.compare(&["steps", "plan"]).unwrap();
    assert_eq!(first.alike, Alike::Different);
    assert_eq!(stage.sharing("steps"), Sharing::Private);
    assert_eq!(stage.compare(&["steps", "plan"]), Ok(first));
    assert_eq!(stage.made().len(), 8);
    // Others are another question.
    assert!(stage.compare(&["list", "plan"]).is_ok());
    assert_eq!(stage.made().len(), 16);

    let picked = Stage::new();
    let first = picked.compare(&ALL).unwrap();
    assert_eq!(picked.compare(&ALL), Ok(first));
    assert_eq!(picked.made().len(), 18);
}

#[test]
fn what_cannot_be_named_starts_nothing() {
    let stage = Stage::new();
    let program = stage.start();
    let compare = |by: &str, wishes: &[&str]| {
        run(program.shares.compare(&person(by), &ids(wishes))).unwrap_err()
    };
    let no_owner = Problem::NotNamed(NotNamed::NotAnOwner);
    assert_eq!(compare("pupil-1", &ALL), no_owner);
    // Who is no owner learns nothing about which wishes there are.
    assert_eq!(compare("pupil-1", &["steps", "strange"]), no_owner);
    assert_eq!(compare(OWNER, &["steps", "strange"]), Problem::NoSuchWish);
    assert_eq!(compare(OWNER, &["steps"]), NotNamed::TooFew.into());
    let too_many = compare(OWNER, &["steps"; 7]);
    assert_eq!(too_many, NotNamed::TooMany.into());
    stage.change("plan", |row| {
        row.build.as_mut().unwrap().release = release("release-0")
    });
    let other = NotNamed::OtherRelease(version("plan"));
    assert_eq!(compare(OWNER, &ALL), other.into());
    assert_eq!(stage.made(), []);
    assert_eq!(run(stage.ledger.shared_wishes()), Ok(vec![]));
}

/// An update builds a shared version again as a private one, until its tests are over. Only the shared wish
/// knows then that the family is on its way already.
#[test]
fn a_family_that_is_shared_already_is_not_named_again() {
    let stage = Stage::waiting();
    stage.change("steps", |row| row.sharing = Sharing::Private);
    let taken = NotNamed::AlreadyOnItsWay(version("steps"));
    assert_eq!(stage.compare(&["list", "steps"]), Err(taken.into()));
}

#[test]
fn nothing_is_compared_during_an_update() {
    let stage = Stage::new();
    for (state, cleared_up, expected) in [
        (UpdateState::Copied, false, Some(Problem::Updating)),
        (UpdateState::Done, false, Some(Problem::Updating)),
        (UpdateState::Stopped, true, None),
    ] {
        let mut update = yours_core::version::UpdateRecord {
            id: update("to-2"),
            from: release("release-1"),
            to: release("release-2"),
            state,
            switch: None,
            versions: [].into(),
            used_before: [].into(),
            why_stopped: None,
            cleared_up,
            lost_switches: 0,
            later_copies: 0,
            without_the_owner: false,
        };
        run(stage.ledger.save_update(&update)).unwrap();
        assert_eq!(stage.compare(&ALL).err(), expected, "{state:?}");
        update.cleared_up = true;
        run(stage.ledger.save_update(&update)).unwrap();
    }
}

/// The runs take minutes. Meanwhile the author can have gone back, or an update has come.
#[test]
fn a_wish_that_changed_during_the_runs_is_not_picked() {
    let stage = Stage::new();
    let program = stage.program(Places::hanging_at("run a check", Hangs::Before), None);
    let named = ids(&["steps", "plan"]);
    let owner = person(OWNER);
    let mut going = Going::new(program.shares.compare(&owner, &named));
    assert!(going.go_on().is_none() && program.places.is_hanging());
    drop(going);
    stage.change("plan", |row| row.cannot_start = true);
    let _ = run(stage.start().shares.tidy());
    let program = stage.repair();
    assert!(stage.wish("steps").is_none());
    assert_eq!(stage.sharing("steps"), Sharing::Private);
    assert_eq!(run(program.shares.compared(&named)), Ok(None));
    // It is over, so the owner can name them again when they are fine.
    stage.change("plan", |row| row.cannot_start = false);
    assert_eq!(
        stage.compare(&["steps", "plan"]).unwrap().alike,
        same("steps")
    );
}

#[test]
fn only_one_comparison_runs_at_a_time() {
    let stage = Stage::new();
    let program = stage.program(Places::hanging_at("run a check", Hangs::Before), None);
    let (owner, first, second) = (
        person(OWNER),
        ids(&["steps", "plan"]),
        ids(&["list", "plan"]),
    );
    let mut going = Going::new(program.shares.compare(&owner, &first));
    assert!(going.go_on().is_none());
    for wishes in [&first, &second] {
        let busy = run(program.shares.compare(&owner, wishes));
        assert_eq!(busy, Err(Problem::Busy));
    }
    assert_eq!(run(program.shares.compared(&first)), Ok(None));
    // It is no trouble for the background work either.
    assert_eq!(run(program.shares.tidy()), Ok(()));
    drop(going);
    // It was cut off, and nobody has gone on with it yet.
    let busy = run(program.shares.compare(&owner, &second));
    assert_eq!(busy, Err(Problem::Busy));
    assert_eq!(run(program.shares.tidy()), Ok(()));
    assert_eq!(
        stage.wish("steps").map(|wish| wish.family),
        Some(family("steps"))
    );
}

#[test]
fn a_second_comparison_waits_also_when_the_first_is_not_written_down_yet() {
    let stage = Stage::new();
    let program = stage.program(Places::hanging_at("add_operation", Hangs::Before), None);
    let (owner, wishes) = (person(OWNER), ids(&["steps", "plan"]));
    let mut going = Going::new(program.shares.compare(&owner, &wishes));
    assert!(going.go_on().is_none() && program.places.is_hanging());
    assert_eq!(
        run(program.shares.compare(&owner, &wishes)),
        Err(Problem::Busy)
    );
    drop(going);
    assert_eq!(
        run(program.shares.compare(&owner, &wishes)).unwrap().alike,
        same("steps")
    );
}

/// A result that is written down is not lost: one run at most is made a second time.
#[test]
fn a_restart_goes_on_with_the_runs_that_are_missing() {
    for place in 1.. {
        let stage = Stage::new();
        let program = stage.program(Places::ending_at(place), None);
        let (owner, wishes) = (person(OWNER), ids(&["steps", "plan"]));
        let _ = Going::new(program.shares.compare(&owner, &wishes)).go_on();
        if program.places.passed() < place {
            break;
        }
        let had_begun = !run_open(&stage).is_empty() || stage.wish("steps").is_some();
        stage.repair();
        let made = stage.made().len();
        assert!(made <= 9, "{place}: {made} runs");
        assert_eq!(stage.wish("steps").is_some(), had_begun, "{place}");
    }
}

fn run_open(stage: &Stage) -> Vec<yours_core::operation::Operation> {
    use yours_core::ports::ledger::OperationLog;
    run(stage.ledger.open_operations()).unwrap()
}

/// Whichever call to the ledger fails, an answer is true, and what was begun ends well.
#[test]
fn a_ledger_that_fails_once_spoils_nothing() {
    for is_done in [false, true] {
        for at in 1.. {
            let stage = Stage::new();
            let program = stage.program(Places::default(), Some(Trouble { at, is_done }));
            let compared = run(program
                .shares
                .compare(&person(OWNER), &ids(&["steps", "plan"])));
            let calls = program.paper.calls.load(Ordering::Relaxed);
            // A run that could not read its version is unsure, so the other one can be picked.
            let picked = compared.ok().and_then(|compared| match compared.alike {
                Alike::Same { pick } | Alike::Covers { pick } => Some(pick),
                Alike::Different | Alike::NotKnown { .. } => None,
            });
            if let Some(pick) = picked {
                assert!(stage.wish(pick.as_str()).is_some(), "{at}, {is_done}");
            }
            stage.repair();
            for id in ["steps", "plan"] {
                let is_picked = stage.sharing(id) != Sharing::Private;
                assert_eq!(stage.wish(id).is_some(), is_picked, "{at}, {is_done}");
            }
            if calls < at {
                break;
            }
        }
    }
}
