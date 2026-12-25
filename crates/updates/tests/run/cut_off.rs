//! A check that was cut off may still be doing something in its world, so no other one begins there (spec 05, "A whole
//! check has 120 seconds").

use crate::stage::{GOOD, NEW, Now, Stage, a_wish};
use yours_core::ports::updates::Releases;
use yours_testkit::build::release;
use yours_testkit::run;

/// The owner has two checks, and they share a world.
#[test]
fn no_other_check_begins_where_one_was_cut_off() {
    let stage = Stage::new(&[a_wish("steps", &["pupil-1"], &[GOOD], None)]);
    let mut new = run(stage.releases.release(&release(NEW))).unwrap();
    let mut second = serde_json::to_value(&new.owner_checks[0]).unwrap();
    second["scenes"][0]["as"] = "parent-1".into();
    new.owner_checks
        .push(serde_json::from_value(second).unwrap());
    stage.releases.add(new);
    *stage.slow.lock().unwrap() = Some((None, 200));
    let program = stage.program();
    stage.begins(&program);
    while stage.opened.lock().unwrap().is_empty() {
        assert_eq!(run(program.updates.go_on()), Now::GoOn);
    }
    assert_eq!(stage.rounds("steps"), 1);
    assert_eq!(stage.opened.lock().unwrap().len(), 1, "one of the two");
}
