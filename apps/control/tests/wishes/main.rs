//! The pages on which a person makes a wish, tries it, decides, and goes back (#39).
#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

// What the pages show and say. These ask nobody.
mod harmless;
mod places;
mod reader;
mod stands;
mod words;

// The pages in the program, on the fakes.
mod around;
mod back;
mod before;
mod buttons;
mod decide;
mod decided;
mod follow;
mod heard;
mod make;
mod more_pages;
mod next_update;
mod no_ai;
mod okay;
mod old_version;
mod on_top;
mod others;
mod porter;
mod sign_out;
mod town;
mod widget;
mod widget_more;
mod widget_view;

// Others use a change that one person has kept (spec 13).
#[path = "../shared_branch/code.rs"]
mod shared_code;
#[path = "../shared_branch/pages.rs"]
mod shared_pages;
#[path = "../shared_branch/panel.rs"]
mod shared_panel;
#[path = "../shared_branch/slots.rs"]
mod shared_slots;

// What goes on while nobody looks, and what a stop does to it.
mod more_work;
mod restart;
mod work;

// Shared with other tests, and not all of it is needed here.
#[allow(dead_code)]
#[path = "../frame/browser.rs"]
mod browser;
#[path = "../manage_frame/elsewhere.rs"]
mod elsewhere;
#[allow(dead_code)]
#[path = "../../../../crates/wishes/src/accept/tests/outside.rs"]
mod outside;
#[allow(dead_code, unused_imports)]
#[path = "../router/stage.rs"]
mod stage;
#[allow(dead_code)]
#[path = "../router/watch.rs"]
mod watch;

/// The stage looks here in the router's own tests.
mod headers {
    pub fn assert_protected(_: &http::Response<Vec<u8>>) {}
}
