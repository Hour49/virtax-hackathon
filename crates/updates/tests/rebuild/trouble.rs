//! What goes wrong, and what the run of the update hears. `NotUsable` uses up one of three tries. `NotNow` comes
//! again, and counts against the version if the plain new app works. `Ours` comes again without a limit, so nothing
//! that a hostile version can cause may end in it.

use crate::outside::{App, Broken};
use crate::stage::{NOTHING, Stage, Story, same};
use yours_core::ports::fleet::FleetError;
use yours_core::ports::ledger::LedgerError;
use yours_core::ports::model::ModelError;
use yours_core::ports::platform::PlatformError;
use yours_core::ports::updates::{How, NoBuild};
use yours_core::ports::versions::RebuildError;

/// What a machine or a service says about its trouble. The reason of `NotUsable` goes to the AI, so it never
/// has these words.
const WORDS: &str = "words of somebody else";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ends {
    /// As without the trouble.
    Well,
    /// The same try asks the AI, and builds what it says.
    AsksTheAi,
    NotUsable,
    NotNow,
    Ours,
}

struct Case {
    story: Story,
    number: u8,
    broken: Broken,
    ends: Ends,
    /// How many questions are paid until then.
    questions: usize,
}

fn case(story: Story, number: u8, broken: Broken, ends: Ends, questions: usize) -> Case {
    Case {
        story,
        number,
        broken,
        ends,
        questions,
    }
}

fn start(app: App, error: FleetError) -> Broken {
    Broken {
        start: Some((app, error)),
        ..Broken::default()
    }
}

fn why() -> String {
    WORDS.to_owned()
}

/// A machine is there, and does not do what it should. Whatever runs in it can cause each of these.
fn a_machine_that_does_not_help(app: App) -> Vec<Broken> {
    let files = [
        PlatformError::Refused { why: why() },
        PlatformError::NotNow { why: why() },
        PlatformError::Full { why: why() },
        PlatformError::Gone,
        PlatformError::Unknown { why: why() },
    ];
    let files = files.into_iter().map(|error| Broken {
        files: Some((app, error)),
        ..Broken::default()
    });
    let cannot_start = start(app, FleetError::CannotStart { why: why() });
    files.chain([cannot_start]).collect()
}

/// No version can cause these.
fn our_own() -> [FleetError; 4] {
    [
        FleetError::Full,
        FleetError::StillStarting,
        PlatformError::Unknown { why: why() }.into(),
        LedgerError::Failed { why: why() }.into(),
    ]
}

/// How many questions each try pays for when nothing goes wrong.
const TRIES: [(u8, usize); 3] = [(1, 0), (2, 1), (3, 1)];

/// The old main app is only read for the merge, and the new one in every try, also for a wish on another wish. Nobody
/// can break them on purpose, so this is our own trouble, and no question is paid for it.
fn by_a_main_app() -> Vec<Case> {
    let mut all = vec![];
    for story in [Story::fits(), Story::fits().on_a_wish()] {
        for broken in a_machine_that_does_not_help(App::OldMain) {
            all.push(case(story.clone(), 1, broken, Ends::NotNow, 0));
        }
        for broken in a_machine_that_does_not_help(App::NewMain) {
            for number in 1..=3 {
                all.push(case(story.clone(), number, broken.clone(), Ends::NotNow, 0));
            }
        }
        // What is gone does not come back.
        let gone = start(App::OldMain, FleetError::NotBuilt);
        all.push(case(story, 1, gone, Ends::AsksTheAi, 1));
    }
    all
}

/// Whoever made a wish can let its machine do each of these. Nobody needs that machine for its files, so nothing
/// happens, until the new version is published from the new parent.
fn by_a_wish() -> Vec<Case> {
    let mut all = vec![];
    let wish = || Story::fits().on_a_wish();
    for (number, questions) in TRIES {
        for app in [App::OldParent, App::WithWish] {
            let gone = start(app, FleetError::NotBuilt);
            for broken in a_machine_that_does_not_help(app).into_iter().chain([gone]) {
                all.push(case(wish(), number, broken, Ends::Well, questions));
            }
        }
        for broken in a_machine_that_does_not_help(App::WithWish) {
            all.push(case(Story::fits(), number, broken, Ends::Well, questions));
        }
        for broken in a_machine_that_does_not_help(App::NewParent) {
            let does_not_start = broken.start.is_some();
            let ends = if does_not_start {
                Ends::NotUsable
            } else {
                Ends::Well
            };
            all.push(case(wish(), number, broken, ends, questions));
        }
    }
    all
}

fn by_us_or_the_ai() -> Vec<Case> {
    let mut all = vec![];
    let wish = || Story::fits().on_a_wish();
    for error in our_own() {
        for story in [Story::fits(), wish()] {
            let broken = start(App::OldMain, error.clone());
            all.push(case(story.clone(), 1, broken.clone(), Ends::NotNow, 0));
            all.push(case(story.clone(), 2, broken, Ends::AsksTheAi, 1));
            for number in 1..=3 {
                let broken = start(App::NewMain, error.clone());
                all.push(case(story.clone(), number, broken, Ends::NotNow, 0));
            }
        }
        for (number, questions) in TRIES {
            for app in [App::OldParent, App::WithWish] {
                let broken = start(app, error.clone());
                all.push(case(wish(), number, broken, Ends::Well, questions));
            }
            // Only when the new version is published from it.
            let broken = start(App::NewParent, error.clone());
            all.push(case(wish(), number, broken, Ends::NotNow, questions));
        }
        // The new parent was read before, so this is not its fault.
        let broken = answer(error.into());
        let wish = Story::fits().on_a_wish();
        all.push(case(wish, 2, broken, Ends::NotNow, 1));
    }
    // What may have been paid uses up a try, and what cost nothing waits. What is in the version can be why the AI
    // refuses, and never why nobody can ask it.
    for (error, ends) in [
        (ModelError::CutOff, Ends::NotUsable),
        (ModelError::NoText, Ends::NotUsable),
        (ModelError::TimedOut, Ends::NotUsable),
        (ModelError::Lost { why: why() }, Ends::NotUsable),
        (ModelError::Busy, Ends::Ours),
        (ModelError::CapReached, Ends::Ours),
        (ModelError::Unavailable { why: why() }, Ends::Ours),
        (ModelError::Refused { why: why() }, Ends::NotNow),
    ] {
        for number in 1..=3 {
            let broken = answer(error.clone().into());
            all.push(case(Story::does_not_fit(), number, broken, ends, 1));
        }
    }
    all
}

fn answer(error: RebuildError) -> Broken {
    Broken {
        answer: Some(error),
        ..Broken::default()
    }
}

/// With and without a question before it.
fn while_it_is_published() -> Vec<Case> {
    let mut all = vec![];
    for (number, questions) in [(1, 0), (2, 1)] {
        let mut ends = |error, retire, ends| {
            let broken = Broken {
                publish: Some(error),
                retire,
                ..Broken::default()
            };
            all.push(case(Story::fits(), number, broken, ends, questions));
        };
        let cannot_start = || FleetError::CannotStart { why: why() };
        ends(cannot_start(), None, Ends::NotUsable);
        // Something can be left, and only the run can go on with that.
        ends(cannot_start(), Some(FleetError::Full), Ends::NotNow);
        for error in our_own() {
            ends(error.clone(), None, Ends::NotNow);
            ends(error, Some(FleetError::StillStarting), Ends::NotNow);
        }
    }
    all
}

/// The first answer of this case. Then nothing is broken any more, and the same order makes the build that it
/// would have made without the trouble.
fn play(case: &Case, looks: impl FnOnce(&Stage)) {
    let what = format!("try {}, {:?}", case.number, case.broken);
    let undisturbed = Stage::new(&case.story);
    let build = same(undisturbed.good(&undisturbed.order(case.number)));

    let stage = Stage::new(&case.story);
    let order = stage.order(case.number);
    stage.breaks(case.broken.clone());
    let answer = stage.tries(&order);
    match (case.ends, &answer) {
        (Ends::Well, Ok(made)) => assert_eq!(same(made.clone()), build, "{what}"),
        (Ends::AsksTheAi, Ok(made)) => assert_eq!(made.how, How::Rebuilt, "{what}"),
        (Ends::NotUsable, Err(NoBuild::NotUsable { why })) => {
            assert!(!why.is_empty() && !why.contains(WORDS), "{what}: {why}");
        }
        (Ends::NotNow, Err(NoBuild::NotNow { .. })) => {}
        (Ends::Ours, Err(NoBuild::Ours { .. })) => {}
        (ends, _) => panic!("{what}: {ends:?}, and not {answer:?}"),
    }
    assert_eq!(stage.asked().len(), case.questions, "{what}");
    looks(&stage);

    stage.breaks(Broken::default());
    stage.retire(&order.version);
    assert_eq!(same(stage.good(&order)), build, "{what}");
}

#[test]
fn every_error_has_its_answer() {
    for case in by_us_or_the_ai().iter().chain(&while_it_is_published()) {
        play(case, |_| {});
    }
}

#[test]
fn trouble_with_a_main_app_waits_and_pays_for_nothing() {
    for case in &by_a_main_app() {
        play(case, |_| {});
    }
}

/// It does not start, or it runs and hides its files. That holds up nobody.
#[test]
fn a_hostile_machine_can_only_spoil_the_try_that_is_published_from_it() {
    for case in &by_a_wish() {
        play(case, |_| {});
    }
}

/// Only a removal that failed leaves something, and then the answer is `NotNow`.
#[test]
fn nothing_is_left_after_an_error() {
    let all = [
        by_a_main_app(),
        by_a_wish(),
        by_us_or_the_ai(),
        while_it_is_published(),
    ];
    for case in all.iter().flatten() {
        let removes = case.broken.retire.is_none();
        if removes && !matches!(case.ends, Ends::Well | Ends::AsksTheAi) {
            play(case, |stage| {
                let what = format!("try {}, {:?}", case.number, case.broken);
                assert_eq!(stage.left(), NOTHING, "{what}");
                let version = stage.order(case.number).version;
                let app = stage.app_of(&version);
                assert_eq!(app, Err(FleetError::NotBuilt), "{what}");
            });
        }
    }
}
