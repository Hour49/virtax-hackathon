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

/// A stranger chooses by these words, so they stay as they are.
#[test]
fn the_school_says_who_each_of_them_is() {
    let people = school::invented().unwrap().people.into_iter();
    let people: Vec<_> = people.map(|one| (one.name, one.about)).collect();
    let expected = [
        ("Mira Lumen", "Teaches 7a and 7b"),
        ("Toma Brin", "Teaches 7b"),
        ("Ana Mără", "Class 7a"),
        ("Dorian O'Vale", "Class 7a"),
        ("Élia Vânt", "Class 7a"),
        ("Nico Fenn", "Class 7a"),
        ("Lina Mără", "Class 7b"),
        ("Sorin Pell", "Class 7b"),
        ("Iona Mără", "Children: Ana Mără, Lina Mără"),
        ("Cai Vânt", "Child: Élia Vânt"),
    ];
    let expected = expected.map(|(name, about)| (name.to_owned(), Some(about.to_owned())));
    assert_eq!(people, expected);
}

/// The checks and the comparisons speak of deadlines, so another time gives other pages.
#[test]
fn a_test_world_has_the_time_of_the_school() {
    let now = school::invented().unwrap().now;
    assert_eq!(now, School::invented().now.0);
}
