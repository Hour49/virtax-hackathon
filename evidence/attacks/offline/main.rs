//! The attacks of `../README.md` that need no virtax, each with its defence and without it. Our parts are
//! real: the doorman, the access check, the data endpoint, the router and our page, with real sockets.
//! virtax and the database are fakes.
//!
//! Each run prints a line that begins with `row`, for the result file that `../run.sh` writes.
#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

mod flood;
mod http1;
mod pages;
mod passes;
mod postgres;
mod pupil_text;
mod room;
mod store;
mod town;

use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum Defence {
    /// A pass says until when it is good.
    TimeInThePass,
    /// The store compares the epoch of the pass with the person's own, in the transaction that saves.
    Epoch,
    /// The doorman drops what a machine says about itself, and asks virtax.
    DoormanAsksVirtax,
    /// Only the doorman has the key of the data endpoint.
    DoormanKey,
    /// Four data requests at once for each page.
    LimitForEachPage,
    /// Eight connections at once for each machine.
    LimitForEachMachine,
    /// A list that is too long has the newest items. Before, it was refused.
    NewestOfALongList,
    /// 50 messages and 72 KiB in 24 hours for each sender.
    LimitForEachSender,
    /// Our buttons work only from our own page.
    Origin,
    /// And only with the ID in that page's form.
    FormId,
    /// Everybody has a machine of their own.
    OwnMachine,
    /// The policy of each page of the app forbids scripts.
    PagePolicy,
    /// And so does the frame around it.
    ClosedFrame,
}

#[derive(Serialize)]
struct Row<'a> {
    attack: &'a str,
    what: &'a str,
    without: &'a [Defence],
    expected: &'a str,
    seen: &'a str,
}

/// One attack, with all of these sets of defences switched off, one after another. It may work only
/// where `works` says so.
pub struct Attack {
    pub name: &'static str,
    pub what: &'static str,
    pub without: &'static [&'static [Defence]],
    pub works: fn(&[Defence]) -> bool,
}

impl Attack {
    /// `plays` says whether the attack worked. It decides that outside of the hostile machine.
    pub async fn runs(&self, plays: impl AsyncFn(&'static [Defence]) -> bool) {
        let word = |worked| if worked { "works" } else { "stopped" };
        let mut wrong = Vec::new();
        for without in self.without {
            let (expected, seen) = (word((self.works)(without)), word(plays(without).await));
            let row = Row {
                attack: self.name,
                what: self.what,
                without,
                expected,
                seen,
            };
            println!("row {}", serde_json::to_string(&row).unwrap());
            if expected != seen {
                wrong.push(format!(
                    "without {without:?}: {expected} expected, {seen} seen"
                ));
            }
        }
        assert!(wrong.is_empty(), "{} {}: {wrong:#?}", self.name, self.what);
    }
}
