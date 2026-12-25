//! An update that ends before the switch: nobody is touched, and nothing is left over.

use crate::stage::{
    BREAKS_APP, GOOD, How, LOOKS_NEW, NEW, Now, Program, Stage, TOO_LARGE, Wish, a_wish,
    migrations, not_typed,
};
use yours_core::formats::release::Migration;
use yours_core::ids::ReleaseId;
use yours_core::machine::{MachineState, Purpose};
use yours_core::ports::ledger::Ledger;
use yours_core::ports::live::{LiveStore, ReleaseState, Switch};
use yours_core::serves::{Serves, World};
use yours_core::version::UpdateState;
use yours_testkit::build::{operation, person, release};
use yours_testkit::fleet::{FleetCall, FleetFault};
use yours_testkit::live::{LiveCall, LiveFault};
use yours_testkit::run;
use yours_updates::plan::MOST_LOST_SWITCHES;

const SCHOOL: [Wish; 2] = [
    a_wish("steps", &["pupil-1"], &[GOOD], None),
    a_wish("notes", &["pupil-2"], &[LOOKS_NEW], None),
];

/// Everybody has what they had, with the same right to it, and their open pages go on.
fn nobody_was_touched(
    stage: &Stage,
    program: &Program,
    before: &[(yours_core::ids::PersonId, yours_core::access::PersonAccess)],
) {
    assert!(!stage.check(program), "the new release is live");
    assert_eq!(run(stage.live.everyone(&World::Live)).unwrap(), before);
    let calls = program.places.calls();
    assert!(!calls.contains(&"hold pages".to_owned()), "{calls:?}");
    let versions = run(yours_core::ports::ledger::Ledger::versions(&*stage.ledger)).unwrap();
    for version in versions {
        let is_old = version.id.as_str() == version.family.as_str();
        assert_eq!(version.build.is_some(), is_old, "{}", version.id);
        assert!(!version.cannot_start, "{}", version.id);
    }
}

/// Goes on after `trouble` was planned, and expects that the update stops by itself.
fn stops_after(trouble: impl FnOnce(&Stage)) -> (Stage, String) {
    let stage = Stage::new(&SCHOOL);
    let before = run(stage.live.everyone(&World::Live)).unwrap();
    let program = stage.program();
    stage.begins(&program);
    trouble(&stage);
    let How::Stopped { why } = program.ends() else {
        panic!("it was switched");
    };
    nobody_was_touched(&stage, &program, &before);
    assert_eq!(stage.record().why_stopped, Some(why.clone()));
    assert!(!why.is_empty());
    (stage, why)
}

#[test]
fn a_new_app_that_fails_the_owners_check_stops_the_update() {
    let (stage, why) = stops_after(|stage| *stage.new_app.lock().unwrap() = BREAKS_APP);
    assert!(why.contains("check"), "{why}");
    assert_eq!(stage.builds.orders().len(), 0, "no version was built");
    assert_eq!(stage.asked(), ["the owner's check on main"]);
}

/// It stays as large when it is asked again, so "not now" would never end. And the app did give an answer.
#[test]
fn a_page_of_the_new_app_that_we_cannot_read_stops_the_update() {
    let (stage, why) = stops_after(|stage| {
        // After a form nobody knows the address, and the text names the page.
        stage.owner_only_reads();
        *stage.new_app.lock().unwrap() = TOO_LARGE;
    });
    assert!(
        why.contains("the page / is too large for our tests"),
        "{why}"
    );
    assert!(!why.contains("no answer"), "{why}");
    assert_eq!(stage.builds.orders().len(), 0, "no version was built");
}

/// The release made the field a list, so the check of the owner does not fit the new app.
#[test]
fn a_new_app_without_the_field_of_the_check_stops_the_update() {
    let (_, why) = stops_after(|stage| stage.checks.faults.next((), not_typed()));
    assert!(why.contains("the field is a list"), "{why}");
}

#[test]
fn a_new_app_that_cannot_start_stops_the_update() {
    stops_after(|stage| {
        let faults = &stage.fleet.faults;
        faults.next(FleetCall::BuildBase, FleetFault::CannotStart);
    });
    stops_after(|stage| {
        let faults = &stage.fleet.faults;
        faults.next(FleetCall::CopyWorld, FleetFault::CannotStart);
    });
}

/// It leaves its first change in place, and only in a copy.
#[test]
fn a_database_change_that_fails_stops_the_update() {
    stops_after(|stage| {
        stage
            .live
            .faults
            .next(LiveCall::Migrate, LiveFault::Refuses)
    });
}

/// The database of a world was away for a moment. That says nothing about the release, so the same comes
/// again, in a new world.
#[test]
fn a_connection_that_is_lost_during_a_change_is_no_verdict() {
    let stage = Stage::new(&SCHOOL[..1]);
    let program = stage.program();
    stage.begins(&program);
    stage.live.faults.next(LiveCall::Migrate, LiveFault::Fails);
    program.why_not_now();
    assert_eq!(stage.live.faults.left(), 0);
    assert_eq!(stage.worlds(), 0, "the half changed copy is gone");
    assert_eq!(program.goes_on(), Now::NoUpdate);
    assert!(stage.check(&program));
}

/// Nobody knows if it is the fault of the release, so the same comes again.
#[test]
fn a_database_change_without_an_answer_is_no_verdict() {
    let stage = Stage::new(&SCHOOL[..1]);
    let program = stage.program();
    stage.begins(&program);
    stage
        .live
        .faults
        .next(LiveCall::Migrate, LiveFault::LostButDone);
    program.why_not_now();
    assert_eq!(program.goes_on(), Now::NoUpdate);
    assert!(stage.check(&program));
}

/// At every state before the switch. Then the next update can begin.
#[test]
fn the_owner_can_call_it_off_until_the_switch() {
    let mut stopped = Vec::new();
    for pieces in 0..100 {
        let stage = Stage::new(&SCHOOL[..1]);
        let before = run(stage.live.everyone(&World::Live)).unwrap();
        let program = stage.program();
        stage.begins(&program);
        for _ in 0..pieces {
            assert_eq!(run(program.updates.go_on()), Now::GoOn);
        }
        let state = stage.record().state;
        if state == UpdateState::Done {
            break;
        }
        assert_eq!(run(program.updates.stop("not this week")), Ok(()));
        let why = "not this week".to_owned();
        assert_eq!(program.ends(), How::Stopped { why });
        nobody_was_touched(&stage, &program, &before);
        stopped.push(state);

        run(program.updates.begin(&release(NEW))).unwrap();
        assert_eq!(program.goes_on(), Now::NoUpdate);
        assert_eq!(stage.live_release(), release(NEW), "after {state:?}");
        assert_eq!(stage.uses("pupil-1"), "steps, new");
        stage.nothing_is_left();
    }
    stopped.dedup();
    let all = [
        UpdateState::Planned,
        UpdateState::Copied,
        UpdateState::Migrated,
        UpdateState::VersionsTested,
        UpdateState::Ready,
    ];
    assert_eq!(stopped, all);
}

/// Somebody made another release live past this program. The switch would notice it only after it has
/// changed the live database, and then nobody could be let in again. So the run asks first.
#[test]
fn the_switch_does_not_begin_if_the_old_release_is_not_live() {
    let stage = Stage::new(&SCHOOL[..1]);
    let program = stage.program();
    stage.begins(&program);
    while stage.record().state != UpdateState::Ready {
        assert_eq!(run(program.updates.go_on()), Now::GoOn);
    }
    somebody_switches_to(&stage, &release("release-9"));
    let before = program.places.calls().len();
    assert!(matches!(program.ends(), How::Stopped { .. }));
    let calls = program.places.calls().split_off(before);
    for call in ["hold pages", "close_gate", "migrate", "switch", "go_back"] {
        assert!(!calls.contains(&call.to_owned()), "{call} in {calls:?}");
    }
    assert_eq!(stage.live_release(), release("release-9"));
    assert_eq!(stage.live.migrations(&World::Live).unwrap(), vec![]);
    assert!(!program.pages.gate.is_closed());
}

/// The release that is live now is the one of this update, but not through it. Clearing up must not take
/// the app away from everybody.
#[test]
fn a_release_that_is_live_is_never_cleared_up() {
    let stage = Stage::new(&SCHOOL[..1]);
    let program = stage.program();
    stage.begins(&program);
    while stage.record().state != UpdateState::Ready {
        assert_eq!(run(program.updates.go_on()), Now::GoOn);
    }
    somebody_switches_to(&stage, &release(NEW));
    assert!(matches!(program.ends(), How::Stopped { .. }));
    let main = yours_testkit::build::main_app(NEW);
    let lease = yours_core::ports::fleet::Fleet::lease(&*stage.fleet, &World::Live, &main);
    assert!(run(lease).is_ok());
}

fn somebody_switches_to(stage: &Stage, to: &ReleaseId) {
    let (live, world) = (&stage.live, World::Live);
    let everyone = run(live.everyone(&world)).unwrap().into_iter();
    let switch = Switch {
        operation: operation("somebody-elses"),
        from: stage.live_release(),
        to: to.clone(),
        people: everyone
            .map(|(id, access)| (id, access.version().clone()))
            .collect(),
    };
    run(live.close_gate(&world)).unwrap();
    run(live.switch(&world, &switch)).unwrap();
    run(live.open_gate(&world)).unwrap();
}

/// The switch goes back: a database change that worked on the copy is refused by the live database.
#[test]
fn a_switch_that_goes_back_leaves_everything_as_it_was() {
    let stage = Stage::new(&SCHOOL[..1]);
    let before = run(stage.live.everyone(&World::Live)).unwrap();
    let program = stage.program();
    stage.begins(&program);
    while stage.record().state != UpdateState::Ready {
        assert_eq!(run(program.updates.go_on()), Now::GoOn);
    }
    assert!(stage.saves("pupil-1", "steps", "late"));
    stage
        .live
        .faults
        .next(LiveCall::Migrate, LiveFault::Refuses);
    assert!(matches!(program.ends(), How::Stopped { .. }));
    assert_eq!(stage.database.times_back(), 1);
    assert!(!stage.check(&program));
    assert_eq!(run(stage.live.everyone(&World::Live)).unwrap(), before);
    assert!(stage.has("pupil-1", "steps", "late"));
    assert!(stage.saves("pupil-1", "steps", "after"));
}

/// The switch starts the new main app before it holds anybody's page. When it goes back, that app and its release
/// stay until the update is cleared up, which a new program does as well.
#[test]
fn the_new_app_of_a_switch_that_went_back_goes_when_the_update_is_cleared_up() {
    let stage = Stage::new(&SCHOOL[..1]);
    let program = until_the_switch(&stage);
    stage
        .live
        .faults
        .next(LiveCall::Migrate, LiveFault::Refuses);
    assert_eq!(run(program.updates.go_on()), Now::GoOn);
    let record = stage.record();
    assert_eq!(record.state, UpdateState::Stopped);
    let new_app = Purpose::App(Serves::Everyone {
        release: record.to.clone(),
    });
    let has_new_app = || {
        let rows = run(stage.ledger.machines()).unwrap();
        rows.iter().any(|row| {
            row.purpose == new_app && row.world == World::Live && row.state != MachineState::Gone
        })
    };
    assert!(has_new_app());
    assert!(run(stage.ledger.base(&record.to)).unwrap().is_some());

    drop(program);
    let program = stage.program_after_a_crash();
    assert!(matches!(program.ends(), How::Stopped { .. }));
    assert!(!has_new_app());
    assert_eq!(run(stage.ledger.base(&record.to)), Ok(None));
    assert!(!stage.check(&program));
}

/// Brings an update so far that only the switch is left.
fn until_the_switch(stage: &Stage) -> Program {
    let program = stage.program();
    stage.begins(&program);
    while stage.record().state != UpdateState::Ready {
        assert_eq!(run(program.updates.go_on()), Now::GoOn);
    }
    program
}

/// The connection to the live database is lost during its change, or during the switch itself. People work on in
/// the old release, and the same update switches a little later, also in a new program. Nothing is built or
/// tested again.
#[test]
fn a_switch_that_loses_the_live_database_comes_again() {
    use LiveCall::{Migrate, Switch};
    for (call, restarts) in [
        (Migrate, false),
        (Migrate, true),
        (Switch, false),
        (Switch, true),
    ] {
        let stage = Stage::new(&SCHOOL[..1]);
        let mut program = until_the_switch(&stage);
        let tested = (stage.asked().len(), stage.builds.orders().len());
        assert!(stage.saves("pupil-1", "steps", "before"));
        stage.live.faults.next(call, LiveFault::Fails);
        let why = program.why_not_now();
        assert!(why.contains("the database failed"), "{why}");
        assert_eq!(stage.database.times_back(), 1);
        assert_eq!(stage.record().state, UpdateState::Ready);
        assert_eq!(stage.live_release(), stage.record().from);
        assert!(stage.saves("pupil-1", "steps", "between"));

        if restarts {
            drop(program);
            program = stage.program_after_a_crash();
        }
        assert_eq!(program.goes_on(), Now::NoUpdate);
        assert!(stage.check(&program), "it was not switched");
        for key in ["kept", "before", "between"] {
            assert!(stage.has("pupil-1", "steps", key), "{key} is lost");
        }
        let now = (stage.asked().len(), stage.builds.orders().len());
        assert_eq!(now, tested);
    }
}

/// Each one holds everybody's pages, so the third one is the last.
#[test]
fn a_live_database_that_stays_away_stops_the_update_and_nobody_blames_the_release() {
    let stage = Stage::new(&SCHOOL[..1]);
    let before = run(stage.live.everyone(&World::Live)).unwrap();
    let program = until_the_switch(&stage);
    for _ in 1..MOST_LOST_SWITCHES {
        stage
            .live
            .faults
            .next(LiveCall::CloseGate, LiveFault::Fails);
        program.why_not_now();
    }
    stage
        .live
        .faults
        .next(LiveCall::CloseGate, LiveFault::Fails);
    let How::Stopped { why } = program.ends() else {
        panic!("it was switched");
    };
    assert!(why.contains("could not be reached"), "{why}");
    assert!(why.ends_with("a planned failure"), "{why}");
    assert_eq!(stage.record().why_stopped, Some(why));
    assert!(!stage.check(&program));
    assert_eq!(run(stage.live.everyone(&World::Live)).unwrap(), before);
    assert!(stage.saves("pupil-1", "steps", "after"));
}

/// The changes on the copy and on the live database are the same, in the same order.
#[test]
fn the_live_database_gets_every_change_once() {
    let stage = Stage::new(&SCHOOL[..1]);
    stage.updates();
    let ids = |all: Vec<Migration>| all.into_iter().map(|one| one.id).collect::<Vec<_>>();
    let live = stage.live.migrations(&World::Live).unwrap();
    assert_eq!(live, ids(migrations()));
    assert!(stage.has("pupil-1", "steps", "kept"));
    let who = person("pupil-1");
    assert!(
        run(stage.live.access(&World::Live, &who))
            .unwrap()
            .is_some()
    );
}
