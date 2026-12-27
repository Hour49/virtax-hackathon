//! The suite for `KeptPages`.

use super::cases;
use crate::build::{update, version};
use std::pin::Pin;
use std::sync::Arc;
use yours_core::formats::Route;
use yours_core::ids::{BuildHash, Hash};
use yours_core::ports::kept_pages::{Differs, KeptPage, KeptPages, PagePair, SideBySide};

/// What the real side tests on a real disk.
pub const NOT_PROVEN: [&str; 2] = [
    "a write that was cut off by a crash leaves the old pages or the new ones, and never half",
    "nobody else on the server can read them",
];

/// Opens the store. Every call opens the same pages again, as after a restart.
pub type Open = Box<dyn Fn() -> Pin<Box<dyn Future<Output = Arc<dyn KeptPages>>>>>;

/// An empty store.
pub struct Setup {
    pub open: Open,
}

/// Runs every case.
pub async fn run(make: impl AsyncFn() -> Setup) {
    cases! { make;
        what_is_not_there_is_none
        pages_come_back_as_they_were
        the_next_try_takes_the_place_of_the_last_one
        two_updates_and_two_versions_are_apart
        only_the_pages_of_this_update_are_removed
    }
}

/// `text` is in every part, with all that a store could trip over.
pub fn pages(of: &str, about: &str, text: &str) -> SideBySide {
    let route = |text: &str| Route::new(text).unwrap();
    let page = |which: &str| KeptPage {
        address: route("/messages?of=me&n=1"),
        html: format!(
            "<!doctype html>\r\n<p title='\"'>{which} {text} \u{1f642}\u{0}\u{2028}</p>\\"
        ),
        styles: [
            (
                route("/style.css"),
                format!("p::before{{content:'{text}'}}\n"),
            ),
            (route("/empty.css"), String::new()),
        ]
        .into(),
    };
    SideBySide {
        update: update(of),
        version: version(about),
        build: BuildHash(Hash::of(text.as_bytes())),
        differs: Differs {
            pairs: vec![PagePair {
                place: "journey check, step 2, on /messages".to_owned(),
                old: page("old"),
                new: page("new"),
                in_pieces: true,
            }],
            left_out: vec!["journey check, step 3".to_owned()],
            in_pieces: true,
        },
    }
}

async fn what_is_not_there_is_none(setup: Setup) {
    let store = (setup.open)().await;
    let kept = store.kept(&update("first"), &version("steps")).await;
    assert_eq!(kept, Ok(None));
    // An update that never asked anything is cleared up too.
    assert_eq!(store.remove(&update("first")).await, Ok(()));
}

async fn pages_come_back_as_they_were(setup: Setup) {
    let store = (setup.open)().await;
    let one = pages("first", "steps", "one");
    store.keep(&one).await.unwrap();
    drop(store);
    let store = (setup.open)().await;
    let kept = store.kept(&one.update, &one.version).await;
    assert_eq!(kept, Ok(Some(one)));
}

async fn the_next_try_takes_the_place_of_the_last_one(setup: Setup) {
    let store = (setup.open)().await;
    let (long, short) = (
        pages("first", "steps", &"long ".repeat(9_000)),
        pages("first", "steps", "short"),
    );
    for next in [&long, &short, &short, &long] {
        store.keep(next).await.unwrap();
        let kept = store.kept(&next.update, &next.version).await;
        assert_eq!(kept, Ok(Some(next.clone())));
    }
}

/// The names are such that a store which only puts them together would mix them up.
async fn two_updates_and_two_versions_are_apart(setup: Setup) {
    let store = (setup.open)().await;
    let all = [("a", "b-c"), ("a-b", "c"), ("a", "b"), ("b", "a")];
    let all = all.map(|(of, about)| pages(of, about, &format!("{of} and {about}")));
    for one in &all {
        store.keep(one).await.unwrap();
    }
    for one in &all {
        let kept = store.kept(&one.update, &one.version).await;
        assert_eq!(kept, Ok(Some(one.clone())));
    }
}

async fn only_the_pages_of_this_update_are_removed(setup: Setup) {
    let store = (setup.open)().await;
    let [one, two, other] =
        [("a", "one"), ("a", "two"), ("a-b", "one")].map(|(of, about)| pages(of, about, "text"));
    for one in [&one, &two, &other] {
        store.keep(one).await.unwrap();
    }
    for _ in 0..2 {
        assert_eq!(store.remove(&one.update).await, Ok(()));
        for gone in [&one, &two] {
            let kept = store.kept(&gone.update, &gone.version).await;
            assert_eq!(kept, Ok(None));
        }
        let kept = store.kept(&other.update, &other.version).await;
        assert_eq!(kept, Ok(Some(other.clone())));
    }
    drop(store);
    let store = (setup.open)().await;
    assert_eq!(store.kept(&one.update, &one.version).await, Ok(None));
}
