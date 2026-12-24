//! A switch that can't be done now. Nothing is wrong with the update, so nothing of it is lost.

use crate::outside::until_it_ends;
use crate::stage::{GOOD, How, Now, OLD, Program, Stage, Wish, a_wish};
use yours_core::version::UpdateState;
use yours_testkit::build::release;
use yours_testkit::fleet::{FleetCall, FleetFault};
use yours_testkit::places::{Hangs, Places};
use yours_testkit::run;

const SCHOOL: [Wish; 1] = [a_wish("steps", &["pupil-1"], &[GOOD], None)];

/// Everything is tested, and the next piece is the switch.
fn ready() -> Stage {
    let stage = Stage::new(&SCHOOL);
    let program = stage.program();
    stage.begins(&program);
    while stage.record().state != UpdateState::Ready {
        assert_eq!(run(program.updates.go_on()), Now::GoOn);
    }
    stage
}

/// The next piece is the switch, and it does not come to its end. The owner hears why.
fn not_now(stage: &Stage, program: &Program) -> String {
    let now = until_it_ends(program.updates.go_on()).expect("people wait for ever");
    let Now::NotNow { why } = now else {
        panic!("{now:?}");
    };
    assert_eq!(stage.record().state, UpdateState::Ready);
    assert_eq!(stage.live_release(), release(OLD));
    assert!(!program.pages.gate.is_closed(), "people wait");
    why
}

fn no_room(stage: &Stage) -> Program {
    let program = stage.program();
    stage.fleet.faults.next(FleetCall::Lease, FleetFault::Full);
    let why = not_now(stage, &program);
    assert!(why.contains("no room"), "{why}");
    let calls = program.places.calls();
    assert!(!calls.contains(&"hold pages".to_owned()), "{calls:?}");
    program
}

fn slow_point(stage: &Stage) -> Program {
    let program = stage.start(Places::hanging_at("ready", Hangs::Before));
    run(program.updates.recover()).unwrap();
    let why = not_now(stage, &program);
    assert!(why.contains("too long"), "{why}");
    program
}

/// The versions are not built or tested again.
#[test]
fn a_switch_that_was_put_off_comes_later() {
    for put_off in [no_room, slow_point] {
        let stage = ready();
        let program = put_off(&stage);
        let built = stage.builds.orders().len();
        assert_eq!(program.goes_on(), Now::NoUpdate);
        assert!(stage.check(&program));
        assert_eq!(stage.uses("pupil-1"), "steps, new");
        assert_eq!(stage.builds.orders().len(), built);
    }
}

/// The new main app may be there already. It goes away with the rest.
#[test]
fn the_owner_can_call_it_off_while_it_waits() {
    for put_off in [no_room, slow_point] {
        let stage = ready();
        let program = put_off(&stage);
        run(program.updates.stop("not this week")).unwrap();
        let why = "not this week".to_owned();
        assert_eq!(program.ends(), How::Stopped { why });
        assert!(!stage.check(&program));
        assert_eq!(stage.uses("pupil-1"), "steps, old");
    }
}
