//! The picture with 1, 3, 12 and 200 wishes. How it looks is measured in a browser (spec 03, "Done when").

use crate::browser::{Shown, selector};
use crate::room::{MapRoom, on, says, stands};
use crate::stage::play;
use crate::wood::{
    Came, TREE, branches, branches_in, by_itself, by_the_ai, failed, levels, without_a_try,
};
use std::collections::{BTreeMap, BTreeSet};
use yours_core::version::{TestedVersion, UpdateState, VersionResult as R};
use yours_testkit::build::built;

/// How the wishes came through the update to `release-2`, again and again in this order.
fn way(one: usize, id: &str) -> TestedVersion {
    let new = format!("{id}-2");
    match one % 5 {
        1 => by_the_ai(1).row(id, &new),
        2 => failed(true).row(id, &new),
        3 => by_itself().row(id, &new),
        4 => failed(false).row(id, &new),
        _ => Came {
            how: None,
            ..by_itself()
        }
        .row(id, &new),
    }
}

/// `release-2` is live. Every seventh wish is built on the one before it.
async fn with(wishes: usize) -> MapRoom {
    let room = MapRoom::new().await;
    let ids: Vec<_> = (1..=wishes).map(|one| format!("w-{one}")).collect();
    let mut rows = vec![];
    for (one, id) in (1..).zip(&ids) {
        let is_twig = one % 7 == 0;
        let row = match is_twig {
            true => on(id, &format!("w-{}", one - 1)),
            false => built(id),
        };
        room.adds(&row).await;
        let went = match is_twig {
            true => without_a_try(id, true),
            false => way(one, id),
        };
        rows.push((id.as_str(), went));
    }
    room.went_to(2, rows).await;
    room.is_live("release-2");
    room
}

#[test]
fn every_wish_is_there_and_on_the_newest_level_no_sign_touches_another() {
    play(async {
        for wishes in [1, 3, 12, 200] {
            let page = with(wishes).await.tree().await;
            let found = branches(&page);
            assert_eq!(found.len(), wishes);
            let tops: Vec<_> = found
                .values()
                .map(|one| one.signs.last().unwrap())
                .collect();
            for (place, one) in tops.iter().enumerate() {
                assert_eq!(one.at, "release-2");
                assert!(one.size >= 3.0, "nobody can see {one:?}");
                for other in &tops[..place] {
                    let gap = (one.x - other.x).hypot(one.y - other.y);
                    assert!(gap >= one.size + other.size, "{one:?} touches {other:?}");
                }
            }
        }
    });
}

#[test]
fn no_sign_is_cut_off_in_any_size() {
    play(async {
        for wishes in [1, 3, 12, 200] {
            let page = with(wishes).await.tree().await;
            let names = page.all("svg[data-tree]", "data-tree");
            let views = page.all("svg[data-tree]", "viewBox");
            for (name, view) in names.iter().zip(&views) {
                let view: Vec<f64> = view
                    .split_whitespace()
                    .map(|one| one.parse().unwrap())
                    .collect();
                for sign in branches_in(&page, name).values().flat_map(|one| &one.signs) {
                    let (x, y) = (sign.x - view[0], sign.y - view[1]);
                    let is_in = |at: f64, most: f64| at >= sign.size && at + sign.size <= most;
                    assert!(is_in(x, view[2]) && is_in(y, view[3]), "{sign:?} in {name}");
                }
            }
        }
    });
}

/// CSS chooses one of them. Nobody may learn less on a phone.
#[test]
fn all_sizes_show_the_same() {
    play(async {
        let past = |page: &Shown, tree: &str| -> BTreeMap<u32, String> {
            let all = branches_in(page, tree).into_iter();
            all.map(|(number, one)| (number, one.past())).collect()
        };
        for (wishes, sizes) in [
            (3, vec!["wide", "middle", "narrow"]),
            (40, vec!["wide", "middle", "narrow"]),
            (41, vec!["wide", "narrow"]),
        ] {
            let page = with(wishes).await.tree().await;
            assert_eq!(page.all("svg[data-tree]", "data-tree"), sizes);
            for size in sizes {
                assert_eq!(past(&page, size), past(&page, "wide"), "{size}");
            }
        }
    });
}

/// The film has one update and three wishes. Thin lines in a wide picture would look like a mistake.
#[test]
fn up_to_4_wishes_are_drawn_larger() {
    play(async {
        let mut sizes = vec![];
        for wishes in [1, 3, 4, 5, 12] {
            let found = branches(&with(wishes).await.tree().await);
            sizes.push((found[&1].signs[1].size, found[&1].width));
        }
        let [one, three, four, five, twelve] = sizes[..] else {
            panic!()
        };
        assert_eq!((one, three), (three, four));
        assert_eq!(five, twelve);
        assert!(four.0 > five.0 && four.1 > five.1, "{four:?} and {five:?}");
    });
}

#[test]
fn up_to_12_branches_say_how_they_came_through_and_with_more_there_is_a_list() {
    play(async {
        for (wishes, said) in [(1, 1), (12, 12), (13, 0)] {
            let page = with(wishes).await.tree().await;
            let found = page.all("svg[data-tree=\"wide\"] [data-said]", "data-said");
            assert_eq!(found.len(), said, "{wishes} wishes");
            assert_eq!(
                page.all("[data-behind]", "data-behind").is_empty(),
                said > 0
            );
            let page = with(wishes).await.page_at("/map/tree?words").await;
            let found = page.all("svg[data-tree=\"wide\"] [data-words]", "data-words");
            assert_eq!(found.len(), said);
        }
        let room = with(200).await;
        let page = room.tree().await;
        let listed = page.all("[data-behind]", "data-behind");
        assert_eq!(listed.len(), 13);
        let behind = branches(&page);
        let ways = behind.values().map(|one| one.signs[1].way.as_str());
        let behind = ways.filter(|way| ["old", "main"].contains(way)).count();
        assert!(page.text().contains(&format!("and {} more", behind - 13)));
    });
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

/// Nobody needs the colours, and nobody has to guess.
#[test]
fn each_way_has_a_shape_of_its_own_and_is_in_the_legend() {
    play(async {
        for wishes in [12, 200] {
            let room = with(wishes).await;
            let mut all = vec![];
            let results = [
                (None, 0),
                (None, 1),
                (Some(R::Failed), 3),
                (Some(R::NeedsPerson), 1),
                (Some(R::ParentFailed), 0),
                (Some(R::Unsure), 1),
            ];
            for (one, (result, tries)) in (1..=wishes).zip(results.iter().cycle()) {
                all.push(stands(&format!("w-{one}"), *result, *tries));
            }
            *room.script.results.lock().unwrap() = crate::room::Says::This(all);
            room.went(3, UpdateState::Migrated, false, vec![]).await;
            let page = room.tree().await;
            assert_eq!(levels(&page).len(), 3);
            let found = drawn(&page, "g[data-way]", "data-way");
            let expected = [
                "ai",
                "along",
                "differs",
                "failed",
                "made",
                "main",
                "old",
                "parent-failed",
                "self",
                "tested",
                "unsure",
                "waits",
            ];
            assert_eq!(found.keys().collect::<Vec<_>>(), expected);
            let mut shapes = BTreeSet::new();
            for (way, its) in &found {
                assert_eq!(its.len(), 1, "{way} has several shapes");
                let shape = its.first().unwrap();
                assert_eq!(shape.is_empty(), way == "waits", "{way}");
                assert!(shapes.insert(shape), "{way} looks like another one");
            }
            let legend = drawn(&page, "[data-key]", "data-key");
            let mut texts = BTreeSet::new();
            for (way, its) in &found {
                assert_eq!(legend.get(way), Some(its), "the legend shows another {way}");
                let text = says(&page, &format!("[data-key=\"{way}\"]")).unwrap();
                assert!(!text.is_empty() && texts.insert(text), "{way}");
            }
        }
    });
}

/// During an update it is loaded every 3 seconds. The past gets longer with each update.
#[test]
fn with_200_wishes_the_page_stays_small() {
    play(async {
        let page = with(200).await.page_at("/map/tree?words").await;
        assert!(page.html.len() < 400_000, "{} bytes", page.html.len());
        let room = with(200).await;
        let ids: Vec<_> = (1..=200).map(|one| format!("w-{one}")).collect();
        for to in 3..=6 {
            let rows = ids.iter().map(|id| (id.as_str(), without_a_try(id, true)));
            room.went_to(to, rows.collect()).await;
        }
        let page = room.page_at("/map/tree?words").await;
        assert_eq!(branches(&page)[&200].signs.len(), 6);
        assert!(page.html.len() < 1_000_000, "{} bytes", page.html.len());
        assert_eq!(
            page.all("details", "class").len(),
            1,
            "the words are not folded"
        );
        let page = with(40).await.tree().await;
        assert!(page.all("details", "class").is_empty());
    });
}

#[test]
fn no_script_no_style_attributes_and_the_picture_is_for_the_eyes_only() {
    play(async {
        for path in [TREE, "/map/tree?grow"] {
            let page = with(12).await.page_at(path).await;
            assert!(page.all("[style], script", "style").is_empty());
            let styles = page.all("style", "nonce");
            assert_eq!(styles.len(), 1);
            assert!(page.policy.contains(&format!("'nonce-{}'", styles[0])));
            assert!(!page.policy.contains("script-src"));
            assert_eq!(page.all("svg[data-tree]", "aria-hidden"), ["true"; 3]);
            assert!(page.all("svg a, svg [tabindex]", "class").is_empty());
            assert_eq!(page.all("h1", "class").len(), 1);
        }
    });
}

fn style(page: &Shown) -> String {
    let html = page.parsed();
    let style = html.select(&selector("style")).next().unwrap();
    style.text().collect()
}

/// What stands outside of the blocks for people who like motion.
fn at_rest(style: &str) -> String {
    const MOTION: &str = "@media (prefers-reduced-motion:no-preference){";
    let (mut rest, mut left) = (String::new(), style);
    while let Some(start) = left.find(MOTION) {
        rest += &left[..start];
        let block = &left[start + MOTION.len()..];
        let mut open = 1;
        let end = block.find(|c| {
            open += match c {
                '{' => 1,
                '}' => -1,
                _ => 0,
            };
            open == 0
        });
        left = &block[end.unwrap() + 1..];
    }
    rest + left
}

/// It has to be the same tree, so that the film shows nothing that the page doesn't.
#[test]
fn it_grows_only_when_asked_and_shows_the_same_tree() {
    play(async {
        let room = with(12).await;
        let (page, grows) = (room.tree().await, room.page_at("/map/tree?grow").await);
        assert_ne!(style(&page), style(&grows), "nothing grows");
        for style in [style(&page), style(&grows)] {
            assert!(!at_rest(&style).contains("animation"), "{style}");
        }
        assert_eq!(levels(&page), levels(&grows));
        assert_eq!(branches(&page), branches(&grows));
    });
}
