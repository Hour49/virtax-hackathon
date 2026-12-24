//! Real Postgres behavior, including deterministic races and physical rollback checks.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

#[path = "cases/concurrency.rs"]
mod concurrency;
#[path = "cases/connections.rs"]
mod connections;
#[path = "cases/contracts.rs"]
mod contracts;
#[path = "cases/data.rs"]
mod data;
#[path = "cases/lists.rs"]
mod lists;
#[path = "cases/quotas.rs"]
mod quotas;
#[allow(dead_code)] // Shared with the separate fixture preflight executable.
mod support;

#[tokio::test]
async fn live_store_and_release_state_port_suite() {
    yours_testkit::suite::live::run(async || support::Case::new().await.suite().await).await;
}
