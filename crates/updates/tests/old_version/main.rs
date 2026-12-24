//! Does an old version still work with the new data, beside the new app (spec 05, "Is the old version
//! still safe?")?
#![allow(
    dead_code,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

mod checks;
mod ours;
#[macro_use]
#[path = "../run/outside.rs"]
mod outside;
mod stage;
mod texts;

use stage::{ALL_PEOPLE, App, Did, OLD_CHECKS, Stage, What};
use std::collections::BTreeSet;
use yours_core::ports::updates::ReleaseError;
use yours_core::version::OldVersionSafety::{Safe, Unsafe};

/// Everybody of the checks was seen in both apps.
fn all_looked(did: &[Did]) -> bool {
    let looks = did.iter().filter_map(|one| match one.what {
        What::Look { who } => Some((one.app, who)),
        What::Check { .. } => None,
    });
    let looks: BTreeSet<_> = looks.collect();
    let all = ALL_PEOPLE.iter();
    let all = all.flat_map(|who| [(App::Old, *who), (App::New, *who)]);
    all.collect::<BTreeSet<_>>().is_subset(&looks)
}

/// The checks in these pieces of work, each once, whatever their order is.
fn checks(did: &[Did]) -> Vec<(App, &'static str)> {
    let checks = did.iter().filter_map(|one| match one.what {
        What::Check { name } => Some((one.app, name)),
        What::Look { .. } => None,
    });
    let mut checks: Vec<_> = checks.collect();
    checks.sort_unstable();
    checks
}

/// The stage looks at each world itself: the new data, the open gate, who uses what, and that no other
/// world is there.
#[test]
fn a_version_that_works_is_safe_after_two_halves() {
    let stage = Stage::new(|_| {});
    assert_eq!(stage.answer(), Ok(Some(Safe)));
    let did = stage.did();
    let halves: BTreeSet<_> = did.iter().map(|one| one.half).collect();
    assert_eq!(halves, BTreeSet::from([0, 1]));

    let mut old = OLD_CHECKS.map(|name| (App::Old, name));
    old.sort_unstable();
    let new = [(App::New, "/owner-new")];
    for (half, first) in [(0, App::Old), (1, App::New)] {
        let did: Vec<_> = did.iter().filter(|one| one.half == half).cloned().collect();
        let is_check = |one: &Did, by_first: bool| {
            matches!(one.what, What::Check { .. }) && (one.app == first) == by_first
        };
        let begins = did.iter().position(|one| is_check(one, true)).unwrap();
        let first_ends = did.iter().rposition(|one| is_check(one, true)).unwrap();
        let second = did.iter().position(|one| is_check(one, false)).unwrap();
        assert!(first_ends < second, "half {half}: one app after the other");
        let (of_first, of_second): (&[_], &[_]) = if half == 0 {
            (&old, &new)
        } else {
            (&new, &old)
        };
        assert_eq!(checks(&did[..second]), of_first);
        assert_eq!(checks(&did[second..]), of_second);
        assert!(
            all_looked(&did[first_ends..second]),
            "half {half}: between them"
        );
        if half == 0 {
            assert!(all_looked(&did[..begins]), "before anything is typed");
        }
    }
}

/// Then it can't work, or nobody can say what it has to do. It costs no machine.
#[test]
fn without_its_contract_or_its_release_it_is_unsafe_at_once() {
    let no_longer_kept = Stage::new(|plan| plan.keeps.clear());
    let release_is_gone = Stage::new(|plan| plan.old_release_is_there = false);
    for stage in [no_longer_kept, release_is_gone] {
        assert_eq!(stage.answer(), Ok(Some(Unsafe)));
        assert!(!stage.calls().contains(&"copy_world".to_owned()));
    }
    let the_same_contract = Stage::new(|plan| {
        plan.keeps.clear();
        plan.new_contract = 1;
    });
    assert_eq!(the_same_contract.answer(), Ok(Some(Safe)));
}

/// We can repair that, so it says nothing about the version.
#[test]
fn a_release_that_cannot_be_read_is_our_own_failure() {
    let why = || "planned".to_owned();
    for error in [
        ReleaseError::Failed { why: why() },
        ReleaseError::Damaged { why: why() },
    ] {
        let stage = Stage::new(|_| {});
        stage.releases.faults.next((), error);
        stage.assert_ours();
    }
}
