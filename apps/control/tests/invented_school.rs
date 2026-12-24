//! The live program reads the invented school itself. It takes nothing from the test kit, and shows the same
//! people at the same time as before.
#![allow(clippy::unwrap_used)]

use control::wiring::school;
use yours_testkit::school::School;

#[test]
fn a_visitor_can_choose_everybody_in_the_school() {
    let people = school::invented().unwrap().people;
    let people = people.iter();
    let people: Vec<_> = people.map(|one| (&one.id, &one.name, one.role)).collect();
    let same = School::invented().people;
    let same = same.iter();
    let same: Vec<_> = same.map(|one| (&one.id, &one.name, one.role)).collect();
    assert!(!same.is_empty());
    assert_eq!(people, same);
}

/// The checks and the comparisons speak of deadlines, so another time gives other pages.
#[test]
fn a_test_world_has_the_time_of_the_school() {
    let now = school::invented().unwrap().now;
    assert_eq!(now, School::invented().now.0);
}
