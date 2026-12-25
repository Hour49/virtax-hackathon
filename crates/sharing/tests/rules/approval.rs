//! Who may approve, what an approval covers, and what ends it.
//!
//! **The switch-off tests** are `refuses!`. Each has one reason to refuse, and the same click goes through when
//! only this reason is taken away. So no other rule hides that one is missing.

use crate::stage::{ALL_STATES, Stage, all_passed, click, hash, uses, wish_of};
use std::collections::BTreeSet;
use yours_core::access::PersonAccess;
use yours_core::sharing::{FactoryPart, Outcome, SharedWish};
use yours_core::version::{Approval, Sharing, VersionRecord};
use yours_sharing::approval::{
    NotApproved, NotTakenBack, approve, current, involved, refuse, stands, take_back,
};
use yours_testkit::build::{asked, at, family, person, version, wish};

macro_rules! refuses {
    ($($name:ident, $who:literal, $why:expr, |$stage:ident| $attack:block, without $off:block)*) => {$(
        #[test]
        fn $name() {
            let mut $stage = Stage::waiting();
            $attack
            assert_eq!($stage.approve($who, "steps"), Err($why));
            $off
            let yes = $stage.approve($who, "steps");
            assert_eq!(yes.map(|yes| yes.by), Ok(person($who)), "the rule is not what refused it");
        }
    )*};
}

refuses! {
    who_is_no_owner_cannot_approve, "zoe", NotApproved::NotAnOwner, |s| {},
        without { s.owners.push(person("zoe")); }

    // The AI has no account. Its name is no way in.
    the_ai_cannot_approve, "a-model", NotApproved::NotAnOwner, |s| {},
        without { s.owners.push(person("a-model")); }

    an_owner_cannot_approve_their_own_wish, "ana", NotApproved::OwnWish, |s| {
        s.owners.push(person("ana"));
    }, without {
        s.versions[0].author = person("zoe");
        s.wish.wishes[0].author = person("zoe");
        s.now_uses("ana", "main");
    }

    // Cleo went back to the main app, and her wish still counts.
    an_owner_whose_wish_was_matched_cannot_approve, "cleo", NotApproved::OwnWish, |s| {
        s.owners.push(person("cleo"));
    }, without { s.wish.wishes.pop(); }

    an_owner_who_ever_joined_cannot_approve, "olga", NotApproved::OwnWish, |s| {
        s.wish.joined.insert(person("olga"));
    }, without { s.wish.joined.clear(); }

    // The program ended before the ledger heard of her yes.
    an_owner_who_uses_it_cannot_approve, "olga", NotApproved::OwnWish, |s| {
        s.now_uses("olga", "steps");
    }, without { s.now_uses("olga", "main"); }

    an_owner_with_a_personal_layer_on_it_cannot_approve, "olga", NotApproved::OwnWish, |s| {
        let layer = VersionRecord { parent: wish("steps"), ..wish_of("layer", "zoe") };
        s.versions.push(layer);
        s.now_uses("olga", "layer");
    }, without { s.now_uses("olga", "main"); }

    // The same words can give the same code and the same check, and then it is the same build.
    an_owner_whose_wish_has_the_same_build_cannot_approve, "olga", NotApproved::OwnWish, |s| {
        let mut twin = wish_of("twin", "olga");
        twin.build = s.versions[0].build.clone();
        s.versions.push(twin);
    }, without { s.row("twin").author = person("zoe"); }

    an_owner_who_wrote_an_earlier_version_of_the_wish_cannot_approve, "olga", NotApproved::OwnWish, |s| {
        let first = VersionRecord { family: family("steps"), ..wish_of("first", "olga") };
        s.versions.insert(0, first);
    }, without { s.row("first").family = family("first"); }

    // Nobody can say what this version is, so nobody can say that it is not this one.
    an_owner_on_an_unknown_version_cannot_approve, "olga", NotApproved::OwnWish, |s| {
        s.now_uses("olga", "gone");
    }, without { s.versions.push(wish_of("gone", "zoe")); }

    a_click_on_an_old_build_is_refused, "olga", NotApproved::OtherBuild, |s| {
        s.is_built_again();
        s.row("steps-2").sharing = Sharing::WaitingForOwner;
    }, without { s.versions.pop(); }

    a_version_without_a_build_cannot_be_approved, "olga", NotApproved::OtherBuild, |s| {
        s.row("steps").build = None;
    }, without { s.row("steps").build = wish_of("steps", "ana").build; }

    // An update gives a refused wish a new build that stays refused. It never was in the factory.
    a_build_that_never_was_in_the_factory_cannot_be_approved, "olga", NotApproved::NotTested, |s| {
        s.row("steps").sharing = Sharing::OwnerRefused;
        s.wish.factory = Some(all_passed(hash("before the update")));
    }, without { s.wish.factory = Some(all_passed(hash("steps"))); }

    without_a_report_nothing_is_approved, "olga", NotApproved::NotTested, |s| {
        s.wish.factory = None;
    }, without { s.wish.factory = Some(all_passed(hash("steps"))); }
}

/// Whatever the state says.
#[test]
fn a_part_of_the_factory_that_did_not_pass_keeps_the_owner_from_approving() {
    for part in FactoryPart::ALL {
        for outcome in [Some(Outcome::Failed), Some(Outcome::Unsure), None] {
            let mut stage = Stage::waiting();
            let found = &mut stage.wish.factory.as_mut().unwrap().found;
            found.remove(&part);
            found.extend(outcome.map(|outcome| (part, outcome)));
            let refused = Err(NotApproved::NotTested);
            assert_eq!(stage.approve("olga", "steps"), refused, "{part:?}");
        }
    }
}

#[test]
fn an_approval_names_the_build_the_owner_and_the_time() {
    let expected = Approval {
        build: hash("steps"),
        by: person("olga"),
        at: at(2_000),
        taken_back: None,
    };
    assert_eq!(Stage::waiting().approve("olga", "steps"), Ok(expected));
}

/// Somebody who tries it has not said yes.
#[test]
fn a_trial_is_no_yes() {
    let mut stage = Stage::waiting();
    let trying = PersonAccess::new_person();
    let trying = trying
        .start_trial(version("steps"), None, at(9_000), at(1_000))
        .unwrap();
    stage.everyone.push((person("otto"), trying));
    assert!(stage.approve("otto", "steps").is_ok());
}

#[test]
fn everyone_whose_wish_or_yes_is_in_the_build() {
    let mut stage = Stage::waiting();
    stage.wish.joined.insert(person("dora"));
    stage.everyone.push(uses("emil", "steps"));
    let expected = BTreeSet::from(["ana", "ben", "cleo", "dora", "emil"].map(person));
    assert_eq!(involved(&stage.facts()), expected);
    // A stored row can be wrong. It may not keep us busy for ever.
    stage.row("steps").parent = wish("plan");
    stage.row("plan").parent = wish("steps");
    assert_eq!(involved(&stage.facts()), expected);
}

/// Which states an owner can answer in, and what an answer in another one hears.
#[test]
fn the_owner_answers_only_when_asked() {
    for state in ALL_STATES {
        let mut stage = Stage::waiting();
        stage.row("steps").sharing = state;
        stage.is_approved_by("otto");
        let not_waiting = Err(NotApproved::NotWaiting(state));
        let (approves, says_no) = match state {
            Sharing::WaitingForOwner => (Ok(()), Ok(())),
            Sharing::OwnerRefused => (Ok(()), not_waiting),
            // There is no current version at all.
            Sharing::Private => (Err(NotApproved::OtherBuild), Err(NotApproved::OtherBuild)),
            Sharing::Candidate | Sharing::InFactory | Sharing::FactoryFailed | Sharing::Shared => {
                (not_waiting.clone(), not_waiting)
            }
        };
        let done = stage.approve("olga", "steps").map(drop);
        assert_eq!(done, approves, "{state:?}");
        let done = refuse(&click("olga", "steps"), &stage.facts());
        assert_eq!(done, says_no, "{state:?}");
    }
}

/// What is wrong first is said first.
#[test]
fn the_order_of_the_refusals() {
    let mut stage = Stage::waiting();
    stage.row("steps").sharing = Sharing::InFactory;
    stage.wish.factory = None;
    let says = |stage: &Stage, build| stage.approve("ben", build).unwrap_err();
    assert_eq!(says(&stage, "old"), NotApproved::NotAnOwner);
    stage.owners.push(person("ben"));
    assert_eq!(says(&stage, "old"), NotApproved::OwnWish);
    let by_olga = |build| stage.approve("olga", build).unwrap_err();
    assert_eq!(by_olga("old"), NotApproved::OtherBuild);
    assert_eq!(
        by_olga("steps"),
        NotApproved::NotWaiting(Sharing::InFactory)
    );
    stage.row("steps").sharing = Sharing::WaitingForOwner;
    assert_eq!(says(&stage, "steps"), NotApproved::OwnWish);
    let untested = stage.approve("olga", "steps");
    assert_eq!(untested, Err(NotApproved::NotTested));
}

/// A no gives nobody anything, so it needs no second person.
#[test]
fn an_owner_may_refuse_their_own_wish_but_not_an_old_build() {
    let mut stage = Stage::waiting();
    let no = |stage: &Stage, build| refuse(&click("ana", build), &stage.facts());
    assert_eq!(no(&stage, "steps"), Err(NotApproved::NotAnOwner));
    stage.owners.push(person("ana"));
    assert_eq!(no(&stage, "steps"), Ok(()));
    stage.wish.factory = None;
    assert_eq!(no(&stage, "steps"), Ok(()));
    assert_eq!(no(&stage, "old"), Err(NotApproved::OtherBuild));
}

#[test]
fn every_owner_can_take_an_approval_back_at_any_time() {
    let mut stage = Stage::waiting();
    stage.owners.push(person("ana"));
    stage.is_approved_by("olga");
    let back = |stage: &Stage, who, build| {
        let click = click(who, build);
        take_back(&click, &stage.owners, stage.approval.as_ref())
    };
    // Another owner than the one who approved, and one whose own wish it is.
    for owner in ["olga", "otto", "ana"] {
        assert_eq!(back(&stage, owner, "steps"), Ok(()));
    }
    let no_owner = Err(NotTakenBack::NotAnOwner);
    assert_eq!(back(&stage, "ben", "steps"), no_owner);
    let not_approved = Err(NotTakenBack::NotApproved);
    assert_eq!(back(&stage, "olga", "another build"), not_approved);
    stage.approval.as_mut().unwrap().taken_back = Some(at(3_000));
    assert_eq!(back(&stage, "olga", "steps"), not_approved);
    stage.approval = None;
    assert_eq!(back(&stage, "olga", "steps"), not_approved);
}

/// A crash can come between the two rows. Then nobody gets a shared machine, and the owner can approve again.
#[test]
fn without_its_approval_a_version_is_not_shared() {
    let mut stage = Stage::waiting();
    stage.is_approved_by("olga");
    let yes = stage.approval.clone().unwrap();
    let ended = Approval {
        taken_back: Some(at(3_000)),
        ..yes.clone()
    };
    let other = Approval {
        build: hash("steps, built again"),
        ..yes.clone()
    };
    for state in ALL_STATES {
        let row = stage.row("steps");
        row.sharing = state;
        // An approval alone shares nothing: this version may not have been through the factory.
        assert_eq!(stands(row, Some(&yes)), state);
        let is_shared = state == Sharing::Shared;
        let expected = if is_shared {
            Sharing::OwnerRefused
        } else {
            state
        };
        for approval in [None, Some(&ended), Some(&other)] {
            assert_eq!(stands(row, approval), expected, "{state:?}");
        }
        row.build = None;
        assert_eq!(stands(row, Some(&yes)), expected, "{state:?}");
        row.build = wish_of("steps", "ana").build;
    }

    stage.row("steps").sharing = Sharing::Shared;
    let again = Err(NotApproved::NotWaiting(Sharing::Shared));
    assert_eq!(stage.approve("otto", "steps").map(drop), again);
    stage.approval = Some(ended);
    assert!(stage.approve("otto", "steps").is_ok());
}

/// A changed build ends the approval: the new version is a candidate again, and the old yes doesn't cover it.
#[test]
fn a_new_build_needs_a_new_approval() {
    let mut stage = Stage::waiting();
    stage.is_approved_by("olga");
    stage.row("steps").sharing = Sharing::Shared;
    stage.is_built_again();
    let new = current(&stage.wish, &stage.versions).unwrap();
    assert_eq!(new.id, version("steps-2"));
    assert_eq!(stands(new, stage.approval.as_ref()), Sharing::Candidate);
    let lie = VersionRecord {
        sharing: Sharing::Shared,
        ..new.clone()
    };
    assert_eq!(stands(&lie, stage.approval.as_ref()), Sharing::OwnerRefused);

    // The factory passes it. The same owner approves again, with the new build on the page.
    stage.row("steps-2").sharing = Sharing::WaitingForOwner;
    stage.wish.factory = Some(all_passed(hash("steps-2")));
    let old_page = approve(&click("olga", "steps"), &stage.facts(), at(5));
    assert_eq!(old_page, Err(NotApproved::OtherBuild));
    assert!(stage.approve("olga", "steps-2").is_ok());
    // The old build can still be taken back: people whose new version failed may be on it.
    let old = take_back(
        &click("olga", "steps"),
        &stage.owners,
        stage.approval.as_ref(),
    );
    assert_eq!(old, Ok(()));
}

#[test]
fn the_current_version_is_the_newest_one_that_is_not_private() {
    let mut stage = Stage::waiting();
    let id = |stage: &Stage| current(&stage.wish, &stage.versions).map(|row| row.id.clone());
    assert_eq!(id(&stage), Some(version("steps")));
    stage.is_built_again();
    assert_eq!(id(&stage), Some(version("steps-2")));
    // An update is still testing it.
    stage.row("steps-2").sharing = Sharing::Private;
    assert_eq!(id(&stage), Some(version("steps")));
    // Newer ones of other families don't count.
    stage.versions.push(VersionRecord {
        sharing: Sharing::Shared,
        ..asked("other")
    });
    assert_eq!(id(&stage), Some(version("steps")));
    stage.row("steps").sharing = Sharing::Private;
    assert_eq!(id(&stage), None);
    let gone = stage.approve("olga", "steps");
    assert_eq!(gone, Err(NotApproved::OtherBuild));
}

/// The row is written as JSON.
#[test]
fn a_shared_wish_is_read_as_it_was_written() {
    let mut wish = Stage::waiting().wish;
    wish.joined.insert(person("dora"));
    let stored = serde_json::to_string(&wish).unwrap();
    assert!(stored.contains(r#""marker":"passed""#), "{stored}");
    assert_eq!(serde_json::from_str::<SharedWish>(&stored).unwrap(), wish);
}
