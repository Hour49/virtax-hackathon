//! The program ends at every place, and again during the repair, and the ledger fails at every call.
//!
//! **At every moment,** also before the repair: no shared machine without an approval that counts.

use crate::outside::Trouble;
use crate::stage::{Going, OWNER, Stage, click};
use std::sync::atomic::Ordering;
use yours_core::version::Sharing;
use yours_sharing::shares::{Problem, Shares};
use yours_testkit::build::family;
use yours_testkit::places::Places;
use yours_testkit::run;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Scene {
    Approve,
    Refuse,
    TakeBack,
}

const SCENES: [Scene; 3] = [Scene::Approve, Scene::Refuse, Scene::TakeBack];

impl Scene {
    fn stage(self) -> Stage {
        match self {
            Self::Approve | Self::Refuse => Stage::waiting(),
            Self::TakeBack => Stage::shared(),
        }
    }

    async fn act(self, shares: &Shares) -> Result<(), Problem> {
        let (click, family) = (click(OWNER, "steps"), family("steps"));
        match self {
            Self::Approve => shares.approve(&click, &family).await,
            Self::Refuse => shares.refuse(&click, &family).await,
            Self::TakeBack => shares.take_back(&click).await,
        }
    }

    /// Before, and after.
    fn states(self) -> (Sharing, Sharing) {
        match self {
            Self::Approve => (Sharing::WaitingForOwner, Sharing::Shared),
            Self::Refuse => (Sharing::WaitingForOwner, Sharing::OwnerRefused),
            Self::TakeBack => (Sharing::Shared, Sharing::OwnerRefused),
        }
    }
}

/// Also in the middle: whatever the router reads now is safe.
fn is_safe(stage: &Stage) {
    let counts = stage
        .approval("steps")
        .is_some_and(|yes| yes.taken_back.is_none());
    assert!(!stage.is_shared("steps") || counts);
}

/// All of it happened, or nothing. The answer is whether it did.
fn all_or_nothing(scene: Scene, stage: &Stage) -> bool {
    let (before, after) = scene.states();
    let now = stage.sharing("steps");
    assert!(now == before || now == after, "{now:?}");
    let yes = stage.approval("steps");
    let counts = yes.is_some_and(|yes| yes.taken_back.is_none());
    assert_eq!(counts, now == Sharing::Shared, "{scene:?}: {now:?}");
    assert_eq!(stage.is_shared("steps"), counts);
    // In the scenes that begin without a shared machine, nobody starts one.
    assert_eq!(
        stage.has_shared_machine("steps"),
        scene == Scene::TakeBack && counts
    );
    now == after
}

#[test]
fn an_end_at_any_place_leaves_all_of_it_or_nothing() {
    for scene in SCENES {
        let (mut nothing, mut all) = (0, 0);
        for place in 1.. {
            let stage = scene.stage();
            let program = stage.program(Places::ending_at(place), None);
            let _ = Going::new(scene.act(&program.shares)).go_on();
            if program.places.passed() < place {
                break;
            }
            is_safe(&stage);
            stage.repair();
            if all_or_nothing(scene, &stage) {
                all += 1;
            } else {
                nothing += 1;
            }
        }
        assert!(nothing > 0 && all > 0, "{scene:?}: {nothing}, {all}");
    }
}

#[test]
fn a_second_end_during_the_repair_changes_nothing_about_that() {
    std::thread::scope(|threads| {
        for scene in SCENES {
            for start in 1..=4 {
                threads.spawn(move || {
                    let all = (start..).step_by(4);
                    for _ in all.take_while(|place| ends_twice(scene, *place)) {}
                });
            }
        }
    });
}

/// The second end is at every place of the repair. `false`: there is no such first place.
fn ends_twice(scene: Scene, place: usize) -> bool {
    for second in 1.. {
        let stage = scene.stage();
        let program = stage.program(Places::ending_at(place), None);
        let _ = Going::new(scene.act(&program.shares)).go_on();
        if program.places.passed() < place {
            return false;
        }
        let repair = stage.program(Places::ending_at(second), None);
        let _ = Going::new(repair.shares.tidy()).go_on();
        is_safe(&stage);
        stage.repair();
        all_or_nothing(scene, &stage);
        if repair.places.passed() < second {
            break;
        }
    }
    true
}

/// An `Ok` is true, whatever failed on the way. After an error, all of it or nothing.
#[test]
fn a_ledger_that_fails_once_leaves_all_of_it_or_nothing() {
    for scene in SCENES {
        for is_done in [false, true] {
            for at in 1.. {
                let stage = scene.stage();
                let program = stage.program(Places::default(), Some(Trouble { at, is_done }));
                let answer = run(scene.act(&program.shares));
                let calls = program.paper.calls.load(Ordering::Relaxed);
                is_safe(&stage);
                if answer.is_ok() {
                    let is_shared = scene == Scene::Approve;
                    assert_eq!(stage.is_shared("steps"), is_shared, "{scene:?}, {at}");
                }
                stage.repair();
                let happened = all_or_nothing(scene, &stage);
                assert!(answer.is_err() || happened, "{scene:?}, {at}, {is_done}");
                if calls < at {
                    assert_eq!(answer, Ok(()));
                    break;
                }
            }
        }
    }
}

/// An approval that could not be finished is taken back or carried through, and never half there.
#[test]
fn a_version_that_changed_under_the_owners_click_is_not_shared() {
    use yours_testkit::places::Hangs;
    let stage = Stage::waiting();
    let program = stage.program(Places::hanging_at("set_sharing", Hangs::Before), None);
    let (click, steps) = (click(OWNER, "steps"), family("steps"));
    let mut going = Going::new(program.shares.approve(&click, &steps));
    assert!(going.go_on().is_none() && program.places.is_hanging());
    drop(going);
    stage.change("steps", |row| row.sharing = Sharing::Candidate);
    let _ = run(stage.start().shares.tidy());
    stage.repair();
    assert!(!stage.is_shared("steps"));
    let yes = stage.approval("steps");
    assert!(
        yes.is_none_or(|yes| yes.taken_back.is_some()),
        "it would count for the next try"
    );
}
