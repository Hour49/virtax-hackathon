//! The owner reads in which school somebody is missing: the checks that type run in the invented one, and the journeys in
//! the copy of the live one (spec 05, "Which data a test has").

use crate::stage::{GOOD, NEW, Stage, a_wish};
use yours_core::ports::updates::Releases;
use yours_testkit::build::{person, release};
use yours_testkit::run;

#[test]
fn the_owner_reads_in_which_school_somebody_is_missing() {
    let stage = Stage::new(&[a_wish("steps", &["pupil-1"], &[GOOD], None)]);
    let mut new = run(stage.releases.release(&release(NEW))).unwrap();
    let mut check = serde_json::to_value(&new.owner_checks[0]).unwrap();
    check["scenes"][0]["as"] = "nobody-we-know".into();
    new.owner_checks = vec![serde_json::from_value(check).unwrap()];
    stage.releases.add(new);
    let program = stage.program();
    stage.begins(&program);
    let why = program.why_not_now();
    assert!(
        why.contains("not in the copy of the invented school"),
        "{why}"
    );

    let stage = Stage::new(&[a_wish("steps", &["pupil-1"], &[GOOD], None)]);
    let people = &stage.four_way.people;
    people.lock().unwrap().insert(person("nobody-we-know"));
    let program = stage.program();
    stage.begins(&program);
    let why = program.why_not_now();
    assert!(why.contains("not in the copy of the live school"), "{why}");
}
