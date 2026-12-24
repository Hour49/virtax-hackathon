//! The owner's "stop" drops the run in the middle of its work, and the kept pages have to go away all the same.
#![allow(clippy::unwrap_used)]

use control::wiring::kept_pages::KeptPagesFolder;
use std::fs;
use std::future::poll_fn;
use std::task::Poll;
use yours_core::ports::kept_pages::KeptPages;
use yours_testkit::suite::kept_pages::pages;

/// The writing goes on when nobody waits for it any more. If it ended after the removal, the pages of real
/// people would stay for good: nobody looks for them again.
#[tokio::test]
async fn a_write_that_was_given_up_never_comes_after_the_removal() {
    let folder = std::env::temp_dir().join(format!("kept-pages-more-{}", std::process::id()));
    fs::create_dir(&folder).unwrap();
    let store = KeptPagesFolder::beside(&folder.join("ledger.db"));
    let one = pages("first", "steps", &"text ".repeat(20_000));
    let mut left = Vec::new();
    for round in 0..20 {
        let mut keep = store.keep(&one);
        poll_fn(|context| {
            let _ = keep.as_mut().poll(context);
            Poll::Ready(())
        })
        .await;
        drop(keep);
        store.remove(&one.update).await.unwrap();
        // It waits for everything that was asked for before it.
        store.remove(&one.update).await.unwrap();
        if store.kept(&one.update, &one.version).await != Ok(None) {
            left.push(round);
        }
    }
    let _ = fs::remove_dir_all(&folder);
    assert!(left.is_empty(), "pages were left in the rounds {left:?}");
}
