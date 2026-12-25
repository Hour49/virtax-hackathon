//! What the tests with the whole page (`tests/manage_tree`) don't reach.

use super::{Way, of, picture};
use crate::manage::map::meaning;
use crate::manage::map::read::Facts;
use std::collections::BTreeMap;
use yours_core::ids::{BuildHash, Hash, VersionId};
use yours_core::serves::AppVersion;
use yours_core::text::Text;
use yours_core::version::{
    Candidate, How, NotSeen, Part, TestedVersion, Tries, Try, UpdateRecord, UpdateState, Verdict,
    VersionRecord, VersionResult,
};
use yours_testkit::build::{built, release, school_time, update, version, wish};
use yours_updates::plan::new_update;
use yours_updates::run::Stands;

fn hash(id: &str) -> BuildHash {
    BuildHash(Hash::of(id.as_bytes()))
}

/// Every part of the test passed.
fn came(new: &str, how: How) -> TestedVersion {
    let parts = [Part::OwnCheck, Part::OwnerChecks, Part::Comparison];
    let new = Candidate {
        version: version(new),
        build: hash(new),
        how: Some(how),
        found: parts.map(|part| (part, Verdict::Passed)).into(),
        records_of: BTreeMap::new(),
        had_in_the_copy: BTreeMap::new(),
        owner: None,
        not_seen: NotSeen::default(),
    };
    TestedVersion {
        tries: Some(Tries {
            parent: None,
            number: 1,
            last: Try::Built(new),
        }),
        ..TestedVersion::default()
    }
}

fn went(to: u8, state: UpdateState, rows: Vec<(&str, TestedVersion)>) -> UpdateRecord {
    let from = release(&format!("release-{}", to - 1));
    let id = update(&format!("update-{to}"));
    let rows = rows.into_iter().map(|(old, row)| (version(old), row));
    UpdateRecord {
        state,
        cleared_up: state == UpdateState::Done,
        versions: rows.collect(),
        ..new_update(id, from, release(&format!("release-{to}")))
    }
}

/// Wish `a`, in this build for this release.
fn build(id: &str, for_release: &str) -> VersionRecord {
    let mut row = VersionRecord {
        family: built("a").family,
        ..built(id)
    };
    if let Some(build) = &mut row.build {
        build.release = release(for_release);
    }
    row
}

fn stands(id: &str, result: VersionResult) -> Stands {
    Stands {
        version: version(id),
        result: Some(result),
        tries: 3,
        failures: BTreeMap::new(),
        not_seen: NotSeen::default(),
        asks: None,
    }
}

fn facts(versions: Vec<VersionRecord>, updates: Vec<UpdateRecord>) -> Facts {
    Facts {
        versions,
        machines: vec![],
        update: updates.iter().find(|one| !one.cleared_up).cloned(),
        updates,
        results: Some(vec![]),
        live: Some(release("release-1")),
        room: None,
        people: Some(vec![]),
        now: school_time(),
    }
}

fn ways(facts: &Facts) -> Vec<Vec<Way>> {
    let map = meaning::of(facts);
    let tree = of(facts, &map, &Default::default());
    let branches = tree.branches.iter();
    let ways = branches.map(|one| one.signs.iter().map(|sign| sign.way).collect());
    ways.collect()
}

/// `a-kept-2` is the old build of the wish, which was carried over for a twig that stayed behind. The level that
/// grows has a result for each of them, and only that of the wish belongs on its branch.
#[test]
fn a_build_that_is_kept_for_a_twig_does_not_speak_for_the_wish_while_an_update_is_going_on() {
    let versions = vec![
        build("a", "release-1"),
        build("a-2", "release-2"),
        build("a-3", "release-3"),
        build("a-kept-3", "release-3"),
    ];
    let updates = vec![
        went(
            2,
            UpdateState::Done,
            vec![("a", came("a-2", How::CarriedOver))],
        ),
        went(
            3,
            UpdateState::Done,
            vec![
                ("a", came("a-kept-3", How::CarriedOver)),
                ("a-2", came("a-3", How::Rebuilt)),
            ],
        ),
        went(
            4,
            UpdateState::Migrated,
            vec![("a-3", came("a-4", How::CarriedOver))],
        ),
    ];
    let facts = Facts {
        results: Some(vec![
            stands("a-kept-3", VersionResult::Failed),
            stands("a-3", VersionResult::Passed),
        ]),
        ..facts(versions, updates)
    };
    let past = [Way::Made, Way::Itself, Way::Ai(1), Way::Itself];
    assert_eq!(ways(&facts), [past]);
}

/// 12 wishes with these words, the drawing for a laptop.
fn middle(words: &str) -> String {
    let named = |nth| VersionRecord {
        words: Text::new(words).unwrap(),
        ..build(&format!("wish-{nth}"), "release-1")
    };
    let facts = facts((10..22).map(named).collect(), vec![]);
    let map = meaning::of(&facts);
    let page = picture::sky(&of(&facts, &map, &Default::default()), true);
    let (_, view) = page.split_once("data-tree=\"middle\" viewBox=\"").unwrap();
    view.split_once('"').unwrap().0.to_owned()
}

/// `evidence/browser/tree.js` looks at the letters themselves. How wide they are isn't known here.
#[test]
fn a_drawing_gets_wider_when_its_words_need_more_than_the_margin() {
    assert_eq!(middle("Show it"), "0 0 1200 660");
    // A word that is longer than a line stays whole.
    let view = middle("Donaudampfschifffahrtsgesellschaftskapitaen");
    let view: Vec<f64> = view.split(' ').map(|one| one.parse().unwrap()).collect();
    let [left, _, wide, high] = view[..] else {
        panic!("{view:?}")
    };
    assert!(left < 0.0, "{view:?}");
    assert_eq!((wide, high), (1200.0 - 2.0 * left, 660.0));
}

/// One damaged row must not change what the tree says about all other wishes.
#[test]
fn wishes_that_are_built_on_each_other_in_a_circle_damage_only_themselves() {
    let on = |id: &str, parent: &VersionId| VersionRecord {
        parent: AppVersion::Wish(parent.clone()),
        ..built(id)
    };
    let versions = vec![
        on("x", &version("y")),
        VersionRecord {
            parent: wish("x"),
            ..built("y")
        },
        built("a"),
    ];
    let rows = ["x", "y", "a"];
    let rows = rows.map(|id| (id, came(&format!("{id}-2"), How::CarriedOver)));
    let facts = facts(versions, vec![went(2, UpdateState::Done, rows.into())]);
    let ways = ways(&facts);
    assert_eq!(ways[2], [Way::Made, Way::Itself]);
    assert!(ways[..2].iter().all(|ways| !ways[1].is_there()));
}
