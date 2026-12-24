//! An update that can never have enough room does not begin (spec 05, "Is there room for it?").

use crate::stage::{GOOD, NEW, Now, Stage, a_wish};
use yours_core::ports::fleet::Fleet;
use yours_core::ports::ledger::Ledger;
use yours_testkit::build::release;
use yours_testkit::fleet::{FleetCall, FleetFault};
use yours_testkit::platform::Server;
use yours_testkit::run;

/// The comparison has this many worlds at the same time. The stage counts them there.
const WORLDS: usize = 5;

struct Room {
    needs_bytes: u64,
    there_bytes: u64,
}

fn room(stage: &Stage) -> Room {
    let room = run(stage.fleet.free_room()).unwrap();
    Room {
        needs_bytes: room.taken_by(WORLDS),
        there_bytes: room.with_idle(),
    }
}

/// A school with two people on versions of their own, whose machines are idle. The server has room for the
/// comparison, and so many bytes less.
fn with_room_for_it_less(bytes: u64) -> Stage {
    let stage = Stage::new(&[
        a_wish("steps", &["pupil-1"], &[GOOD], None),
        a_wish("good", &["pupil-2"], &[GOOD], None),
    ]);
    let server = Server::default();
    let Room {
        needs_bytes,
        there_bytes,
    } = room(&stage);
    stage.platform.set_server(Server {
        total_bytes: server.total_bytes - (there_bytes - needs_bytes) - bytes,
        ..server
    });
    stage
}

/// So the number is right: no piece of the update needs more, and the machines that are idle make room.
#[test]
fn with_just_enough_room_the_whole_update_goes_through() {
    let stage = with_room_for_it_less(0);
    let there = room(&stage);
    assert_eq!(there.needs_bytes, there.there_bytes);
    let program = stage.updates();
    assert!(stage.check(&program));
    assert_eq!(stage.uses("pupil-1"), "steps, new");
    assert_eq!(stage.uses("pupil-2"), "good, new");
}

/// Nothing is written down, and nobody's saves are held. The owner reads both numbers, and they are those of
/// the fleet: its machines have another size here than in the real program.
#[test]
fn with_less_room_no_update_begins() {
    let stage = with_room_for_it_less(1);
    let program = stage.program();
    let before = program.places.calls().len();
    let refused = run(program.updates.begin(&release(NEW)));
    let why = refused.unwrap_err().to_string();
    let there = room(&stage);
    for (what, bytes) in [("needs", there.needs_bytes), ("has", there.there_bytes)] {
        let number = format!("{} MiB", bytes >> 20);
        assert!(why.contains(&number), "it {what} {number}: {why}");
    }
    assert_ne!(there.needs_bytes >> 20, there.there_bytes >> 20);
    assert_eq!(run(stage.ledger.updates()), Ok(vec![]));
    assert_eq!(run(program.updates.go_on()), Now::NoUpdate);
    let calls = program.places.calls().split_off(before);
    for call in ["hold saves", "hold pages", "capture", "copy_world"] {
        assert!(!calls.contains(&call.to_owned()), "{call} in {calls:?}");
    }

    // Somebody makes room.
    stage.platform.set_server(Server::default());
    assert!(run(program.updates.begin(&release(NEW))).is_ok());
}

/// Nobody can say how much room there is, so nobody can promise it.
#[test]
fn without_an_answer_no_update_begins() {
    let stage = with_room_for_it_less(0);
    let program = stage.program();
    let faults = &stage.fleet.faults;
    faults.next(FleetCall::FreeRoom, FleetFault::Lost);
    assert!(run(program.updates.begin(&release(NEW))).is_err());
    assert_eq!(stage.fleet.faults.left(), 0);
    assert_eq!(run(stage.ledger.updates()), Ok(vec![]));
    assert!(run(program.updates.begin(&release(NEW))).is_ok());
}
