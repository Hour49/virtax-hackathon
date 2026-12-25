//! The demo without virtax (docs/specs/09-evidence.md): three people, one address, three apps, and
//! a wish. Containers stand in for the machines, the fakes for the ledger and the database, and recorded
//! answers for the AI.

pub mod cast;
mod checks;
mod containers;
pub mod docker;
mod door;
mod files;
mod homes;
pub mod owner_checks;
mod product;
pub mod recorded;
mod remove;
pub mod run;
pub mod school;
pub mod start;
pub mod versions;
mod wire;

pub use containers::{LONGEST_WAIT, MOST_NEW};
