//! These are intentionally red until Postgres v1 is implemented. No ignored tests or fake store.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

#[path = "cases/concurrency.rs"]
mod concurrency;
#[path = "cases/data.rs"]
mod data;
#[allow(dead_code)] // Shared with the separate fixture preflight executable.
mod support;

#[tokio::test]
async fn live_store_and_release_state_port_suite() {
    yours_testkit::suite::live::run(async || support::Case::new().await.suite().await).await;
}
