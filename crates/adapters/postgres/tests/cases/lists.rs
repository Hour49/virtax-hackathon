use crate::support::Case;

/// A part of its own in the runner, because it makes thousands of saves.
#[tokio::test]
async fn lists_and_senders_keep_their_limits() {
    yours_testkit::suite::lists::run(async || Case::new().await.suite().await).await;
}
