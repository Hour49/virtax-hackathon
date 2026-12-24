//! Looks around in an app as one person (spec 05, "To look around"): `/` and then every visible link,
//! nearest first, each address once. It sends nothing but GET, so it saves nothing.

use yours_core::formats::Route;
use yours_core::ids::{MachineId, PersonId};
use yours_core::ports::system::Clock;
use yours_core::ports::versions::{DataOperation, Observations, VisitError};

/// The most addresses for one person in one world. A starting value.
pub const MOST_ADDRESSES: usize = 200;
/// No visit begins later than this after the first one. A starting value.
pub const MOST_SECONDS: u64 = 120;

/// It has people's words, so it is never printed.
pub struct Look {
    /// In the order of the visits.
    pub pages: Vec<Seen>,
    /// `false`: a page gave no answer in time, or a limit was reached.
    pub saw_all: bool,
}

pub struct Seen {
    pub address: Route,
    pub shows: Shows,
}

pub enum Shows {
    /// Also a redirect, or a page with an error.
    Page {
        status: u16,
        /// What a person sees on it, with single spaces.
        text: String,
        operations: Vec<DataOperation>,
    },
    /// The router shows this answer to nobody, or it is too large.
    NotShown,
    /// Too much to read for us, so we don't know what a person sees on it.
    TooMuch,
}

/// The person uses this app in its test world, and the gate there is open. `Err`: our own failure, or the
/// machine is gone. Whoever asked sorts them. After a page without an answer it sends nothing more, and
/// what it saw before counts.
pub async fn look_around(
    _: &dyn Observations,
    _: &dyn Clock,
    _: &MachineId,
    _: &PersonId,
) -> Result<Look, VisitError> {
    Ok(Look {
        pages: vec![],
        saw_all: false,
    })
}
