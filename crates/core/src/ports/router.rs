//! The router's gate, for the switch of an update (spec 03, "The gate"; spec 05, "Switch").

use std::future::Future;
use std::pin::Pin;

/// It holds page requests. Saving is paused by the gate of `ReleaseState`, and only after this one is
/// closed, so that a running save can still finish.
pub trait PageGate: Send + Sync {
    /// New page requests wait from now on. Running page views end at once and wait like new ones: a
    /// page view cannot save, so nothing is lost. Running saves get a few seconds to finish. After
    /// that their pass is closed first, so that nothing can be saved with it any more, and only then
    /// they count as gone. So this always ends within that limit, and then no page can save.
    ///
    /// The machine of a page that was ended may still be working on it, without a pass. Whoever gives
    /// up waiting has to call `open`: until then the gate stays closed.
    fn close(&self) -> Pin<Box<dyn Future<Output = ()> + Send + '_>>;

    /// The pages that wait go on. The router looks up their version again. A save that was ended does
    /// not come back: its person was told.
    fn open(&self);
}
