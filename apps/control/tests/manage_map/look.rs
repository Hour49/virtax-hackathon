//! The picture, with few and with many wishes, and what the policy and the reader need.

use crate::browser::{Shown, selector};
use crate::room::{MapRoom, fork, marks, number, on, stands, wish_says};
use crate::stage::play;
use yours_core::machine::MachineState;
use yours_core::version::{UpdateState, VersionResult};
use yours_testkit::build::built;

/// Every fifth wish is built on another one, up to three deep, and every second one has a fork.
async fn with(wishes: u32) -> MapRoom {
    let room = MapRoom::new().await;
    let mut all = vec![];
    for one in 1..=wishes {
        let id = format!("w-{one}");
        let row = match one % 5 {
            0 => on(&id, &format!("w-{}", one / 5)),
            _ => built(&id),
        };
        room.adds(&row).await;
        if one % 2 == 0 {
            let state = match one % 4 {
                0 => MachineState::Running,
                _ => MachineState::Sleeping,
            };
            room.adds_machine(&fork(&format!("m-{one}"), &id, state))
                .await;
        }
        all.push(stands(&id, Some(VersionResult::Passed), 1));
    }
    room.updates(UpdateState::Migrated, all).await;
    room
}

/// The picture is 1000 wide and high, with the main app in the middle.
#[test]
fn with_1_12_and_200_wishes_each_is_there_and_none_touches_another() {
    play(async {
        for wishes in [1, 12, 200] {
            let page = with(wishes).await.page().await;
            assert_eq!(number(&page, "wishes").unwrap(), wishes.to_string());
            let views = page.all("svg[data-map]", "viewBox");
            assert_eq!(views, ["-500 -500 1000 1000"; 2]);
            for tree in ["now", "next"] {
                let found = marks(&page, tree);
                let numbers: Vec<_> = found.keys().copied().collect();
                assert_eq!(numbers, (1..=wishes).collect::<Vec<_>>());
                let all: Vec<_> = found.values().collect();
                for (place, one) in all.iter().enumerate() {
                    let far = one.x.hypot(one.y);
                    assert!(far + one.size <= 500.0, "{one:?} is cut off");
                    assert!(one.size >= 2.0, "nobody can see {one:?}");
                    for other in &all[..place] {
                        let gap = (one.x - other.x).hypot(one.y - other.y);
                        assert!(gap >= one.size + other.size, "{one:?} touches {other:?}");
                    }
                }
            }
            for one in 1..=wishes {
                assert!(!wish_says(&page, one).is_empty());
            }
        }
    });
}

/// It is loaded every 3 seconds.
#[test]
fn with_200_wishes_the_page_stays_under_400_kb() {
    play(async {
        let page = with(200).await.page_at("/map?words").await;
        assert!(page.html.len() < 400_000, "{} bytes", page.html.len());
    });
}

/// The policy drops `style` attributes without a word, and a style of its own without our number too.
#[test]
fn it_has_one_style_and_no_style_attributes() {
    play(async {
        let page = with(12).await.page().await;
        assert!(page.all("[style]", "style").is_empty());
        let styles = page.all("style", "nonce");
        assert_eq!(styles.len(), 1);
        assert!(page.policy.contains(&format!("'nonce-{}'", styles[0])));
    });
}

/// A screen reader gets the list, and nobody walks through 200 circles with the tab key.
#[test]
fn the_picture_is_for_the_eyes_only() {
    play(async {
        let page = with(12).await.page().await;
        assert_eq!(page.all("svg[data-map]", "aria-hidden"), ["true"; 2]);
        assert!(page.all("svg a, svg [tabindex]", "class").is_empty());
        assert_eq!(page.all("html", "lang"), ["en"]);
        assert_eq!(page.all("h1", "class").len(), 1);
    });
}

fn style(page: &Shown) -> String {
    let html = page.parsed();
    let style = html.select(&selector("style")).next().unwrap();
    style.text().collect()
}

const MOTION: &str = "@media (prefers-reduced-motion:no-preference){";

/// What stands in the blocks for people who like motion, and the rest.
fn split(style: &str) -> (String, String) {
    let (mut moves, mut rest) = (String::new(), String::new());
    let mut left = style;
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
        let end = end.unwrap();
        moves += &block[..end];
        left = &block[end + 1..];
    }
    (moves, rest + left)
}

#[test]
fn nothing_moves_for_people_who_do_not_want_motion() {
    play(async {
        let (moves, rest) = split(&style(&with(1).await.page().await));
        assert!(moves.contains("animation:"), "nothing moves at all");
        assert!(!rest.contains("animation:"), "{rest}");
        assert!(!rest.contains("animation-name:"), "{rest}");
    });
}

/// Otherwise every reload would show as a jump.
#[test]
fn a_movement_that_repeats_fits_into_the_3_seconds() {
    play(async {
        let (moves, _) = split(&style(&with(1).await.page().await));
        let mut repeated = 0;
        for part in moves.split("animation:").skip(1) {
            let words = part.split([';', '}']).next().unwrap();
            if !words.contains("infinite") {
                continue;
            }
            let mut words_of_it = words.split_whitespace();
            let seconds = words_of_it.find_map(|word| word.strip_suffix('s')?.parse::<f64>().ok());
            let both_ways = if words.contains("alternate") {
                2.0
            } else {
                1.0
            };
            let times = 3.0 / (seconds.unwrap() * both_ways);
            assert!(
                (times - times.round()).abs() < 1e-9 && times >= 1.0,
                "{words}"
            );
            repeated += 1;
        }
        assert!(repeated > 0, "nothing shows that something is going on");
    });
}
