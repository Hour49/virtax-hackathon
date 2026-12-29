//! Approving, refusing and taking back, with the rows of the ledger and of the live database.

use crate::stage::{Going, OTHER_OWNER, OWNER, Stage, click, hash, ids};
use yours_core::ids::VersionId;
use yours_core::ports::fleet::Fleet;
use yours_core::ports::ledger::Ledger;
use yours_core::serves::World;
use yours_core::version::{Sharing, VersionRecord, WishState};
use yours_sharing::approval::{NotApproved, NotTakenBack};
use yours_sharing::shares::Problem;
use yours_testkit::build::{built, epoch, family, person, version};
use yours_testkit::fleet::{FleetCall, FleetFault, private};
use yours_testkit::live::{LiveCall, LiveFault};
use yours_testkit::places::{Hangs, Places};
use yours_testkit::run;

fn approve(stage: &Stage, name: &str, build: &str) -> Result<(), Problem> {
    let program = stage.start();
    run(program
        .shares
        .approve(&click(name, build), &family("steps")))
}

fn take_back(stage: &Stage, name: &str, build: &str) -> Result<(), Problem> {
    run(stage.start().shares.take_back(&click(name, build)))
}

#[test]
fn an_approval_is_stored_for_the_build_and_then_the_version_is_shared() {
    let stage = Stage::waiting();
    stage.clock.pass(100);
    assert!(!stage.is_shared("steps"));
    assert_eq!(approve(&stage, OWNER, "steps"), Ok(()));
    assert!(stage.is_shared("steps"));
    assert_eq!(stage.sharing("steps"), Sharing::Shared);
    let yes = stage.approval("steps").unwrap();
    assert_eq!((yes.by, yes.taken_back), (person(OWNER), None));
    assert_eq!(yes.at.seconds(), stage.clock_seconds());
    // Nobody else's version has changed.
    assert_eq!(stage.sharing("plan"), Sharing::Private);
    let twice = Problem::NotApproved(NotApproved::NotWaiting(Sharing::Shared));
    assert_eq!(approve(&stage, OTHER_OWNER, "steps"), Err(twice));
    assert_eq!(stage.approval("steps").unwrap().by, person(OWNER));
}

/// The facts come from the rows of now, and not from the page.
#[test]
fn whoever_may_not_approve_leaves_nothing_behind() {
    let refused = |stage: &Stage, name: &str, build: &str, why: NotApproved| {
        assert_eq!(approve(stage, name, build), Err(why.into()));
        assert_eq!(stage.approval(build), None);
        assert!(!stage.is_shared("steps"));
        stage.repair();
        assert!(!stage.is_shared("steps"));
    };
    let stage = Stage::waiting();
    refused(&stage, "pupil-1", "steps", NotApproved::NotAnOwner);
    refused(&stage, OWNER, "plan", NotApproved::OtherBuild);
    // Their yes is only in the live database.
    stage.uses(OWNER, "steps");
    refused(&stage, OWNER, "steps", NotApproved::OwnWish);
    stage.uses(OWNER, "main");
    // And here only in the ledger.
    run(stage.ledger.add_joined(&family("steps"), &person(OWNER))).unwrap();
    refused(&stage, OWNER, "steps", NotApproved::OwnWish);
    // The author of a wish that was matched.
    let stage = Stage::waiting();
    stage.change("list", |row| row.author = person(OTHER_OWNER));
    let mut twin = built("twin");
    twin.build = stage.row("steps").build;
    twin.author = person(OWNER);
    run(stage.ledger.save_version(&twin)).unwrap();
    refused(&stage, OWNER, "steps", NotApproved::OwnWish);

    let unknown = run(stage
        .start()
        .shares
        .approve(&click(OWNER, "plan"), &family("plan")));
    assert_eq!(unknown, Err(Problem::NoSuchWish));
}

/// We don't know who uses what, so we don't know whose wish it is.
#[test]
fn without_the_facts_nobody_approves() {
    for fault in [LiveFault::Fails, LiveFault::Lost] {
        let stage = Stage::waiting();
        stage.live.faults.next(LiveCall::Everyone, fault);
        let later = approve(&stage, OWNER, "steps");
        assert!(matches!(later, Err(Problem::Later { .. })), "{later:?}");
        assert_eq!(stage.live.faults.left(), 0, "nobody asked who uses it");
        assert_eq!(stage.approval("steps"), None);
        stage.repair();
        assert!(!stage.is_shared("steps"));
    }
}

#[test]
fn a_refusal_shares_nothing_and_can_be_changed_later() {
    let stage = Stage::waiting();
    let program = stage.start();
    let refuse = |name: &str, build: &str| {
        let click = click(name, build);
        run(program.shares.refuse(&click, &family("steps")))
    };
    assert_eq!(
        refuse("pupil-1", "steps"),
        Err(NotApproved::NotAnOwner.into())
    );
    assert_eq!(refuse(OWNER, "plan"), Err(NotApproved::OtherBuild.into()));
    assert_eq!(refuse(OWNER, "steps"), Ok(()));
    assert_eq!(stage.sharing("steps"), Sharing::OwnerRefused);
    let once = NotApproved::NotWaiting(Sharing::OwnerRefused);
    assert_eq!(refuse(OWNER, "steps"), Err(once.into()));
    // It never comes back to the owner by itself.
    stage.repair();
    assert_eq!(stage.sharing("steps"), Sharing::OwnerRefused);
    assert_eq!(approve(&stage, OWNER, "steps"), Ok(()));
    assert!(stage.is_shared("steps"));
}

#[test]
fn taking_back_ends_the_approval_and_the_shared_machine() {
    let stage = Stage::shared();
    let no_owner = Err(NotTakenBack::NotAnOwner.into());
    assert_eq!(take_back(&stage, "pupil-1", "steps"), no_owner);
    assert!(stage.is_shared("steps"));
    stage.clock.pass(60);
    // Not the one who approved.
    assert_eq!(take_back(&stage, OTHER_OWNER, "steps"), Ok(()));
    assert!(!stage.is_shared("steps"));
    assert_eq!(stage.sharing("steps"), Sharing::OwnerRefused);
    assert!(!stage.has_shared_machine("steps"));
    let ended = stage.approval("steps").unwrap().taken_back.unwrap();
    assert_eq!(ended.seconds(), stage.clock_seconds());
    let twice = Err(NotTakenBack::NotApproved.into());
    assert_eq!(take_back(&stage, OWNER, "steps"), twice);
    // The people have the same build in forks of their own.
    let own = private(&version("steps"), &person("pupil-1"), epoch(2));
    drop(run(stage.fleet.lease(&World::Live, &own)).unwrap());
    // The factory has passed this build, so a new yes is enough.
    assert_eq!(approve(&stage, OWNER, "steps"), Ok(()));
    assert!(stage.is_shared("steps"));
}

/// People whose new version failed in an update are still on the old one. Its approval has to be in reach.
#[test]
fn an_older_build_can_be_taken_back() {
    let stage = Stage::shared();
    let newer = VersionRecord {
        family: family("steps"),
        sharing: Sharing::Candidate,
        state: WishState::Accepted,
        ..built("steps-2")
    };
    run(stage.ledger.save_version(&newer)).unwrap();
    assert_eq!(take_back(&stage, OWNER, "steps"), Ok(()));
    assert!(!stage.is_shared("steps") && !stage.has_shared_machine("steps"));
    assert_eq!(stage.sharing("steps"), Sharing::OwnerRefused);
    assert_eq!(stage.sharing("steps-2"), Sharing::Candidate);
}

/// The approval counts for the build, so taking it back does too.
#[test]
fn every_version_with_this_build_loses_its_shared_machine() {
    let stage = Stage::shared();
    let twin = VersionRecord {
        id: version("twin"),
        family: family("twin"),
        ..stage.row("steps")
    };
    run(stage.ledger.save_version(&twin)).unwrap();
    assert_eq!(take_back(&stage, OWNER, "steps"), Ok(()));
    for id in ["steps", "twin"] {
        assert_eq!(stage.sharing(id), Sharing::OwnerRefused, "{id}");
    }
}

/// The approval has ended, and that is what counts. The router sends nobody to the machine any more.
#[test]
fn a_machine_that_does_not_go_away_does_not_hold_up_the_owner() {
    let stage = Stage::shared();
    for _ in 0..5 {
        stage.fleet.faults.next(FleetCall::Retire, FleetFault::Lost);
    }
    let program = stage.start();
    let back = run(program.shares.take_back(&click(OWNER, "steps")));
    assert_eq!(back, Ok(()));
    assert!(!stage.is_shared("steps"));
    assert!(stage.has_shared_machine("steps"));
    // A new yes now would lose its machine when the old one goes.
    let busy = run(program
        .shares
        .approve(&click(OWNER, "steps"), &family("steps")));
    assert_eq!(busy, Err(Problem::Busy));
    while stage.fleet.faults.left() > 0 {
        let _ = run(program.shares.tidy());
    }
    assert_eq!(run(program.shares.tidy()), Ok(()));
    assert!(!stage.has_shared_machine("steps"));
    let yes = run(program
        .shares
        .approve(&click(OWNER, "steps"), &family("steps")));
    assert_eq!(yes, Ok(()));
}

/// A comparison takes minutes. The owner can take something back meanwhile.
#[test]
fn a_comparison_does_not_hold_up_the_owner() {
    let stage = Stage::shared();
    let program = stage.program(Places::hanging_at("run a check", Hangs::Before), None);
    let (owner, others): (_, Vec<VersionId>) = (person(OWNER), ids(&["plan", "list"]));
    let mut going = Going::new(program.shares.compare(&owner, &others));
    assert!(going.go_on().is_none() && program.places.is_hanging());
    assert_eq!(
        run(program.shares.take_back(&click(OWNER, "steps"))),
        Ok(())
    );
    let yes = run(program
        .shares
        .approve(&click(OWNER, "steps"), &family("steps")));
    assert_eq!(yes, Ok(()));
}

#[test]
fn two_clicks_at_once_approve_once() {
    let stage = Stage::waiting();
    let program = stage.program(Places::hanging_at("approve", Hangs::Before), None);
    let steps = family("steps");
    let (one, two) = (click(OWNER, "steps"), click(OTHER_OWNER, "steps"));
    let mut going = Going::new(program.shares.approve(&one, &steps));
    assert!(going.go_on().is_none() && program.places.is_hanging());
    assert_eq!(
        run(program.shares.approve(&two, &steps)),
        Err(Problem::Busy)
    );
    assert_eq!(run(program.shares.refuse(&two, &steps)), Err(Problem::Busy));
    drop(going);
    stage.repair();
    assert!(stage.is_shared("steps"), "the first click was written down");
    assert_eq!(stage.approval("steps").unwrap().by, person(OWNER));
}

/// The ledger doesn't know the first click yet, so only the program itself can tell.
#[test]
fn a_second_click_waits_also_when_the_first_is_not_written_down_yet() {
    let stage = Stage::waiting();
    let program = stage.program(Places::hanging_at("add_operation", Hangs::Before), None);
    let steps = family("steps");
    let (one, two) = (click(OWNER, "steps"), click(OTHER_OWNER, "steps"));
    let mut going = Going::new(program.shares.approve(&one, &steps));
    assert!(going.go_on().is_none() && program.places.is_hanging());
    assert_eq!(
        run(program.shares.approve(&two, &steps)),
        Err(Problem::Busy)
    );
    assert_eq!(run(program.shares.refuse(&two, &steps)), Err(Problem::Busy));
    // The first one is cut off, and nothing of it is left.
    drop(going);
    assert_eq!(run(program.shares.approve(&two, &steps)), Ok(()));
    assert_eq!(stage.approval("steps").unwrap().by, person(OTHER_OWNER));
}

/// The row can lose a change when an update writes the whole of it at the same moment.
#[test]
fn a_row_that_says_shared_without_an_approval_is_put_right() {
    let stage = Stage::shared();
    assert_eq!(take_back(&stage, OWNER, "steps"), Ok(()));
    stage.change("steps", |row| row.sharing = Sharing::Shared);
    assert!(!stage.is_shared("steps"));
    let shown = run(stage.start().shares.all()).unwrap();
    assert_eq!(shown[0].stands, Sharing::OwnerRefused);
    stage.repair();
    assert_eq!(stage.sharing("steps"), Sharing::OwnerRefused);
}

#[test]
fn the_owner_sees_every_shared_wish_as_it_stands() {
    let stage = Stage::new();
    assert_eq!(run(stage.start().shares.all()), Ok(vec![]));
    let stage = Stage::shared();
    let shown = run(stage.start().shares.all()).unwrap();
    assert_eq!(shown.len(), 1);
    assert_eq!(Some(&shown[0].wish), stage.wish("steps").as_ref());
    assert_eq!(shown[0].version, stage.row("steps"));
    assert_eq!(shown[0].stands, Sharing::Shared);
    assert_eq!(shown[0].approval, stage.approval("steps"));
    assert_eq!(shown[0].approval.as_ref().unwrap().build, hash("steps"));
}
