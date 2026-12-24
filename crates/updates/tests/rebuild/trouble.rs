//! What goes wrong, and what the run of the update hears. `NotUsable` uses up one of three tries, and so does
//! `NoAnswer`, but the next try hears nothing of that one. `NotNow` comes again, and counts against the version if the
//! plain new app works. `Ours` comes again without a limit. So nothing may end in it that a hostile version can cause,
//! and nothing that stays the same however often we ask.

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
    NoAnswer,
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

/// Everything that the fleet can say, and how a try ends if it says that while a main app is read. No code of a wish
/// runs there. So what can be over a moment later is ours, and three short failures cost nobody their version. The rest
/// stays the same however often we ask: without a limit, the update would wait for it for ever.
fn about_a_main_app() -> [(FleetError, Ends); 11] {
    [
        (LedgerError::Failed { why: why() }.into(), Ends::Ours),
        (FleetError::Full, Ends::Ours),
        (FleetError::StillStarting, Ends::Ours),
        (PlatformError::NotNow { why: why() }.into(), Ends::Ours),
        (PlatformError::Full { why: why() }.into(), Ends::Ours),
        (PlatformError::Gone.into(), Ends::Ours),
        (PlatformError::Unknown { why: why() }.into(), Ends::Ours),
        (FleetError::NotBuilt, Ends::NotNow),
        (FleetError::OtherBase, Ends::NotNow),
        (FleetError::CannotStart { why: why() }, Ends::NotNow),
        // A link in its files, say, or a key that virtax does not take.
        (PlatformError::Refused { why: why() }.into(), Ends::NotNow),
    ]
}

/// The same while the new version is published: on the main app, and on another wish. The change runs in that machine,
/// and the wish below it too. So only what no machine can cause is ours.
fn about_the_new_version() -> [(FleetError, Ends, Ends); 11] {
    let both = |error: FleetError, ends| (error, ends, ends);
    [
        both(LedgerError::Failed { why: why() }.into(), Ends::Ours),
        both(FleetError::Full, Ends::Ours),
        both(FleetError::StillStarting, Ends::NotNow),
        both(PlatformError::NotNow { why: why() }.into(), Ends::NotNow),
        both(PlatformError::Full { why: why() }.into(), Ends::NotNow),
        both(PlatformError::Gone.into(), Ends::NotNow),
        both(PlatformError::Unknown { why: why() }.into(), Ends::NotNow),
        both(FleetError::NotBuilt, Ends::NotNow),
        both(FleetError::OtherBase, Ends::NotNow),
        both(FleetError::CannotStart { why: why() }, Ends::NotUsable),
        // It can be our key, and then it is not about the change.
        (
            PlatformError::Refused { why: why() }.into(),
            Ends::NotNow,
            Ends::NotUsable,
        ),
    ]
}

/// How many questions each try pays for when nothing goes wrong.
const TRIES: [(u8, usize); 3] = [(1, 0), (2, 1), (3, 1)];

/// No machine of this app starts. Or it runs, and virtax says this when it is asked for its files.
fn while_it_is_read(app: App, error: &FleetError) -> Vec<Broken> {
    let mut all = vec![start(app, error.clone())];
    if let FleetError::Platform(error) = error {
        all.push(Broken {
            files: Some((app, error.clone())),
            ..Broken::default()
        });
    }
    all
}

/// The old main app is only read for the merge, and the new one in every try, also for a wish on another wish. No
/// question is paid for this trouble.
fn by_a_main_app() -> Vec<Case> {
    let mut all = vec![];
    for story in [Story::fits(), Story::fits().on_a_wish()] {
        for (error, ends) in about_a_main_app() {
            for broken in while_it_is_read(App::NewMain, &error) {
                for number in 1..=3 {
                    all.push(case(story.clone(), number, broken.clone(), ends, 0));
                }
            }
            for broken in while_it_is_read(App::OldMain, &error) {
                // What is gone does not come back, and the AI does not need it.
                let is_gone = error == FleetError::NotBuilt;
                let (ends, questions) = if is_gone {
                    (Ends::AsksTheAi, 1)
                } else {
                    (ends, 0)
                };
                all.push(case(story.clone(), 1, broken.clone(), ends, questions));
                all.push(case(story.clone(), 2, broken, Ends::AsksTheAi, 1));
            }
        }
    }
    all
}

/// Whoever made a wish can let its machine hide its files, or not start. Nobody needs that machine for its files, so
/// nothing happens, whatever is said about it, until the new version is published from the new parent.
fn by_a_wish() -> Vec<Case> {
    let mut all = vec![];
    let wish = || Story::fits().on_a_wish();
    for (number, questions) in TRIES {
        for (error, _) in about_a_main_app() {
            for broken in while_it_is_read(App::OldParent, &error) {
                all.push(case(wish(), number, broken, Ends::Well, questions));
            }
            for broken in while_it_is_read(App::WithWish, &error) {
                all.push(case(
                    Story::fits(),
                    number,
                    broken.clone(),
                    Ends::Well,
                    questions,
                ));
                all.push(case(wish(), number, broken, Ends::Well, questions));
            }
        }
        for (error, _, on_a_wish) in about_the_new_version() {
            for broken in while_it_is_read(App::NewParent, &error) {
                let ends = match broken.start {
                    Some(_) => on_a_wish,
                    None => Ends::Well,
                };
                all.push(case(wish(), number, broken, ends, questions));
            }
        }
    }
    all
}

/// `Rebuild` starts only the main app, so its trouble with that is no other than ours.
fn by_rebuild() -> Vec<Case> {
    let mut all = vec![];
    for (error, ends) in about_a_main_app() {
        for story in [Story::fits(), Story::fits().on_a_wish()] {
            let broken = answer(error.clone().into());
            all.push(case(story, 2, broken, ends, 1));
        }
    }
    // What may have been paid uses up a try, and what cost nothing waits. An answer that was cut off was too long, and
    // the next try has to hear that. The other three say nothing about the change. What is in the version can be why
    // the AI refuses, and never why nobody can ask it.
    for (error, ends) in [
        (ModelError::CutOff, Ends::NotUsable),
        (ModelError::NoText, Ends::NoAnswer),
        (ModelError::TimedOut, Ends::NoAnswer),
        (ModelError::Lost { why: why() }, Ends::NoAnswer),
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
        let mut ends = |story, error, retire, ends| {
            let broken = Broken {
                publish: Some(error),
                retire,
                ..Broken::default()
            };
            all.push(case(story, number, broken, ends, questions));
        };
        for (error, on_the_main_app, on_a_wish) in about_the_new_version() {
            ends(Story::fits(), error.clone(), None, on_the_main_app);
            ends(Story::fits().on_a_wish(), error, None, on_a_wish);
        }
        // What it left can't be removed, and only the run can go on with that. "Removing something" is ours, whatever
        // the reason is, and whatever went wrong before: a try that is used up, a go, or neither.
        for before in [
            FleetError::CannotStart { why: why() },
            FleetError::StillStarting,
            FleetError::Full,
        ] {
            for (retire, _) in about_a_main_app() {
                ends(Story::fits(), before.clone(), Some(retire), Ends::Ours);
            }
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
        (Ends::NoAnswer, Err(NoBuild::NoAnswer)) => {}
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
    for case in by_rebuild().iter().chain(&while_it_is_published()) {
        play(case, |_| {});
    }
}

/// Only this reason keeps the AI from writing too much once more.
#[test]
fn after_an_answer_that_was_cut_off_the_next_try_hears_that_it_was_too_long() {
    let stage = Stage::new(&Story::does_not_fit());
    stage.breaks(answer(ModelError::CutOff.into()));
    let ends = stage.tries(&stage.order(1));
    let Err(NoBuild::NotUsable { why }) = ends else {
        panic!("{ends:?}");
    };
    assert_eq!(why, "The answer was cut off. Make a smaller change.");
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

/// Only a removal that failed leaves something, and then the run comes again.
#[test]
fn nothing_is_left_after_an_error() {
    let all = [
        by_a_main_app(),
        by_a_wish(),
        by_rebuild(),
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
