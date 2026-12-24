//! The fake runs the suite of its port.
#![allow(clippy::unwrap_used)]

use std::sync::Arc;
use yours_core::ports::kept_pages::KeptPages;
use yours_testkit::kept_pages::FakeKeptPages;
use yours_testkit::run;
use yours_testkit::suite::kept_pages::{self, Setup, pages};

#[test]
fn the_fake_keeps_the_promises_of_the_port() {
    run(kept_pages::run(async || {
        let store = Arc::new(FakeKeptPages::default());
        let open = move || {
            let store: Arc<dyn KeptPages> = store.clone();
            Box::pin(async move { store }) as std::pin::Pin<Box<dyn Future<Output = _>>>
        };
        Setup {
            open: Box::new(open),
        }
    }));
}

/// A log that prints them would have the messages of real people in it.
#[test]
fn printing_the_pages_shows_nothing_of_them() {
    let pages = pages("first", "steps", "kestrel");
    let printed = format!("{pages:?}");
    assert!(!printed.contains("kestrel"), "{printed}");
    assert!(printed.contains("step 2"), "{printed}");
}
