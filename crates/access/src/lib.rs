//! Passes, permissions and data operations: who may read or change what (spec 02).
//!
//! `Access` checks lines 1 to 4 of the decision and that the page may save. Lines 5 to 7 are checked
//! by the `LiveStore`, for a save in the transaction that saves.

mod error;
mod operation;
mod pages;
mod pass;
mod saves;
mod service;
mod watch;

pub use error::{Error, GuestRefusal};
pub use operation::{Operation, Output};
pub use pages::{ActivePage, PageEnd, SaveUncertain};
pub use pass::{sign, verify};
pub use service::{Access, MOST_RUNNING};
pub use watch::Watched;
