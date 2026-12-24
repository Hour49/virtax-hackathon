//! Ways through the decisions about sharing that `tests/rules` does not reach.
#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

// It has more than these tests need.
#[allow(dead_code)]
#[path = "../rules/stage.rs"]
mod stage;

use stage::{Stage, all_passed, click, hash, named, uses, wish_of};
use std::collections::{BTreeMap, BTreeSet};
use yours_core::sharing::{NamedWish, Outcome};
use yours_core::version::{Sharing, VersionRecord};
use yours_sharing::alike::{Alike, NotNamed, alike, name_wishes, runs};
use yours_sharing::approval::{NotApproved, involved, refuse};
use yours_sharing::factory::{NotNow, leave};
use yours_testkit::build::{person, release, version, wish};

fn layer(id: &str, on: &str) -> VersionRecord {
    VersionRecord {
        parent: wish(on),
        ..wish_of(id, "zoe")
    }
}

/// There are two levels only, but a stored row can be wrong.
#[test]
fn a_yes_counts_through_every_layer() {
    let mut stage = Stage::waiting();
    stage.versions.push(layer("layer", "steps"));
    stage.versions.push(layer("top", "layer"));
    stage.now_uses("olga", "top");
    assert_eq!(stage.approve("olga", "steps"), Err(NotApproved::OwnWish));
    stage.row("layer").parent = wish("list");
    assert!(stage.approve("olga", "steps").is_ok());
}

/// The version is known, and what it is built on is not. Or its rows lead in a circle.
#[test]
fn whoever_uses_something_that_does_not_lead_to_the_main_app_is_involved() {
    let mut stage = Stage::waiting();
    stage.versions.push(layer("layer", "gone"));
    stage.now_uses("olga", "layer");
    assert_eq!(stage.approve("olga", "steps"), Err(NotApproved::OwnWish));
    stage.row("layer").parent = wish("list");
    assert!(stage.approve("olga", "steps").is_ok());
    stage.row("list").parent = wish("layer");
    assert_eq!(stage.approve("olga", "steps"), Err(NotApproved::OwnWish));
}

/// Without a build there is no "same build": two rows that both have none are not alike.
#[test]
fn versions_without_a_build_have_nothing_in_common() {
    let mut stage = Stage::waiting();
    let mut asked = wish_of("asked", "dora");
    asked.build = None;
    stage.versions.push(asked);
    stage.row("steps").build = None;
    let expected = BTreeSet::from(["ana", "ben", "cleo"].map(person));
    assert_eq!(involved(&stage.facts()), expected);
}

/// The approval never got written. The row says shared, so there is nothing left to refuse.
#[test]
fn a_no_to_a_shared_version_without_its_approval_changes_nothing() {
    let mut stage = Stage::waiting();
    stage.row("steps").sharing = Sharing::Shared;
    let refused = Err(NotApproved::NotWaiting(Sharing::OwnerRefused));
    assert_eq!(refuse(&click("olga", "steps"), &stage.facts()), refused);
}

#[test]
fn a_late_report_about_another_build_hears_of_the_state_first() {
    let row = VersionRecord {
        sharing: Sharing::Shared,
        ..wish_of("steps", "ana")
    };
    let wrong_state = Err(NotNow::WrongState(Sharing::Shared));
    assert_eq!(leave(&row, &all_passed(hash("old"))), wrong_state);
}

/// Everything is wrong with the first wish, and the reasons go away one by one.
#[test]
fn the_reasons_against_one_wish_come_in_their_order() {
    let mut wishes = vec![layer("steps", "plan"), wish_of("plan", "ana")];
    wishes[0].cannot_start = true;
    wishes[0].sharing = Sharing::Candidate;
    wishes[0].build.as_mut().unwrap().release = release("release-0");
    let says = |wishes: &[VersionRecord]| {
        let owner = person("olga");
        let owners = [owner.clone()];
        name_wishes(&owner, &owners, wishes, &release("release-1")).map(drop)
    };
    let steps = || version("steps");
    assert_eq!(says(&wishes), Err(NotNamed::NotUsable(steps())));
    wishes[0].cannot_start = false;
    assert_eq!(says(&wishes), Err(NotNamed::BuiltOnAWish(steps())));
    wishes[0].parent = wish_of("steps", "zoe").parent;
    assert_eq!(says(&wishes), Err(NotNamed::OtherRelease(steps())));
    wishes[0].build = wish_of("steps", "zoe").build;
    assert_eq!(says(&wishes), Err(NotNamed::AlreadyOnItsWay(steps())));
    wishes[0].sharing = Sharing::Private;
    assert_eq!(says(&wishes), Ok(()));
}

fn two() -> Vec<NamedWish> {
    vec![
        named(&wish_of("steps", "ana")),
        named(&wish_of("plan", "ben")),
    ]
}

/// Both could still serve everybody, so the runs of both are made again, in the order of `runs`. What
/// passed is not.
#[test]
fn the_unsure_runs_of_every_version_that_failed_nothing_are_made_again() {
    let named = two();
    let all = runs(&named);
    let mut found: BTreeMap<_, _> = all
        .iter()
        .cloned()
        .map(|run| (run, Outcome::Passed))
        .collect();
    found.remove(&all[6]);
    found.insert(all[1].clone(), Outcome::Unsure);
    found.insert(all[3].clone(), Outcome::Unsure);
    let again = vec![all[1].clone(), all[3].clone(), all[6].clone()];
    assert_eq!(alike(&named, &found), Alike::NotKnown { again });
}

#[test]
fn without_wishes_nothing_is_the_same() {
    assert_eq!(runs(&[]), []);
    assert_eq!(alike(&[], &BTreeMap::new()), Alike::Different);
}

#[test]
fn whoever_uses_only_the_main_app_or_another_wish_is_not_involved() {
    let mut stage = Stage::waiting();
    stage.versions.push(wish_of("other", "zoe"));
    stage.everyone.push(uses("otto", "other"));
    let involved = involved(&stage.facts());
    assert!(!involved.contains(&person("otto")));
    assert!(!involved.contains(&person("olga")));
}
