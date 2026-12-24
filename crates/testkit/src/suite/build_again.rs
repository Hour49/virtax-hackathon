//! The suite for `BuildAgain`: one try to bring a wish to a new release.

use super::cases;
use crate::build::{looks_for, renamed};
use std::sync::Arc;
use yours_core::ids::{BuildHash, Hash, VersionId};
use yours_core::ports::fleet::{Fleet, Retire};
use yours_core::ports::guest::Workspace;
use yours_core::ports::updates::{BuildAgain, BuiltAgain, How, NoBuild, TryOrder};

/// What `updates::rebuild` tests by itself.
pub const NOT_PROVEN: [&str; 4] = [
    "the merge keeps what the release and the wish changed in the same file",
    "a try that comes again after a crash does not pay for the same question twice",
    "the question to the AI holds the last failure, and nothing that the check expects",
    "after a failure of the platform or the AI, nothing of the try is left",
];

pub struct Setup {
    pub again: Arc<dyn BuildAgain>,
    pub fleet: Arc<dyn Fleet>,
    pub files: Arc<dyn Workspace>,
    /// Try 1, and the change still fits the new parent.
    pub fits: TryOrder,
    /// Try 2 for the same wish. The AI gives another change, and it fits.
    pub rebuilt: TryOrder,
    /// Try 3 for the same wish. The answer of the AI does not fit.
    pub useless: TryOrder,
    /// Try 1, while the platform or the AI can't be reached.
    pub not_now: TryOrder,
}

/// Runs every case.
pub async fn run(make: impl AsyncFn() -> Setup) {
    cases! { make;
        a_change_that_fits_is_carried_over_without_the_ai
        a_later_try_is_rebuilt_and_keeps_the_locked_check
        the_same_order_after_a_crash_gives_the_same_build
        an_answer_that_does_not_fit_costs_a_try_and_leaves_nothing
        what_we_do_not_know_costs_no_try_and_leaves_nothing
        the_check_is_the_one_of_the_order_and_not_of_the_old_build
    }
}

async fn build(setup: &Setup, order: &TryOrder) -> BuiltAgain {
    let made = setup.again.one_try(order).await.unwrap();
    let build = &made.build;
    assert_eq!(build.check, order.check, "the check is locked");
    assert_eq!(build.release, order.release);
    let hash = BuildHash::of(&order.parent.on, &build.files, &order.check);
    assert_eq!(build.hash, hash.unwrap());
    // What runs is what was hashed.
    let lease = setup.fleet.workspace(&build.clean_point).await.unwrap();
    let there = setup.files.read_all(lease.machine()).await.unwrap();
    lease.finish();
    assert!(!build.files.is_empty());
    for (path, hash) in &build.files {
        let file = there.iter().find(|file| file.path == *path);
        assert_eq!(Hash::of(&file.unwrap().content), *hash, "{path}");
    }
    made
}

async fn a_change_that_fits_is_carried_over_without_the_ai(setup: Setup) {
    let made = build(&setup, &setup.fits).await;
    assert_eq!(made.how, How::CarriedOver);
    let old = setup.fits.old.build.as_ref().unwrap();
    assert_eq!(made.build.made_by, old.made_by);
}

async fn a_later_try_is_rebuilt_and_keeps_the_locked_check(setup: Setup) {
    let first = build(&setup, &setup.fits).await;
    let second = build(&setup, &setup.rebuilt).await;
    assert_eq!(second.how, How::Rebuilt);
    assert_ne!(first.build.hash, second.build.hash);
    assert_ne!(first.build.clean_point, second.build.clean_point);
}

async fn the_same_order_after_a_crash_gives_the_same_build(setup: Setup) {
    let first = build(&setup, &setup.rebuilt).await;
    let left = Retire::Version(setup.rebuilt.version.clone());
    setup.fleet.retire(&left).await.unwrap();
    let again = build(&setup, &setup.rebuilt).await;
    assert_eq!(first.build.hash, again.build.hash);
    assert_eq!(first.build.change, again.build.change);
}

/// Nobody can start the version, so there is no clean point of it.
async fn is_nowhere(setup: &Setup, version: &VersionId) {
    use yours_core::ports::fleet::FleetError;
    use yours_core::serves::{Serves, World};
    let version = version.clone();
    let serves = Serves::Shared { version };
    let lease = setup.fleet.lease(&World::Live, &serves);
    assert_eq!(lease.await.map(drop), Err(FleetError::NotBuilt));
}

async fn an_answer_that_does_not_fit_costs_a_try_and_leaves_nothing(setup: Setup) {
    let answer = setup.again.one_try(&setup.useless).await;
    let Err(NoBuild::NotUsable { why }) = answer else {
        panic!("{answer:?}")
    };
    assert!(!why.is_empty(), "the next try needs the reason");
    is_nowhere(&setup, &setup.useless.version).await;
}

/// The release has given a label another text since the check was frozen.
async fn the_check_is_the_one_of_the_order_and_not_of_the_old_build(setup: Setup) {
    for order in [&setup.fits, &setup.rebuilt] {
        let mut order = order.clone();
        let old = order.old.build.as_mut().unwrap();
        old.check = looks_for(&old.check, "Colour");
        order.check = renamed(&old.check, "Colour", "Shade");
        build(&setup, &order).await;
    }
}

async fn what_we_do_not_know_costs_no_try_and_leaves_nothing(setup: Setup) {
    let answer = setup.again.one_try(&setup.not_now).await;
    assert!(matches!(answer, Err(NoBuild::NotNow { .. })), "{answer:?}");
    is_nowhere(&setup, &setup.not_now.version).await;
}
