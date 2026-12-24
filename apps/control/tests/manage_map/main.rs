//! The live map (spec 03, "The live map"), with our real page around the app and a ledger of its own.
//!
//! What the tests look for in the page:
//!
//! | Where | What |
//! |---|---|
//! | `[data-number="wishes"]`, also `awake`, `asleep`, `moving`, `no-answer`, `tests`, `memory` | The number, as text |
//! | `svg[data-map="now"]`, `svg[data-map="next"]` | The live tree, and the one of the new release |
//! | their `data-main` | The machine of that main app, as for `data-machine` |
//! | in them `g[data-wish="3"]` | Wish 3, with `transform="translate(x y)"`. Its first `circle` is its size |
//! | its `data-parent` | The number of the wish that it is built on, or `main` |
//! | its `data-stage` in the live tree | `making`, `ready`, `cannot-start` or `ended` |
//! | its `data-result` in the new tree | `waits`, `tested`, `passed`, `failed`, `differs`, `parent-failed` or `unsure` |
//! | in it `[data-machine]` | One machine: `awake`, `asleep`, `moving` or `no-answer` |
//! | in it, for a result, the first `path` | Its sign: a `d` of its own for each result, and none for `waits` |
//! | `[data-key="passed"]`, also for the other results and machines, and `shared` | The legend, with the same `d` |
//! | `[data-caption="now"]`, `[data-caption="next"]` | Which release the tree is |
//! | `[data-words="3"]` in something with `aria-hidden` | The words of wish 3 in the picture |
//! | `data-new` on a wish or on a tree | It has just changed |
//! | `#wish-3`, `#main-app`, `#others` | The same facts in words |
//! | `time[datetime]`, the only one | When we looked |
//! | `[data-update]` | How far the update is, in words |
#![allow(
    dead_code,
    unused_imports,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing
)]

#[path = "../frame/browser.rs"]
mod browser;
mod changes;
mod look;
mod machines;
mod room;
mod signs;
#[path = "../router/stage.rs"]
mod stage;
mod tree;
mod update;
#[path = "../router/watch.rs"]
mod watch;
mod who;

/// The stage looks here in the router's own tests.
mod headers {
    pub fn assert_protected(_: &http::Response<Vec<u8>>) {}
}
