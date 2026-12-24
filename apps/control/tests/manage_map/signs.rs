//! What somebody understands who sees the map for the first time, for example in a film.

use crate::browser::{Shown, selector};
use crate::room::{MapRoom, Says, has_tree, says, stands};
use crate::stage::play;
use std::collections::{BTreeMap, BTreeSet};
use yours_core::text::Text;
use yours_core::version::{UpdateState, VersionRecord, VersionResult as R};
use yours_testkit::build::built;

const MACHINES: [&str; 5] = ["awake", "asleep", "moving", "no-answer", "shared"];
const RESULTS: [(&str, Option<R>, u8); 7] = [
    ("waits", None, 0),
    ("tested", None, 1),
    ("passed", Some(R::Passed), 1),
    ("failed", Some(R::Failed), 3),
    ("differs", Some(R::NeedsPerson), 1),
    ("parent-failed", Some(R::ParentFailed), 0),
    ("unsure", Some(R::Unsure), 1),
];

/// All results after each other, again and again.
async fn with(wishes: usize) -> MapRoom {
    let room = MapRoom::new().await;
    let mut all = vec![];
    for (one, (_, result, tries)) in (1..=wishes).zip(RESULTS.iter().cycle()) {
        let id = format!("w-{one}");
        room.adds(&VersionRecord {
            words: Text::new(format!("My idea {one}.")).unwrap(),
            ..built(&id)
        })
        .await;
        all.push(stands(&id, *result, *tries));
    }
    room.updates(UpdateState::Migrated, all).await;
    room
}

/// The `d` of the first path in everything that fits, by the value of this attribute.
fn drawn(page: &Shown, what: &str, name: &str) -> BTreeMap<String, BTreeSet<String>> {
    let html = page.parsed();
    let mut found = BTreeMap::<String, BTreeSet<String>>::new();
    for one in html.select(&selector(what)) {
        let path = one.select(&selector("path")).next();
        let path = path.and_then(|path| path.attr("d")).unwrap_or_default();
        let name = one.attr(name).unwrap().to_owned();
        found.entry(name).or_default().insert(path.to_owned());
    }
    found
}

/// At 200 wishes a green and a yellow dot would differ by their colour only.
#[test]
fn each_result_has_a_shape_of_its_own_at_every_size() {
    play(async {
        for wishes in [7, 200] {
            let page = with(wishes).await.page().await;
            let found = drawn(
                &page,
                "svg[data-map=\"next\"] g[data-result]",
                "data-result",
            );
            assert_eq!(found.len(), RESULTS.len(), "{found:?}");
            let mut shapes = BTreeSet::new();
            for (result, its) in &found {
                assert_eq!(its.len(), 1, "{result} has several shapes");
                let shape = its.first().unwrap();
                assert_eq!(shape.is_empty(), result == "waits", "{result}");
                assert!(shapes.insert(shape), "{result} looks like another one");
            }
            for (result, its) in drawn(&page, "[data-key]", "data-key") {
                if let Some(shape) = found.get(&result) {
                    assert_eq!(*shape, its, "the legend shows another {result}");
                }
            }
        }
    });
}

#[test]
fn the_legend_explains_every_sign_that_can_be_there() {
    play(async {
        let keys = |page: &Shown| -> BTreeSet<String> {
            page.all("[data-key]", "data-key").into_iter().collect()
        };
        let machines: BTreeSet<_> = MACHINES.map(str::to_owned).into();
        assert_eq!(keys(&MapRoom::new().await.page().await), machines);

        let page = with(7).await.page().await;
        let results = RESULTS.map(|(name, _, _)| name.to_owned());
        let all: BTreeSet<_> = machines.into_iter().chain(results).collect();
        assert_eq!(keys(&page), all);
        let mut texts = BTreeSet::new();
        for key in all {
            let text = says(&page, &format!("[data-key=\"{key}\"]")).unwrap();
            assert!(!text.is_empty(), "{key} has a sign only");
            assert!(texts.insert(text), "{key} says the same as another one");
        }
    });
}

/// The numbers alone say nothing to somebody who sees them for the first time.
#[test]
fn up_to_12_wishes_have_their_words_in_the_picture_unless_they_are_hidden() {
    play(async {
        for (wishes, are_there) in [(12, true), (13, false)] {
            let during = with(wishes).await;
            let after = with(wishes).await;
            after.updates(UpdateState::Stopped, vec![]).await;
            for room in [during, after] {
                let page = room.page_at("/map?words").await;
                let found = page.all("[aria-hidden=\"true\"] [data-words]", "data-words");
                assert_eq!(found.len(), if are_there { wishes } else { 0 });
                assert_eq!(found.len(), page.all("[data-words]", "data-words").len());
                for one in found {
                    let text = says(&page, &format!("[data-words=\"{one}\"]")).unwrap();
                    assert!(text.contains(&format!("My idea {one}.")), "{text}");
                }
                let hidden = room.page().await;
                assert!(hidden.all("[data-words]", "data-words").is_empty());
                assert!(!hidden.html.contains("My idea"));
            }
        }
    });
}

fn caption(page: &Shown, tree: &str) -> Option<String> {
    says(page, &format!("[data-caption=\"{tree}\"]"))
}

#[test]
fn it_is_clear_which_release_is_live_before_during_and_after_the_switch() {
    play(async {
        let room = MapRoom::new().await;
        let is_live = |text: &str| text.to_lowercase().contains("live");
        let before = caption(&room.page().await, "now").unwrap();
        assert!(is_live(&before) && before.contains("release-1"), "{before}");

        room.updates(UpdateState::Ready, vec![]).await;
        let page = room.page().await;
        assert_eq!(caption(&page, "now").unwrap(), before);
        let next = caption(&page, "next").unwrap();
        assert!(!is_live(&next) && next.contains("release-2"), "{next}");
        let picture = says(&page, "svg[data-map=\"next\"]").unwrap();
        assert!(!is_live(&picture), "{picture}");
        let picture = says(&page, "svg[data-map=\"now\"]").unwrap();
        assert!(is_live(&picture), "{picture}");

        room.is_live("release-2");
        room.updates(UpdateState::Done, vec![]).await;
        let page = room.page().await;
        assert!(!has_tree(&page, "next"));
        assert_eq!(caption(&page, "next"), None);
        let after = caption(&page, "now").unwrap();
        assert!(after.contains("Live now: release-2"), "{after}");
        assert!(after.contains("Before: release-1"), "{after}");
        let picture = says(&page, "svg[data-map=\"now\"]").unwrap();
        assert!(is_live(&picture) && picture.contains("release-2"));
        let step = says(&page, "[data-update]").unwrap();
        assert!(step.contains("release-2 is live"), "{step}");
    });
}

/// The ledger says that the switch is done. That is no reason to say who is live.
#[test]
fn only_the_live_database_makes_it_say_live() {
    play(async {
        for (live, before) in [(Says::This("release-1"), true), (Says::Fails, false)] {
            let room = MapRoom::new().await;
            room.updates(UpdateState::Done, vec![]).await;
            *room.script.live.lock().unwrap() = live;
            let page = room.page().await;
            let text = caption(&page, "now").unwrap();
            assert!(!text.contains("release-2"), "{text}");
            assert_eq!(text.contains("release-1"), before, "{text}");
            assert_eq!(text.contains("unknown"), !before, "{text}");
            let step = says(&page, "[data-update]").unwrap();
            assert!(!step.contains("release-2 is live"), "{step}");
        }
    });
}
