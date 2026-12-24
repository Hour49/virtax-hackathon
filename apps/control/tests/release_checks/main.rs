//! The owner's checks of our two releases, on the real class app in containers (spec 05, "The releases of the
//! class app"). `releases/test` starts it. The visits, the access check, the data endpoint, the check runner
//! the test of an old version, the recorder and the comparison are the real ones. virtax and the database are fakes.
#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

mod facts;
#[allow(dead_code)]
#[path = "../../../../crates/updates/tests/run/outside.rs"]
mod outside;
mod recorded;
mod stage;
mod wire;

use stage::{Breaks, NEW, OLD, Stage, role_of};
use std::collections::BTreeSet;
use yours_core::version::OldVersionSafety;
use yours_testkit::school::School;

/// What each release has, by who may open it.
const PAGES: [(&str, &str); 14] = [
    ("pupil", "/"),
    ("pupil", "/assignments"),
    ("pupil", "/assignment"),
    ("pupil", "/messages"),
    ("teacher", "/"),
    ("teacher", "/assignments"),
    ("teacher", "/assignment"),
    ("teacher", "/submissions"),
    ("teacher", "/new-assignment"),
    ("teacher", "/messages"),
    ("parent", "/"),
    ("parent", "/assignments"),
    ("parent", "/assignment"),
    ("parent", "/messages"),
];
const ONLY_NEW: [(&str, &str); 3] = [
    ("pupil", "/upcoming"),
    ("teacher", "/upcoming"),
    ("parent", "/upcoming"),
];
const SAVES: [(&str, &str); 4] = [
    ("teacher", "/new-assignment"),
    ("pupil", "/assignment"),
    ("pupil", "/messages"),
    ("teacher", "/messages"),
];

fn pages_of(release: &str) -> Vec<(&'static str, &'static str)> {
    let more: &[_] = if release == NEW { &ONLY_NEW } else { &[] };
    [&PAGES[..], more].concat()
}

#[tokio::test]
#[ignore = "needs the class app in containers: releases/test"]
async fn each_release_passes_its_own_checks() {
    for release in [OLD, NEW] {
        let stage = Stage::new().await;
        assert_eq!(stage.fails(release, Breaks::Nothing).await, None);
        // Otherwise the checks of a wish or of the other release may have handed in the same work before.
        let mut handed_in = 0;
        for (who, path) in stage.sent() {
            if path.starts_with("/assignment?") {
                let number: u64 = path.rsplit_once('=').unwrap().1.parse().unwrap();
                assert!(
                    number > 8,
                    "{who} hands in work for {path}, which is in the test school"
                );
                handed_in += 1;
            }
        }
        assert!(handed_in > 0);
        let sent = stage.sent();
        let sent = sent
            .iter()
            .map(|(who, path)| (role_of(who), path.split('?').next().unwrap()));
        assert_eq!(
            sent.collect::<BTreeSet<_>>(),
            BTreeSet::from(SAVES),
            "{release}"
        );
    }
}

/// The live database of the demo begins with another school. If a check failed there, no update could begin.
#[tokio::test]
#[ignore = "needs the class app in containers: releases/test"]
async fn each_release_passes_its_own_checks_in_the_school_of_the_demo() {
    for release in [OLD, NEW] {
        let stage = Stage::in_school(School::for_the_demo()).await;
        assert_eq!(stage.fails(release, Breaks::Nothing).await, None);
    }
}

#[tokio::test]
#[ignore = "needs the class app in containers: releases/test"]
async fn a_page_with_nothing_on_it_is_noticed() {
    let mut unnoticed = Vec::new();
    for release in [OLD, NEW] {
        for (role, path) in pages_of(release) {
            let stage = Stage::new().await;
            if stage
                .fails(release, Breaks::Empties(role, path))
                .await
                .is_none()
            {
                unnoticed.push((release, role, path));
            }
        }
    }
    assert_eq!(unnoticed, []);
}

/// The app says that it is saved, and it is not.
#[tokio::test]
#[ignore = "needs the class app in containers: releases/test"]
async fn a_save_that_does_not_happen_is_noticed() {
    let mut unnoticed = Vec::new();
    for release in [OLD, NEW] {
        for (role, path) in SAVES {
            let stage = Stage::new().await;
            if stage
                .fails(release, Breaks::Loses(role, path))
                .await
                .is_none()
            {
                unnoticed.push((release, role, path));
            }
        }
    }
    assert_eq!(unnoticed, []);
}

/// In the first release, a parent reads what the child writes. In the second one, the pupil can choose.
#[tokio::test]
#[ignore = "needs the class app in containers: releases/test"]
async fn a_broken_promise_about_who_reads_a_message_is_noticed() {
    for (release, breaks) in [
        (OLD, Breaks::HidesTheChildsMessages),
        (NEW, Breaks::HidesTheChildsMessages),
        (NEW, Breaks::ForgetsTheChoice),
    ] {
        let stage = Stage::new().await;
        let fails = stage.fails(release, breaks).await;
        assert!(fails.is_some(), "{release}: {breaks:?}");
    }
}

/// The normal app of the first release takes the place of an old version. So the checks of both releases run in
/// one database in both orders, and both apps show the same texts to the same people.
#[tokio::test]
#[ignore = "needs the class app in containers: releases/test"]
async fn the_first_release_still_works_beside_the_second_one() {
    let stage = Stage::new().await;
    let ended = stage.old_with_new().await;
    assert_eq!(ended, Ok(Some(OldVersionSafety::Safe)));
}
