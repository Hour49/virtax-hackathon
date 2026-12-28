//! The ports: everything core and the features need from the outside. Each has a real side and a
//! fake one in `crates/testkit`.

pub mod app_store;
pub mod connections;
pub mod fleet;
pub mod guest;
pub mod kept_pages;
pub mod ledger;
pub mod live;
pub mod live_database;
pub mod model;
pub mod platform;
pub mod router;
pub mod sharing;
pub mod system;
pub mod updates;
pub mod versions;
