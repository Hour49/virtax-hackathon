//! An update runs through the map, wish by wish, up to the switch.

use crate::browser::Shown;
use crate::room::{
    MapRoom, Says, again, fork, has_tree, main_machine, marks, on, row, says, shared, stands,
    test_world, wish_says, without_build,
};
use crate::stage::play;
use serde_json::json;
use std::collections::BTreeSet;
use yours_core::ids::Hash;
use yours_core::machine::{MachineState, Purpose};
use yours_core::ports::ledger::Ledger;
use yours_core::serves::Serves;
use yours_core::version::{UpdateRecord, UpdateState, VersionRecord, VersionResult};
use yours_testkit::build::{built, release, update, version};
use yours_updates::plan::new_update;

const PASSED: Option<VersionResult> = Some(VersionResult::Passed);
const FAILED: Option<VersionResult> = Some(VersionResult::Failed);

/// `a`, and `b` that is built on it. Both have a new build, and only `a` passed.
async fn tested(state: UpdateState) -> MapRoom {
    let room = MapRoom::new().await;
    let (a, b) = (built("a"), on("b", "a"));
    let mut new_b = again(&b, "b-2");
    new_b.parent = yours_testkit::build::wish("a-2");
    for row in [&a, &b, &again(&a, "a-2"), &new_b] {
        room.adds(row).await;
    }
    room.updates(state, vec![stands("a", PASSED, 1), stands("b", FAILED, 3)])
        .await;
    room
}

#[test]
fn the_new_tree_is_there_only_until_the_switch() {
    play(async {
        let states = [
            (UpdateState::Planned, true),
            (UpdateState::Copied, true),
            (UpdateState::Migrated, true),
            (UpdateState::VersionsTested, true),
            (UpdateState::Ready, true),
            (UpdateState::Switching, true),
            (UpdateState::Done, false),
            (UpdateState::Stopped, false),
        ];
        let mut texts = BTreeSet::new();
        for (state, is_there) in states {
            let room = MapRoom::new().await;
            room.adds(&built("a")).await;
            room.updates(state, vec![]).await;
            let page = room.page().await;
            assert_eq!(has_tree(&page, "next"), is_there, "{state:?}");
            let text = says(&page, "[data-update]").unwrap();
            assert!(texts.insert(text), "{state:?} says the same as another one");
        }
        let page = MapRoom::new().await.page().await;
        assert!(!has_tree(&page, "next"));
        assert_eq!(says(&page, "[data-update]"), None);
    });
}

#[test]
fn an_update_that_is_cleared_up_is_over() {
    play(async {
        let room = MapRoom::new().await;
        let over = UpdateRecord {
            state: UpdateState::Migrated,
            cleared_up: true,
            ..new_update(update("old"), release("release-0"), release("release-9"))
        };
        room.ledger.save_update(&over).await.unwrap();
        let page = room.page().await;
        assert!(!has_tree(&page, "next"));
        assert!(!page.html.contains("release-9"));
        // The one that is going on counts, whatever the order is.
        room.updates(UpdateState::Migrated, vec![]).await;
        let page = room.page().await;
        let next = says(&page, "svg[data-map=\"next\"]").unwrap();
        assert!(next.contains("release-2"), "{next}");
    });
}

#[test]
fn each_result_is_shown_in_the_picture_and_in_words() {
    play(async {
        let results = [
            (None, 0, "waits"),
            (None, 1, "tested"),
            (PASSED, 1, "passed"),
            (FAILED, 3, "failed"),
            // Another try comes, so it is not lost yet.
            (FAILED, 1, "tested"),
            (Some(VersionResult::NeedsPerson), 1, "differs"),
            (Some(VersionResult::ParentFailed), 0, "parent-failed"),
            (Some(VersionResult::Unsure), 1, "unsure"),
        ];
        let mut texts = BTreeSet::new();
        for (result, tries, shown) in results {
            let room = MapRoom::new().await;
            room.adds(&built("a")).await;
            let all = vec![stands("a", result, tries)];
            room.updates(UpdateState::Migrated, all).await;
            let page = room.page().await;
            assert_eq!(marks(&page, "next")[&1].result, shown, "{result:?}");
            assert!(texts.insert(wish_says(&page, 1)), "{result:?}, {tries}");
        }
    });
}

const SAID_NO: &str = "it stays behind, because the owner said no";

fn nothing_proved() -> serde_json::Value {
    json!({ "own_check": "looks_different", "comparison": "passed" })
}

fn and_fails() -> serde_json::Value {
    json!({ "own_check": "looks_different", "owner_checks": "failed" })
}

fn page_differs() -> serde_json::Value {
    json!({ "own_check": "passed", "comparison": "looks_different" })
}

/// Wish `a` stands like this after this try, and its tests and the owner said this.
async fn after_a_try(
    number: u8,
    result: VersionResult,
    found: serde_json::Value,
    owner: Option<bool>,
) -> Shown {
    let new = json!({
        "version": "a-2",
        "build": Hash::of(b"a-2"),
        "found": found,
        "records_of": {},
        "owner": owner.map(|is_fine| json!({ "by": "teacher-1", "is_fine": is_fine })),
    });
    with_the_last_try(number, result, json!({ "built": new })).await
}

/// `last` as it stands in the ledger.
async fn with_the_last_try(number: u8, result: VersionResult, last: serde_json::Value) -> Shown {
    let room = MapRoom::new().await;
    room.adds(&built("a")).await;
    room.updates(
        UpdateState::Migrated,
        vec![stands("a", Some(result), number)],
    )
    .await;
    let tries = json!({ "parent": null, "number": number, "last": last });
    let row = json!({ "tries": tries, "old_version": null });
    let mut update = room.ledger.updates().await.unwrap().remove(0);
    let row = serde_json::from_value(row).unwrap();
    update.versions.insert(version("a"), row);
    room.ledger.save_update(&update).await.unwrap();
    room.page().await
}

/// A person decides, but no page looks different. Nothing on the map may say that one does.
#[test]
fn a_check_that_proves_nothing_is_not_a_page_that_looks_different() {
    play(async {
        for (comparison, differs) in [("passed", false), ("looks_different", true)] {
            let found = json!({ "own_check": "looks_different", "comparison": comparison });
            let page = after_a_try(1, VersionResult::NeedsPerson, found, None).await;
            let text = wish_says(&page, 1);
            assert!(text.contains("its check does not show whether"), "{text}");
            assert_eq!(text.contains("a page looks different"), differs, "{text}");
            assert_eq!(page.text().contains("looks different"), differs);
        }
    });
}

/// The question said that it is not built again then, and nothing shows that it does not work. After any other
/// failure, the next try comes as long as one is left.
#[test]
fn after_a_no_to_a_check_that_proves_nothing_no_other_try_is_announced() {
    play(async {
        for (found, owner, number, shown, words) in [
            (nothing_proved(), Some(false), 1, "failed", SAID_NO),
            (nothing_proved(), Some(false), 3, "failed", SAID_NO),
            // Somebody joined after the no.
            (and_fails(), Some(false), 1, "failed", SAID_NO),
            (and_fails(), None, 1, "tested", "built and tested again"),
            (and_fails(), None, 3, "failed", "it does not work"),
            (
                page_differs(),
                Some(false),
                1,
                "tested",
                "built and tested again",
            ),
            (page_differs(), Some(false), 3, "failed", "it does not work"),
        ] {
            let page = after_a_try(number, VersionResult::Failed, found, owner).await;
            assert_eq!(marks(&page, "next")[&1].result, shown);
            let text = wish_says(&page, 1);
            assert!(text.contains(words), "{words}: {text}");
            for other in [SAID_NO, "built and tested again", "it does not work"] {
                assert_eq!(text.contains(other), other == words, "{other}: {text}");
            }
        }
    });
}

/// Until the third try has a result of its own, the one before counts, and that one failed. The third can still pass.
#[test]
fn a_third_try_that_is_on_its_way_is_not_a_wish_that_does_not_work() {
    let nothing_failed_yet = json!({ "own_check": "passed", "comparison": "unsure" });
    let has_failed = json!({ "own_check": "failed" });
    let built = |found| {
        json!({ "built": {
            "version": "a-2", "build": Hash::of(b"a-2"), "found": found, "records_of": {}, "owner": null,
        } })
    };
    play(async move {
        for (last, shown, words) in [
            (json!("running"), "tested", "built and tested again"),
            (built(json!({})), "tested", "built and tested again"),
            (
                built(nothing_failed_yet),
                "tested",
                "built and tested again",
            ),
            (built(has_failed), "failed", "it does not work"),
            (json!("not_usable"), "failed", "it does not work"),
        ] {
            let page = with_the_last_try(3, VersionResult::Failed, last.clone()).await;
            assert_eq!(marks(&page, "next")[&1].result, shown, "{last}");
            let text = wish_says(&page, 1);
            assert!(text.contains(words), "{words}: {text}");
        }
    });
}

/// It can also wait for a person, or stay behind because of a no. Then nothing shows that it does not work.
#[test]
fn a_wish_whose_parent_gives_it_nothing_does_not_say_that_the_parent_does_not_work() {
    play(async {
        let room = MapRoom::new().await;
        room.adds(&built("a")).await;
        room.adds(&on("b", "a")).await;
        let twig = stands("b", Some(VersionResult::ParentFailed), 0);
        let all = vec![stands("a", Some(VersionResult::NeedsPerson), 1), twig];
        room.updates(UpdateState::Migrated, all).await;
        let page = room.page().await;
        let text = wish_says(&page, 2);
        assert!(
            text.contains("what it is built on does not come along"),
            "{text}"
        );
        let all = page.text();
        assert!(!all.contains("built on does not work"), "{all}");
        // The mark is explained in the same words.
        assert!(all.matches("built on does not come along").count() > 1);
    });
}

/// Nobody has shown that it works.
#[test]
fn after_a_yes_to_a_check_that_proves_nothing_it_comes_along_and_no_more_is_said() {
    play(async {
        for (found, words) in [
            (
                nothing_proved(),
                "it comes along, because the owner said yes",
            ),
            (page_differs(), "it works with the new release"),
        ] {
            let page = after_a_try(1, VersionResult::Passed, found, Some(true)).await;
            assert_eq!(marks(&page, "next")[&1].result, "passed");
            let text = wish_says(&page, 1);
            assert!(text.contains(words), "{words}: {text}");
            assert_eq!(
                text.contains("it works"),
                words.contains("it works"),
                "{text}"
            );
        }
    });
}

/// The same place in both trees: only so can everybody see which one is still missing.
#[test]
fn a_wish_has_the_same_place_and_number_in_both_trees() {
    play(async {
        let room = tested(UpdateState::Migrated).await;
        let page = room.page().await;
        let (now, next) = (marks(&page, "now"), marks(&page, "next"));
        assert_eq!(now.len(), 2);
        assert_eq!(next.len(), 2);
        for (number, mark) in &now {
            let twin = &next[number];
            assert_eq!((mark.x, mark.y), (twin.x, twin.y), "wish {number}");
            assert_eq!(mark.parent, twin.parent, "wish {number}");
        }
        assert_eq!(next[&1].result, "passed");
        assert_eq!(next[&2].result, "failed");
        // It says how many are through.
        let text = says(&page, "[data-update]").unwrap();
        assert!(text.contains("1 of 2"), "{text}");
    });
}

/// An earlier update left the twig `b` behind, so the old build of `a` is still there for it. This update tests both
/// builds of `a`, and people use the newer one. The results of both can come in any order.
async fn with_a_kept_build(
    state: UpdateState,
    kept: Option<VersionResult>,
    own: Option<VersionResult>,
) -> [MapRoom; 2] {
    let twig = stands("b", Some(VersionResult::ParentFailed), 0);
    let (kept, own) = (stands("a", kept, 3), stands("a-now", own, 3));
    let orders = [[kept.clone(), own.clone()], [own, kept]];
    let rooms = orders.map(async |results| {
        let room = MapRoom::new().await;
        let mut old = [built("a"), on("b", "a")];
        for build in old.iter_mut().filter_map(|row| row.build.as_mut()) {
            build.release = release("release-0");
        }
        let [a, b] = &old;
        let now = VersionRecord {
            id: version("a-now"),
            ..built("a")
        };
        for row in [a, b, &now, &again(a, "a-2"), &again(&now, "a-now-2")] {
            room.adds(row).await;
        }
        let results = results.into_iter().chain([twig.clone()]);
        room.updates(state, results.collect()).await;
        room
    });
    let [one, other] = rooms;
    [one.await, other.await]
}

#[test]
fn a_build_that_is_kept_for_a_twig_does_not_speak_for_its_wish() {
    play(async {
        for (kept, own, shown, through) in [
            (FAILED, PASSED, "passed", "1 of 2"),
            (PASSED, FAILED, "failed", "0 of 2"),
        ] {
            for room in with_a_kept_build(UpdateState::Migrated, kept, own).await {
                let page = room.page().await;
                let next = marks(&page, "next");
                assert_eq!(next.len(), 2);
                assert_eq!(next[&1].result, shown);
                assert_eq!(next[&2].result, "parent-failed");
                let text = says(&page, "[data-update]").unwrap();
                assert!(text.contains(through), "{text}");
            }
        }
    });
}

#[test]
fn nor_does_it_say_which_build_people_get_after_the_switch() {
    play(async {
        for (kept, own, gets) in [(FAILED, PASSED, "release-2"), (PASSED, FAILED, "release-1")] {
            for room in with_a_kept_build(UpdateState::Done, kept, own).await {
                room.is_live("release-2");
                let words = wish_says(&room.page().await, 1);
                assert!(words.contains(gets), "{words}");
            }
        }
    });
}

/// The new builds are in the ledger before the switch, and nobody uses them yet.
#[test]
fn a_new_build_is_no_second_wish() {
    play(async {
        for state in [
            UpdateState::Migrated,
            UpdateState::Switching,
            UpdateState::Stopped,
        ] {
            let page = tested(state).await.page().await;
            assert_eq!(marks(&page, "now").len(), 2, "{state:?}");
            assert!(!wish_says(&page, 1).contains("release-2"), "{state:?}");
        }
    });
}

/// `b` stays on its old build, because the new one failed. The ledger has both rows until the update is
/// cleared up.
#[test]
fn after_the_switch_each_wish_has_the_build_that_people_get() {
    play(async {
        let room = tested(UpdateState::Done).await;
        room.is_live("release-2");
        let page = room.page().await;
        let now = marks(&page, "now");
        assert_eq!(now.len(), 2);
        assert_eq!(now[&2].parent, "1");
        assert!(
            says(&page, "svg[data-map=\"now\"]")
                .unwrap()
                .contains("release-2")
        );
        let (a, b) = (wish_says(&page, 1), wish_says(&page, 2));
        assert!(a.contains("release-2") && !a.contains("release-1"), "{a}");
        assert!(b.contains("release-1"), "{b}");

        // Cleared up: the old build of `a` and the new one of `b` are gone.
        room.adds(&without_build(&built("a"))).await;
        room.adds(&without_build(&again(&on("b", "a"), "b-2")))
            .await;
        let over = UpdateRecord {
            state: UpdateState::Done,
            cleared_up: true,
            ..new_update(update("first"), release("release-1"), release("release-2"))
        };
        room.ledger.save_update(&over).await.unwrap();
        let page = room.page().await;
        assert_eq!(marks(&page, "now").len(), 2);
        assert!(wish_says(&page, 1).contains("release-2"));
        assert!(wish_says(&page, 2).contains("release-1"));
    });
}

#[test]
fn machines_of_the_tests_and_the_new_main_app_stand_at_the_new_tree() {
    play(async {
        let room = tested(UpdateState::Migrated).await;
        let version = version("a-2");
        let test = Purpose::App(Serves::Shared { version });
        for one in [
            fork("m-1", "a", MachineState::Sleeping),
            row("m-2", test_world(), test, MachineState::Running),
            main_machine("m-3", "release-1", MachineState::Running),
            main_machine("m-4", "release-2", MachineState::Starting),
        ] {
            room.adds_machine(&one).await;
        }
        let page = room.page().await;
        assert_eq!(marks(&page, "now")[&1].machines, ["asleep"]);
        assert_eq!(marks(&page, "next")[&1].machines, ["awake"]);
        let sun = |tree: &str| page.all(&format!("svg[data-map=\"{tree}\"]"), "data-main");
        assert_eq!(
            (sun("now"), sun("next")),
            (vec!["awake".to_owned()], vec!["moving".to_owned()])
        );
    });
}

/// Without an update, the test of a new wish belongs to the wish.
#[test]
fn a_machine_that_checks_a_wish_stands_at_the_wish() {
    play(async {
        let room = MapRoom::new().await;
        room.adds(&built("a")).await;
        let mut check = shared("m-1", "a", MachineState::Running);
        check.world = test_world();
        room.adds_machine(&check).await;
        let page = room.page().await;
        assert_eq!(marks(&page, "now")[&1].machines, ["awake"]);
        assert_ne!(
            wish_says(&page, 1),
            {
                room.adds_machine(&shared("m-1", "a", MachineState::Running))
                    .await;
                wish_says(&room.page().await, 1)
            },
            "the words don't say that it is a test"
        );
    });
}

#[test]
fn results_that_cannot_be_read_are_unknown_and_not_waiting() {
    play(async {
        let mut texts = BTreeSet::new();
        let waiting = MapRoom::new().await;
        waiting.adds(&built("a")).await;
        waiting
            .updates(UpdateState::Migrated, vec![stands("a", None, 0)])
            .await;
        texts.insert(waiting.page().await.text());
        *waiting.script.results.lock().unwrap() = Says::Fails;
        let page = waiting.page().await;
        assert!(has_tree(&page, "next"));
        assert!(marks(&page, "next").is_empty());
        assert_eq!(marks(&page, "now").len(), 1);
        let text = says(&page, "[data-update]").unwrap();
        assert!(!text.contains(" of 0") && !text.contains("0 of"), "{text}");
        assert!(texts.insert(page.text()));
        // Nor does it look as if there were no versions.
        *waiting.script.results.lock().unwrap() = Says::This(vec![]);
        let none = says(&waiting.page().await, "[data-update]").unwrap();
        assert_ne!(text, none);
    });
}

/// During the switch, the live database can hold the answer back. Nobody may conclude it from the update.
#[test]
fn a_live_release_without_an_answer_is_unknown() {
    play(async {
        for live in [Says::Fails, Says::Hangs] {
            let room = tested(UpdateState::Switching).await;
            *room.script.live.lock().unwrap() = live;
            let page = room.page().await;
            let sun = says(&page, "svg[data-map=\"now\"]").unwrap();
            assert!(!sun.contains("release-"), "{sun}");
            assert!(says(&page, "#main-app").unwrap().contains("unknown"));
            assert_eq!(marks(&page, "now").len(), 2);
        }
    });
}
