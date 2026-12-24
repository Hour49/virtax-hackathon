//! The router's gate, for an update (spec 03, "The gate"; spec 05, "Copy" and "Switch").

use std::future::Future;
use std::pin::Pin;

/// It holds page requests: all of them for a switch, and only those that can save for a copy. Saving is
/// paused by the gate of `ReleaseState`, and only after this one, so that a running save can still
/// finish.
///
/// The two don't know of each other. Whoever repairs a copy after a crash lets its saves go, and that
/// must not let pages into a switch that is not repaired yet.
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
    /// not come back: its person was told. Saves that `hold_saves` holds still wait.
    fn open(&self);

    /// New page requests that can save wait from now on. Pages that only read go on. Saves that are
    /// running get a short time to finish. Whoever is still running after that is not ended, and the
    /// gate of `ReleaseState` refuses what they save. So this always ends within that time, whatever
    /// an app does.
    ///
    /// Whoever gives up waiting has to call `let_saves_go`: until then saves are held.
    fn hold_saves(&self) -> Pin<Box<dyn Future<Output = ()> + Send + '_>>;

    /// The saves that wait go on, each of them once. The router looks up their version again. A gate
    /// that `close` has closed stays closed.
    fn let_saves_go(&self);
}
