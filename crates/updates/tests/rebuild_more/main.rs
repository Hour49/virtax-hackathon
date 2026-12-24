//! What the first tests of one try (`tests/rebuild`) leave open. They use the same stage.
#![allow(
    dead_code,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing
)]

#[path = "../rebuild/apply.rs"]
mod apply;
#[path = "../rebuild/outside.rs"]
mod outside;
#[path = "../rebuild/stage.rs"]
mod stage;

use outside::{App, Broken, Outside};
use stage::{NOTHING, Stage, Story};
use std::sync::{Arc, Mutex};
use yours_core::Answer;
use yours_core::formats::check::{Failure, FailureReason, Observed, StepKind};
use yours_core::formats::{FormatOne, Route};
use yours_core::lease::GivenBack;
use yours_core::ports::fleet::FleetError;
use yours_core::ports::platform::PlatformError;
use yours_core::ports::updates::{BuildAgain, How, NoBuild, TryOrder};
use yours_core::ports::versions::{LastFailure, Rebuild, RebuildError, RebuildOrder, Rebuilt};
use yours_testkit::run;
use yours_updates::rebuild::{Ports, Rebuilder};

/// What a machine says about its trouble. The reason of `NotUsable` goes to the AI, so it never has these.
const WORDS: &str = "words of somebody else";

/// The AI, and what there is while it thinks.
struct Looks {
    outside: Arc<Outside>,
    there: Mutex<Vec<Vec<String>>>,
}

impl Rebuild for Looks {
    fn rebuild<'a>(&'a self, order: &'a RebuildOrder) -> Answer<'a, Rebuilt, RebuildError> {
        let there = self.outside.platform.everything();
        self.there.lock().unwrap().push(there);
        Rebuild::rebuild(&*self.outside, order)
    }
}

/// An answer can take ten minutes, and every machine takes up room.
#[test]
fn no_machine_waits_while_the_ai_thinks() {
    let asks = |story: Story, number: u8, has_old_parent: bool| {
        let stage = Stage::new(&story);
        let before = stage.outside.platform.everything();
        let looks = Arc::new(Looks {
            outside: stage.outside.clone(),
            there: Mutex::default(),
        });
        let again = Rebuilder::new(Ports {
            fleet: stage.outside.clone(),
            workspace: stage.outside.clone(),
            rebuild: looks.clone(),
        });
        let mut order = stage.order(number);
        order.old_parent = order.old_parent.filter(|_| has_old_parent);
        run(again.one_try(&order)).unwrap();
        assert_eq!(*looks.there.lock().unwrap(), [before], "try {number}");
        // The fleet hears that nobody needs them any more, and not that somebody forgot them.
        let given_back = stage.outside.fleet.given_back();
        let all_finished = given_back
            .iter()
            .all(|(_, how)| *how == GivenBack::Finished);
        assert!(all_finished, "{given_back:?}");
    };
    asks(Story::does_not_fit(), 1, true);
    asks(Story::fits(), 1, false);
    asks(Story::fits(), 2, true);
    asks(Story::fits().on_a_wish(), 3, true);
}

fn start(app: App, error: FleetError) -> Broken {
    Broken {
        start: Some((app, error)),
        ..Broken::default()
    }
}

/// The answer to this order while this is broken. Nothing is left of it, and afterwards the same order goes well.
fn answers(story: &Story, number: u8, broken: Broken) -> Result<How, NoBuild> {
    let stage = Stage::new(story);
    let order = stage.order(number);
    stage.breaks(broken);
    let answer = stage.tries(&order).map(|made| made.how);
    if let Err(error) = &answer {
        assert_eq!(stage.left(), NOTHING);
        let goes_to_the_ai = matches!(error, NoBuild::NotUsable { .. });
        assert!(
            !goes_to_the_ai || !error.to_string().contains(WORDS),
            "{error}"
        );
    }
    stage.breaks(Broken::default());
    stage.retire(&order.version);
    stage.good(&order);
    answer
}

fn costs_a_try(answer: &Result<How, NoBuild>) -> bool {
    match answer {
        Err(NoBuild::NotUsable { .. } | NoBuild::NoAnswer) => true,
        Err(NoBuild::NotNow { .. } | NoBuild::Ours { .. }) => false,
        Ok(how) => panic!("{how:?}"),
    }
}

/// No version can remove a clean point. Whoever did it, the run reads the row of the parent again.
#[test]
fn a_new_parent_that_is_gone_is_our_own_trouble() {
    for number in 1..=3 {
        for story in [Story::fits(), Story::fits().on_a_wish()] {
            let answer = answers(&story, number, start(App::NewParent, FleetError::NotBuilt));
            assert!(!costs_a_try(&answer), "try {number}: {answer:?}");
        }
    }
}

/// Somebody can say no to a trial while its update goes on. There is nothing to ask about and nothing to start.
#[test]
fn an_old_version_without_a_build_waits_for_the_next_look_of_the_run() {
    let stage = Stage::new(&Story::fits());
    for number in 1..=3 {
        let mut order: TryOrder = stage.order(number);
        order.old.build = None;
        let answer = stage.tries(&order);
        assert!(matches!(answer, Err(NoBuild::NotNow { .. })), "{answer:?}");
    }
    assert_eq!(stage.outside.places.calls(), NOTHING);
    stage.good(&stage.order(1));
}

fn why() -> String {
    WORDS.to_owned()
}

/// The two errors that a guest can cause at the start of a machine: it hangs, or it ends its machine at once.
fn by_a_guest() -> [FleetError; 2] {
    [
        FleetError::CannotStart { why: why() },
        PlatformError::Refused { why: why() }.into(),
    ]
}

#[test]
fn a_machine_that_ends_itself_holds_up_nobody() {
    let (on_a_wish, on_the_main_app) = (Story::fits().on_a_wish(), Story::fits());
    for error in by_a_guest() {
        for (story, app) in [
            (&on_a_wish, App::OldParent),
            (&on_a_wish, App::WithWish),
            (&on_the_main_app, App::WithWish),
        ] {
            let answer = answers(story, 1, start(app, error.clone()));
            assert_eq!(answer, Ok(How::CarriedOver), "{app:?}: {error:?}");
        }
        // When the new version is published from it.
        let broken = start(App::NewParent, error.clone());
        only_a_wish_as_parent_costs_a_try(2, &broken);
        // `Rebuild` starts only main apps, so this is never about the parent.
        let broken = Broken {
            answer: Some(error.into()),
            ..Broken::default()
        };
        for story in [&on_a_wish, &on_the_main_app] {
            let answer = answers(story, 2, broken.clone());
            assert!(!costs_a_try(&answer), "{broken:?}: {answer:?}");
        }
    }
    // While the fork for the new version starts, with and without a question before it.
    let [_, refused] = by_a_guest();
    let broken = Broken {
        publish: Some(refused),
        ..Broken::default()
    };
    for number in 1..=2 {
        only_a_wish_as_parent_costs_a_try(number, &broken);
    }
}

/// Nobody can cause that on purpose, and the change still fits. A question would only put new code in the place of
/// code that has passed. If the old parent is another wish, it can cause the same, and nobody needs its machine.
#[test]
fn a_short_trouble_with_the_old_main_app_pays_no_question() {
    let troubles = |app: App| {
        let no_answer = PlatformError::Unknown { why: why() };
        let while_it_is_read = Broken {
            files: Some((app, no_answer)),
            ..Broken::default()
        };
        let at_its_start = by_a_guest().map(|error| start(app, error));
        at_its_start.into_iter().chain([while_it_is_read])
    };
    for story in [Story::fits(), Story::fits().on_a_wish()] {
        for broken in troubles(App::OldMain) {
            let stage = Stage::new(&story);
            let order = stage.order(1);
            stage.breaks(broken.clone());
            let answer = stage.tries(&order).map(|made| made.how);
            // Which of the two it is, `rebuild/trouble.rs` says.
            assert!(!costs_a_try(&answer), "{broken:?}: {answer:?}");
            // The trouble is over, and the same try comes again.
            stage.breaks(Broken::default());
            assert_eq!(stage.good(&order).how, How::CarriedOver);
            assert_eq!(stage.asked(), []);
        }
    }
    for broken in troubles(App::OldParent) {
        let stage = Stage::new(&Story::fits().on_a_wish());
        stage.breaks(broken);
        assert_eq!(stage.good(&stage.order(1)).how, How::CarriedOver);
        assert_eq!(stage.asked(), []);
    }
}

/// The next try hears the reason, and after the last one the owner reads it. In that machine runs the code of the
/// parent and that of the change, and virtax can call off a start by itself. So the reason blames neither.
#[test]
fn nobody_is_blamed_for_a_machine_that_ends_while_it_is_published() {
    let hears = |broken: Broken| {
        let stage = Stage::new(&Story::fits().on_a_wish());
        stage.breaks(broken);
        match stage.tries(&stage.order(1)) {
            Err(NoBuild::NotUsable { why }) => why,
            other => panic!("{other:?}"),
        }
    };
    let published = |error: FleetError| {
        hears(Broken {
            publish: Some(error),
            ..Broken::default()
        })
    };
    let [hangs, ends] = by_a_guest();
    // Nobody looks at the parent alone, so nobody can say that it was the parent.
    let parent = hears(start(App::NewParent, ends.clone()));
    let ended = published(ends);
    assert_eq!(parent, ended);
    assert!(!ended.contains("built on"), "{ended}");
    assert_ne!(ended, published(hangs), "as if it were the change");
}

/// Nobody can break the main app on purpose.
fn only_a_wish_as_parent_costs_a_try(number: u8, broken: &Broken) {
    let of_a_wish = answers(&Story::fits().on_a_wish(), number, broken.clone());
    assert!(costs_a_try(&of_a_wish), "{broken:?}: {of_a_wish:?}");
    let of_the_main_app = answers(&Story::fits(), number, broken.clone());
    let is_ours = !costs_a_try(&of_the_main_app);
    assert!(is_ours, "{broken:?}: {of_the_main_app:?}");
}

/// The errors that the first tests don't have. Each one says that it is not about what runs in the machine.
#[test]
fn whatever_else_the_fleet_says_is_our_own_trouble() {
    for error in [
        FleetError::OtherBase,
        PlatformError::NotNow { why: why() }.into(),
        PlatformError::Full { why: why() }.into(),
        PlatformError::Gone.into(),
    ] {
        for app in [App::OldMain, App::NewMain, App::NewParent] {
            let answer = answers(&Story::fits().on_a_wish(), 1, start(app, error.clone()));
            assert!(!costs_a_try(&answer), "{app:?}: {error:?}: {answer:?}");
        }
        // Nobody needs these machines.
        for app in [App::OldParent, App::WithWish] {
            let answer = answers(&Story::fits().on_a_wish(), 1, start(app, error.clone()));
            assert_eq!(answer, Ok(How::CarriedOver), "{app:?}: {error:?}");
        }
    }
}

/// How long the page was is something about it too, and the same failure has to give the same question.
#[test]
fn the_ai_does_not_hear_that_a_page_was_cut() {
    let asked = |truncated: bool| {
        let stage = Stage::new(&Story::fits());
        let observed = Observed {
            path: Route::new("/notes").unwrap(),
            status: Some(200.try_into().unwrap()),
            text: "Ana wrote three notes".to_owned(),
            truncated,
        };
        let failure = Failure {
            version: FormatOne,
            scene: 1.try_into().unwrap(),
            step: 2.try_into().unwrap(),
            operation: StepKind::ExpectText,
            reason: FailureReason::ExpectationFailed,
            observed,
        };
        let order = TryOrder {
            last_failure: Some(LastFailure::CheckFailed(failure)),
            ..stage.order(2)
        };
        stage.good(&order);
        stage.asked()
    };
    assert_eq!(asked(true), asked(false));
}
