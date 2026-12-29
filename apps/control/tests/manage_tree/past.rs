//! What the updates that are done did with each wish.

use crate::room::{MapRoom, Says, fork, number, on, says, wish_says, without_build};
use crate::stage::play;
use crate::wood::{Came, branches, build_of, by_itself, by_the_ai, failed, levels, without_a_try};
use std::collections::BTreeMap;
use yours_core::machine::MachineState;
use yours_core::ports::versions::LastFailure;
use yours_core::version::{UpdateState, VersionRecord, WishState};
use yours_testkit::build::{built, wish};

/// The past of wish 1 after one update to `release-2`, and its item in words.
async fn after(row: yours_core::version::TestedVersion) -> (String, String) {
    let room = MapRoom::new().await;
    room.adds(&built("a")).await;
    room.went_to(2, vec![("a", row)]).await;
    room.is_live("release-2");
    let page = room.tree().await;
    (branches(&page)[&1].past(), wish_says(&page, 1))
}

#[test]
fn before_any_update_there_is_one_level() {
    play(async {
        let room = MapRoom::new().await;
        let page = room.tree().await;
        assert_eq!(levels(&page), ["release-1 live"]);
        assert!(branches(&page).is_empty());
        assert!(says(&page, "#main-app").unwrap().contains("release-1"));

        room.adds(&built("a")).await;
        let page = room.tree().await;
        assert_eq!(branches(&page)[&1].past(), "release-1 made");
        assert!(wish_says(&page, 1).contains("Made on release-1."));
        assert_eq!(number(&page, "self").unwrap(), "0");
    });
}

/// The film: one update, and each of the three wishes comes through it in another way.
#[test]
fn three_wishes_and_one_update() {
    play(async {
        let room = MapRoom::new().await;
        for id in ["list", "steps", "count"] {
            room.adds(&built(id)).await;
        }
        for (of, id) in [("list", "list-2"), ("count", "count-2")] {
            room.adds(&build_of(of, id, "release-2")).await;
        }
        let rows = vec![
            ("list", by_the_ai(1).row("list", "list-2")),
            ("steps", failed(true).row("steps", "steps-2")),
            ("count", by_itself().row("count", "count-2")),
        ];
        room.went_to(2, rows).await;
        room.is_live("release-2");

        let page = room.tree().await;
        assert_eq!(levels(&page), ["release-1 past", "release-2 live"]);
        let found = branches(&page);
        assert_eq!(found[&1].past(), "release-1 made, release-2 ai 1");
        assert_eq!(found[&2].past(), "release-1 made, release-2 old");
        assert_eq!(found[&3].past(), "release-1 made, release-2 self");
        assert!(wish_says(&page, 1).contains("release-2: rebuilt by the AI, 1st try."));
        let stays = "release-2: kept the old version, because it did not work in our tests.";
        assert!(wish_says(&page, 2).contains(stays));
        assert!(wish_says(&page, 3).contains("release-2: came along by itself."));
        for (name, is) in [
            ("wishes", "3"),
            ("self", "1"),
            ("ai", "1"),
            ("old", "1"),
            ("main", "0"),
        ] {
            assert_eq!(number(&page, name).unwrap(), is, "{name}");
        }
        assert_eq!(number(&page, "along"), None, "it did not happen");
    });
}

/// Why each of the first tries did not pass.
fn did_not_pass(tries: u8) -> BTreeMap<u8, LastFailure> {
    let why = "it saves something else".to_owned();
    let all = (1..=tries).map(|number| (number, LastFailure::OtherTest { why: why.clone() }));
    all.collect()
}

/// Each try that did not pass is a dead twig, also if the wish came along later. Nothing is there without one.
#[test]
fn every_try_that_did_not_pass_is_shown() {
    play(async {
        let stopped = |came: Came, tries: u8| {
            let mut row = came.row("a", "a-2");
            row.failures = did_not_pass(tries);
            row
        };
        for (came, tries, words) in [
            (by_itself(), 0, "came along by itself."),
            (by_the_ai(2), 1, "2nd try. 1 try did not pass."),
            (by_the_ai(3), 2, "3rd try. 2 tries did not pass."),
            (failed(true), 3, "in our tests. 3 tries did not pass."),
        ] {
            let room = MapRoom::new().await;
            room.adds(&built("a")).await;
            room.went_to(2, vec![("a", stopped(came, tries))]).await;
            room.is_live("release-2");
            let page = room.tree().await;
            // Each of the three drawings has them.
            let twigs = page.html.matches("data-stopped=").count();
            assert_eq!(twigs, usize::from(tries) * 3);
            let has_key = page.html.contains("a try that did not pass</li>");
            assert_eq!(has_key, tries > 0);
            let said = wish_says(&page, 1);
            assert!(said.contains(words), "{said}");
            assert_eq!(said.contains("did not pass."), tries > 0);
        }
    });
}

/// The ledger can keep a failure of a try that has passed in the end: after a no and a yes of the owner, or if somebody
/// whose records were not found has left the version.
#[test]
fn the_try_that_passed_in_the_end_has_no_cross() {
    play(async {
        for (tries, words) in [(1, "1st try."), (2, "2nd try. 1 try did not pass.")] {
            let mut row = by_the_ai(tries).row("a", "a-2");
            row.failures = did_not_pass(tries);
            let room = MapRoom::new().await;
            room.adds(&built("a")).await;
            room.went_to(2, vec![("a", row)]).await;
            room.is_live("release-2");
            let page = room.tree().await;
            let before = usize::from(tries) - 1;
            assert_eq!(page.html.matches("data-stopped=").count(), before * 3);
            let said = wish_says(&page, 1);
            assert!(said.contains(words), "{said}");
            assert_eq!(said.contains("did not pass."), before > 0, "{said}");
        }
    });
}

/// With more wishes, a cross would stand on the branch of another one.
#[test]
fn above_twelve_wishes_only_the_words_say_what_did_not_pass() {
    play(async {
        for (wishes, has_twigs) in [(12, true), (13, false)] {
            let room = MapRoom::new().await;
            let ids: Vec<_> = (1..=wishes).map(|one| format!("w{one}")).collect();
            let mut rows = vec![];
            for id in &ids {
                room.adds(&built(id)).await;
                let mut row = by_the_ai(2).row(id, &format!("{id}-2"));
                row.failures = did_not_pass(1);
                rows.push((id.as_str(), row));
            }
            room.went_to(2, rows).await;
            room.is_live("release-2");
            let page = room.tree().await;
            assert_eq!(page.html.contains("data-stopped="), has_twigs, "{wishes}");
            let has_key = page.html.contains("a try that did not pass</li>");
            assert_eq!(has_key, has_twigs, "{wishes}");
            assert!(wish_says(&page, 1).contains("1 try did not pass."));
        }
    });
}

/// The first try can be both, and only the row knows it. The second and third one always ask the AI.
#[test]
fn what_nobody_wrote_down_is_not_guessed() {
    play(async {
        let old_row = |tries| Came {
            how: None,
            ..by_the_ai(tries)
        };
        let (past, words) = after(old_row(1).row("a", "a-2")).await;
        assert_eq!(past, "release-1 made, release-2 along");
        assert!(words.contains("release-2: came along. Nobody wrote down how."));
        for (tries, name) in [(2, "2nd"), (3, "3rd")] {
            let (past, words) = after(old_row(tries).row("a", "a-2")).await;
            assert_eq!(past, format!("release-1 made, release-2 ai {tries}"));
            assert!(words.contains(&format!("rebuilt by the AI, {name} try.")));
        }
    });
}

#[test]
fn whoever_stays_behind_hears_the_same_reason_as_in_the_bar() {
    play(async {
        let did_not = "it did not work in our tests";
        let differs = "a page of it looks different";
        let not_sure = "we could not test it completely";
        let but = |part, verdict| Came {
            but: vec![(part, verdict)],
            ..by_itself()
        };
        let records = |records| Came {
            records,
            ..by_itself()
        };
        let cases = [
            (failed(false).row_without_a_build("a"), did_not),
            (but("own_check", "failed").row("a", "a-2"), did_not),
            (but("owner_checks", "failed").row("a", "a-2"), did_not),
            (records("failed").row("a", "a-2"), did_not),
            (
                but("comparison", "looks_different").row("a", "a-2"),
                differs,
            ),
            (but("own_check", "unsure").row("a", "a-2"), not_sure),
            (records("unsure").row("a", "a-2"), not_sure),
            (
                without_a_try("a", false),
                "it is built on another version that could not come along",
            ),
        ];
        for (row, why) in cases {
            let is_safe = |is_safe| {
                let mut row = row.clone();
                row.old_version = without_a_try("a", is_safe).old_version;
                row
            };
            let (past, words) = after(is_safe(true)).await;
            assert_eq!(past, "release-1 made, release-2 old", "{why}");
            let kept = format!("release-2: kept the old version, because {why}.");
            assert!(words.contains(&kept), "{words}");
            // Not tested counts as unsafe.
            let not_tested = yours_core::version::TestedVersion {
                old_version: None,
                ..row.clone()
            };
            for row in [is_safe(false), not_tested] {
                let (past, words) = after(row).await;
                assert_eq!(past, "release-1 made, release-2 main", "{why}");
                let normal = format!("release-2: the normal app for now, because {why}.");
                assert!(words.contains(&normal), "{words}");
            }
        }
    });
}

#[test]
fn a_page_that_looks_different_came_along_if_the_owner_said_yes() {
    play(async {
        for (owner, way) in [(Some(true), "self"), (Some(false), "old"), (None, "old")] {
            let row = Came {
                but: vec![("comparison", "looks_different")],
                owner,
                old_is_safe: Some(true),
                ..by_itself()
            };
            let (past, _) = after(row.row("a", "a-2")).await;
            assert_eq!(
                past,
                format!("release-1 made, release-2 {way}"),
                "{owner:?}"
            );
        }
    });
}

/// When an update is cleared up, the old rows lose their build. The past must not go with it.
#[test]
fn three_updates_later_everything_is_still_there() {
    play(async {
        let room = MapRoom::new().await;
        for (id, release) in [
            ("a", "release-1"),
            ("a-2", "release-2"),
            ("a-3", "release-3"),
        ] {
            room.adds(&without_build(&build_of("a", id, release))).await;
        }
        room.adds(&build_of("a", "a-4", "release-4")).await;
        room.went_to(2, vec![("a", by_itself().row("a", "a-2"))])
            .await;
        room.went_to(3, vec![("a-2", by_the_ai(3).row("a-2", "a-3"))])
            .await;
        room.went_to(4, vec![("a-3", by_itself().row("a-3", "a-4"))])
            .await;
        room.is_live("release-4");
        let page = room.tree().await;
        let found = branches(&page);
        assert_eq!(found.len(), 1, "it is one wish, and not one for each build");
        let past = "release-1 made, release-2 self, release-3 ai 3, release-4 self";
        assert_eq!(found[&1].past(), past);
        let states = [
            "release-1 past",
            "release-2 past",
            "release-3 past",
            "release-4 live",
        ];
        assert_eq!(levels(&page), states);
        assert_eq!(number(&page, "self").unwrap(), "2");
        assert_eq!(number(&page, "ai").unwrap(), "1");
    });
}

/// The old version stays in use, so the next update tests the same row again.
#[test]
fn a_wish_that_stayed_behind_can_come_back() {
    play(async {
        let room = MapRoom::new().await;
        room.adds(&without_build(&built("a"))).await;
        room.adds(&build_of("a", "a-3", "release-3")).await;
        room.went_to(2, vec![("a", failed(true).row("a", "a-2"))])
            .await;
        room.went_to(3, vec![("a", by_the_ai(1).row("a", "a-3"))])
            .await;
        room.is_live("release-3");
        let past = "release-1 made, release-2 old, release-3 ai 1";
        assert_eq!(branches(&room.tree().await)[&1].past(), past);
    });
}

#[test]
fn a_later_wish_begins_on_the_release_it_was_made_on() {
    play(async {
        let room = MapRoom::new().await;
        room.adds(&without_build(&built("a"))).await;
        room.adds(&build_of("a", "a-2", "release-2")).await;
        let twig = VersionRecord {
            parent: wish("a-2"),
            ..build_of("b", "b", "release-2")
        };
        room.adds(&twig).await;
        room.went_to(2, vec![("a", by_itself().row("a", "a-2"))])
            .await;
        room.is_live("release-2");
        let page = room.tree().await;
        let found = branches(&page);
        assert_eq!(found[&2].past(), "release-2 made");
        assert_eq!(
            (found[&1].parent.as_str(), found[&2].parent.as_str()),
            ("main", "1")
        );
        assert!(wish_says(&page, 2).contains("wish 1"));
    });
}

/// The twig passed on a build of its parent that was thrown away. Nobody ever went to that twig.
#[test]
fn a_twig_came_along_only_on_the_build_that_its_parent_came_along_with() {
    play(async {
        for (made_on, way) in [("a-2", "self"), ("a-thrown-away", "old")] {
            let room = MapRoom::new().await;
            room.adds(&built("a")).await;
            room.adds(&on("b", "a")).await;
            let twig = Came {
                on: Some(made_on),
                old_is_safe: Some(true),
                ..by_itself()
            };
            let rows = vec![
                ("a", by_the_ai(2).row("a", "a-2")),
                ("b", twig.row("b", "b-2")),
            ];
            room.went_to(2, rows).await;
            room.is_live("release-2");
            let past = format!("release-1 made, release-2 {way}");
            assert_eq!(branches(&room.tree().await)[&2].past(), past, "{made_on}");
        }
    });
}

/// The twig stays behind, so the old build of its parent stays too, and the next update carries both of them
/// over. The branch follows the wish from build to build, and never the one that is kept for the twig.
#[test]
fn an_old_build_that_is_kept_for_a_twig_is_not_the_past_of_the_wish() {
    play(async {
        let room = MapRoom::new().await;
        room.adds(&built("a")).await;
        room.adds(&on("b", "a")).await;
        room.adds(&without_build(&build_of("a", "a-2", "release-2")))
            .await;
        room.adds(&without_build(&build_of("a", "a-3", "release-3")))
            .await;
        room.adds(&build_of("a", "a-kept-3", "release-3")).await;
        let twig = VersionRecord {
            parent: wish("a-kept-3"),
            ..build_of("b", "b-3", "release-3")
        };
        room.adds(&twig).await;
        room.adds(&build_of("a", "a-4", "release-4")).await;

        let rows = vec![
            ("a", by_itself().row("a", "a-2")),
            ("b", failed(true).row("b", "b-2")),
        ];
        room.went_to(2, rows).await;
        let on_the_kept_one = Came {
            on: Some("a-kept-3"),
            ..by_itself()
        };
        let rows = vec![
            ("a", by_itself().row("a", "a-kept-3")),
            ("a-2", by_the_ai(1).row("a-2", "a-3")),
            ("b", on_the_kept_one.row("b", "b-3")),
        ];
        room.went_to(3, rows).await;
        let rows = vec![
            ("a-3", by_itself().row("a-3", "a-4")),
            ("a-kept-3", failed(true).row("a-kept-3", "a-kept-4")),
            ("b-3", without_a_try("b-3", true)),
        ];
        room.went_to(4, rows).await;
        room.is_live("release-4");

        let page = room.tree().await;
        let found = branches(&page);
        let past = "release-1 made, release-2 self, release-3 ai 1, release-4 self";
        assert_eq!(found[&1].past(), past);
        let past = "release-1 made, release-2 old, release-3 self, release-4 old";
        assert_eq!(found[&2].past(), past);
        for (name, is) in [("self", "3"), ("ai", "1"), ("old", "2"), ("main", "0")] {
            assert_eq!(number(&page, name).unwrap(), is, "{name}");
        }
    });
}

/// It changed nothing for anybody.
#[test]
fn an_update_that_was_stopped_leaves_no_trace() {
    play(async {
        let room = MapRoom::new().await;
        room.adds(&built("a")).await;
        let rows = vec![("a", by_itself().row("a", "a-2"))];
        room.went(2, UpdateState::Stopped, true, rows).await;
        let page = room.tree().await;
        assert_eq!(levels(&page), ["release-1 live"]);
        assert_eq!(branches(&page)[&1].past(), "release-1 made");
        assert_eq!(number(&page, "self").unwrap(), "0");
        assert!(!page.html.contains("release-2"));
    });
}

#[test]
fn only_the_live_database_says_which_level_is_live() {
    play(async {
        let room = MapRoom::new().await;
        room.went_to(2, vec![]).await;
        assert_eq!(
            levels(&room.tree().await),
            ["release-1 live", "release-2 past"]
        );
        *room.script.live.lock().unwrap() = Says::Fails;
        let page = room.tree().await;
        assert_eq!(levels(&page), ["release-1 unknown", "release-2 unknown"]);
        assert!(says(&page, "#main-app").unwrap().contains("unknown"));
    });
}

/// All builds are for the live release then, so they name it. That it is live, only the live database says.
#[test]
fn without_an_update_and_without_an_answer_there_is_still_one_level() {
    play(async {
        let room = MapRoom::new().await;
        *room.script.live.lock().unwrap() = Says::Fails;
        assert_eq!(levels(&room.tree().await), ["unknown unknown"]);
        room.adds(&built("a")).await;
        let page = room.tree().await;
        assert_eq!(levels(&page), ["release-1 unknown"]);
        assert_eq!(branches(&page)[&1].past(), "release-1 made");
    });
}

/// Nobody knows why, so the page says only that, and counts it nowhere.
#[test]
fn a_wish_without_a_row_in_an_update_gets_no_sign_there() {
    play(async {
        let room = MapRoom::new().await;
        room.adds(&built("a")).await;
        room.went_to(2, vec![]).await;
        room.is_live("release-2");
        let page = room.tree().await;
        assert_eq!(branches(&page)[&1].past(), "release-1 made");
        assert!(wish_says(&page, 1).contains("release-2: it was not part of this update."));
        for name in ["self", "ai", "old", "main"] {
            assert_eq!(number(&page, name).unwrap(), "0", "{name}");
        }
    });
}

#[test]
fn a_wish_in_the_making_is_a_bud_and_a_refused_one_is_not_there() {
    play(async {
        let room = MapRoom::new().await;
        let refused = VersionRecord {
            state: WishState::Refused,
            ..built("no")
        };
        room.adds(&refused).await;
        room.adds_machine(&fork("m-1", "no", MachineState::Running))
            .await;
        let asked = VersionRecord {
            state: WishState::Building,
            ..without_build(&built("new"))
        };
        room.adds(&asked).await;
        let page = room.tree().await;
        let found = branches(&page);
        assert_eq!(found.keys().copied().collect::<Vec<_>>(), [2]);
        assert_eq!(found[&2].past(), "release-1 making");
        assert_eq!(number(&page, "wishes").unwrap(), "1");
    });
}
