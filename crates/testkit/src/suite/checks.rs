//! The suite for `Checks`: the form of a run, which whoever judges it relies on. What each step
//! finds on a page is tested in `crates/checks`.

use super::cases;
use std::sync::Arc;
use yours_core::formats::check::{Check, FailureReason, Step};
use yours_core::ids::FamilyId;
use yours_core::ports::fleet::TestWorld;
use yours_core::ports::versions::{CheckRun, CheckWorth, Checks, StepRun};

/// What `crates/checks` tests by itself.
pub const NOT_PROVEN: [&str; 4] = [
    "what each kind of step finds, and when a target is ambiguous",
    "a page that never ends, or is too large, is a failed step, and the check goes on as after any other",
    "a machine that cannot be reached is an error of the run: it says nothing about the version",
    "a record comes from the data service and not from the page",
];

pub struct Setup {
    pub checks: Arc<dyn Checks>,
    pub world: TestWorld,
    pub wish: FamilyId,
    /// It passes in this world.
    pub passes: Check,
    /// The second step of its first scene follows a link that does not exist. More steps follow it,
    /// and its second scene passes.
    pub misses_a_link: Check,
}

/// Runs every case.
pub async fn run(make: impl AsyncFn() -> Setup) {
    cases! { make;
        a_run_has_one_result_for_each_step
        a_failed_action_ends_its_scene_only
        the_same_check_gives_the_same_run
    }
}

fn steps(check: &Check) -> Vec<&Step> {
    let scenes = check.scenes.as_slice().iter();
    scenes.flat_map(|scene| scene.steps.as_slice()).collect()
}

impl Setup {
    async fn run(&self, check: &Check) -> CheckRun {
        let run = self.checks.run(check, Some(&self.wish), &self.world);
        run.await.unwrap()
    }
}

async fn a_run_has_one_result_for_each_step(setup: Setup) {
    let run = setup.run(&setup.passes).await;
    assert!(run.passed(&setup.passes));
    assert_eq!(run.steps.len(), steps(&setup.passes).len());
    // The owner's checks belong to no wish.
    let run = setup.checks.run(&setup.passes, None, &setup.world).await;
    assert!(run.unwrap().passed(&setup.passes));
}

async fn a_failed_action_ends_its_scene_only(setup: Setup) {
    let check = &setup.misses_a_link;
    let run = setup.run(check).await;
    assert_eq!(run.steps.len(), steps(check).len());
    assert_eq!(run.steps[0], StepRun::Passed);
    let StepRun::Failed(failure) = &run.steps[1] else {
        panic!("the link is missing")
    };
    assert_eq!(failure.reason, FailureReason::NotFound);
    let place = (u64::from(failure.scene), u64::from(failure.step));
    assert_eq!(place, (1, 2));
    let first = check.scenes.as_slice()[0].steps.as_slice().len();
    let (rest, second) = run.steps[2..].split_at(first - 2);
    assert!(rest.iter().all(|step| *step == StepRun::NotReached));
    assert!(second.iter().all(|step| *step == StepRun::Passed));
    assert!(!rest.is_empty() && !second.is_empty());
    assert_eq!(run.without_the_wish(check), CheckWorth::Useful);
}

async fn the_same_check_gives_the_same_run(setup: Setup) {
    let first = setup.run(&setup.misses_a_link).await;
    assert_eq!(setup.run(&setup.misses_a_link).await, first);
}
