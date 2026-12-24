//! A part of its own in the runner, because it makes thousands of saves. Both tests run side by side.

use crate::support::Case;
use yours_testkit::suite::lists;

#[tokio::test]
async fn lists_and_senders_keep_their_limits() {
    lists::run_before_the_change(async || Case::new().await.suite().await).await;
}

#[tokio::test]
async fn lists_and_senders_keep_the_same_limits_after_the_change() {
    lists::run_after_the_change(async || Case::new().await.suite().await).await;
}
