//! The router's gate, for the switch of an update (spec 03, "The gate"; spec 05, "Switch").

use std::future::Future;
use std::pin::Pin;

/// It holds page requests. Saving is paused by the gate of `ReleaseState`, and only after this one is
/// closed: a running page has to be able to finish its saves.
pub trait PageGate: Send + Sync {
    /// New page requests wait from now on. Done when no page is in a machine any more, so its saves
    /// are over too. Every page has a time limit, so this ends. Whoever gives up waiting has to
    /// call `open`: until then the gate stays closed.
    fn close(&self) -> Pin<Box<dyn Future<Output = ()> + Send + '_>>;

    /// The pages that wait go on. The router looks up their version again.
    fn open(&self);
}
