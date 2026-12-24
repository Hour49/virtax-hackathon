//! What `control` is without its parts: settings, both listeners, the data endpoint for the doorman
//! and background work. The parts are mounted as a `Site` or as `Work`, and know nothing of it.
//!
//! Only the signatures are here. `tests/shell` says what they have to do.

pub mod data;
pub mod serve;
pub mod settings;
pub mod site;
pub mod work;

pub(crate) const NOT_BUILT: &str = "the shell is not built yet";
