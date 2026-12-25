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
use yours_core::formats::class_app_v1::MOST_ITEMS;
use yours_core::text::Text;
use yours_core::time::TextTime;
use yours_core::version::OldVersionSafety;
use yours_testkit::build::person;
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

/// The links of the menu, by their pages.
const MENU: [(&str, &str); 5] = [
    ("/assignments", "Assignments"),
    ("/upcoming", "Upcoming work"),
    ("/submissions", "Submissions"),
    ("/new-assignment", "New assignment"),
    ("/messages", "Messages"),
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

/// The last message of the school once more, with another writer and text, and as many seconds after the time of the
/// test school as it says. In a live school, everything is written after that time.
fn writes(school: &mut School, from: &str, to: &str, text: &str, later: u64) {
    let mut one = school.messages.last().unwrap().clone();
    one.id = (u64::from(one.id) + 1).try_into().unwrap();
    (one.from, one.to) = (person(from), person(to));
    one.about_pupil = person("pupil-5");
    one.text = Text::new(text).unwrap();
    one.sent_at = TextTime(school.now.0.plus(later));
    school.messages.push(one);
}

/// The sentence of our own check that must not be there. The repository is public, so everybody knows it.
#[tokio::test]
#[ignore = "needs the class app in containers: releases/test"]
async fn one_message_stops_no_update() {
    let mut school = School::invented();
    let text = "I am worried about speaking in front of everyone.";
    writes(&mut school, "pupil-5", "teacher-2", text, 86_400);
    assert_eq!(Stage::update_fails(NEW, school).await, None);
}

/// Nobody means any harm here: both have written as much as anybody may in one day.
#[tokio::test]
#[ignore = "needs the class app in containers: releases/test"]
async fn fifty_messages_stop_no_update() {
    let mut school = School::invented();
    for number in 0..50 {
        let later = 86_400 + number;
        writes(&mut school, "pupil-5", "teacher-2", "Good morning.", later);
        writes(&mut school, "teacher-2", "pupil-5", "Good morning.", later);
    }
    assert_eq!(Stage::update_fails(NEW, school).await, None);
}

/// The list of tasks has a link for each, with its title.
#[tokio::test]
#[ignore = "needs the class app in containers: releases/test"]
async fn a_task_with_the_name_of_a_page_stops_no_update() {
    let mut school = School::invented();
    for (of, title) in (0..2).flat_map(|of| MENU.map(|(_, title)| (of, title))) {
        let last = school.assignments.last().unwrap().id;
        let of_class = ["class-7a", "class-7b"][of];
        let mut its = school.assignments.iter();
        let its = its.find(|one| one.class.as_str() == of_class);
        let mut task = its.unwrap().clone();
        task.id = (u64::from(last) + 1).try_into().unwrap();
        task.title = Text::new(title).unwrap();
        school.assignments.push(task);
    }
    assert_eq!(Stage::update_fails(NEW, school).await, None);
}

/// A teacher has one hand-in more than a list may have, so the whole list is refused. Nobody means any harm: two classes
/// of 25 pupils are there after 21 tasks.
#[tokio::test]
#[ignore = "needs the class app in containers: releases/test"]
async fn more_hand_ins_than_a_list_may_have_stop_no_update() {
    let mut school = School::invented();
    let mut classes = school.classes.iter();
    let class = classes.find(|class| class.id.as_str() == "class-7a");
    let pupils = class.unwrap().pupils.clone();
    let (task, hand_in) = (school.assignments[0].clone(), school.submissions[0].clone());
    while school.submissions.len() <= MOST_ITEMS {
        let mut next = task.clone();
        next.id = (u64::from(school.assignments.last().unwrap().id) + 1)
            .try_into()
            .unwrap();
        for pupil in &pupils {
            let mut one = hand_in.clone();
            one.id = (u64::from(school.submissions.last().unwrap().id) + 1)
                .try_into()
                .unwrap();
            (one.assignment, one.pupil) = (next.id, pupil.clone());
            school.submissions.push(one);
        }
        school.assignments.push(next);
    }
    for release in [OLD, NEW] {
        let fails = Stage::update_fails(release, school.clone()).await;
        assert_eq!(fails, None, "{release}");
    }
}

/// As a wrong database change would leave them. The comparison takes that for what the release does, so nothing else
/// notices it.
#[tokio::test]
#[ignore = "needs the class app in containers: releases/test"]
async fn old_rows_that_a_database_change_spoils_stop_the_update() {
    type Spoils = fn(&mut School);
    let spoils: [(&str, Spoils); 4] = [
        ("a message", |school| {
            school.messages[0].text = Text::new("?").unwrap();
        }),
        ("a title", |school| {
            school.assignments[0].title = Text::new("?").unwrap();
        }),
        ("a hand-in", |school| {
            school.submissions[0].work = Text::new("?").unwrap();
        }),
        ("all messages", |school| school.messages.clear()),
    ];
    let mut unnoticed = Vec::new();
    for (what, spoil) in spoils {
        let mut school = School::invented();
        spoil(&mut school);
        if Stage::update_fails(NEW, school).await.is_none() {
            unnoticed.push(what);
        }
    }
    assert_eq!(unnoticed, [""; 0]);
}

/// The check that reads live data may not follow a link by its text. So another one has to look at the menu.
#[tokio::test]
#[ignore = "needs the class app in containers: releases/test"]
async fn a_link_that_the_menu_has_lost_is_noticed() {
    let mut unnoticed = Vec::new();
    for release in [OLD, NEW] {
        for (path, link) in MENU {
            let pages = pages_of(release).into_iter();
            for (role, _) in pages.filter(|(_, page)| *page == path) {
                let stage = Stage::new().await;
                let breaks = Breaks::HidesLink(role, link);
                if stage.fails(release, breaks).await.is_none() {
                    unnoticed.push((release, role, link));
                }
            }
        }
    }
    assert_eq!(unnoticed, []);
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
