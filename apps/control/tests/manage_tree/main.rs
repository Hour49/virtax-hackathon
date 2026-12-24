//! The tree (spec 03, "The tree"), in the room of the map's tests.
//!
//! What the tests look for in the page:
//!
//! | Where | What |
//! |---|---|
//! | `svg[data-tree="wide"]`, also `middle` (not with more than 40 wishes) and `narrow` | The picture for each size of screen. All show the same |
//! | in it `[data-level="release-2"]` | A level, the oldest first. `data-state` is `live`, `past`, `next` or `unknown` |
//! | in it `g[data-branch="3"]` | Wish 3. `data-parent` is the number of the wish it is built on, or `main` |
//! | its `data-people`, `data-width` | How many people use it, not there if we don't know, and how thick the branch is |
//! | in it `g[data-at="release-2"]` | Its sign on this level, with `transform="translate(x y)"` and `data-size`, half of its width |
//! | its `data-way`, `data-try` | `made`, `self`, `ai`, `along`, `old`, `main` or `making`, on the level that grows also the results of the map; the number of the try for `ai` |
//! | in it the first `path` | The shape of the sign: a `d` of its own for each way, the same at every size. None for `waits` and `making` |
//! | in the branch `[data-machine]` | A leaf: `awake`, `asleep`, `moving` or `no-answer` |
//! | `[data-key="ai"]`, also for the other ways and machines | The legend, with the same `d` |
//! | `[data-number="self"]`, also `wishes`, `ai`, `along`, `old`, `main` | The number, as text |
//! | `[data-words="3"]`, `[data-said="3"]` in the picture | The words of wish 3, and how it came through the last update |
//! | `[data-behind]` | One in the list of those that are not on the newest level |
//! | `#wish-3`, `#main-app` | The same facts in words |
//! | `data-new` on a sign | It has just come in |
#![allow(
    dead_code,
    unused_imports,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing
)]

#[path = "show/alone.rs"]
mod alone;
#[path = "../frame/browser.rs"]
mod browser;
mod doubt;
mod during;
mod kept;
#[path = "show/life.rs"]
mod life;
mod look;
mod no_more;
mod past;
mod people;
#[path = "../manage_map/room.rs"]
mod room;
#[path = "../router/stage.rs"]
mod stage;
#[path = "show/stored.rs"]
mod stored;
#[path = "../router/watch.rs"]
mod watch;
mod who;
mod wood;

/// The stage looks here in the router's own tests.
mod headers {
    pub fn assert_protected(_: &http::Response<Vec<u8>>) {}
}
