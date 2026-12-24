//! What `control` is without its parts: settings, both listeners, the data endpoint for the doorman
//! and background work. The parts are mounted as a `Site` or as `Work`, and know nothing of it.
//!
//! `tests/shell` exercises the parts through these boundaries.

pub mod data;
pub mod log;
pub mod serve;
pub mod settings;
pub mod site;
pub mod work;

mod data_request;
mod refusals;
pub(crate) mod task;
