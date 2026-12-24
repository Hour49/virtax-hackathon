//! The owner's yes counts for exactly one build, and only until it is taken back.

// Clippy lets test functions do this, but not the helper functions around them.
#![allow(clippy::unwrap_used)]

use yours_core::ids::{BuildHash, Hash, PersonId};
use yours_core::time::Time;
use yours_core::version::Approval;

fn hash(text: &str) -> BuildHash {
    BuildHash(Hash::of(text.as_bytes()))
}

#[test]
fn a_yes_covers_one_build_until_it_is_taken_back() {
    let at = Time::from_seconds(1_798_027_200).unwrap();
    let mut yes = Approval {
        build: hash("steps"),
        by: PersonId::new("olga").unwrap(),
        at,
        taken_back: None,
    };
    assert!(yes.covers(&hash("steps")));
    assert!(!yes.covers(&hash("steps, built again")));
    yes.taken_back = Some(at.plus(1));
    assert!(!yes.covers(&hash("steps")));
}
