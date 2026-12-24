//! A wish on top of other wishes, from its first question to its trial. What the app below it is comes from the ledger.
//! Nobody asks the machine of another wish for its files, because whoever made that wish decides what it says.

use super::outside::Trouble;
use super::stage::{Idea, Stage, ana};
use crate::accept::{Problem, Stands, Trying};
use crate::build::{End, NotYet};
use crate::change::parse;
use crate::versions::{GONE, WRONG};
use std::collections::BTreeMap;
use yours_core::ids::{Hash, VersionId};
use yours_core::ports::fleet::FleetError;
use yours_core::ports::ledger::Ledger;
use yours_core::ports::versions::{Rebuild, RebuildError, RebuildOrder};
use yours_core::text::Text;
use yours_core::version::{VersionRecord, WishState};
use yours_testkit::build::{release, version, wish};
use yours_testkit::run;
use yours_testkit::school::School;

/// The third wish of Ana. The first one has changed the page of the main app, the second one has made a page, and this
/// one changes the line of the first.
fn marks() -> Idea {
    Idea {
        id: "marks",
        family: "c09e",
        parent: wish("plans"),
        words: "I want to see my marks.",
        page: "My marks",
        change: "CHANGE 1\nFILE pages/home.php\nSEARCH\nmy home\nREPLACE\nmy home\nMy marks\nOne\nEND\nDONE\n"
            .to_owned(),
        ..Idea::steps()
    }
}

fn its_id() -> VersionId {
    version("marks")
}

/// Ana uses `plans`, which stands on `steps`. Nobody has asked for `marks` yet.
fn on_two_wishes(they_lie: bool) -> Stage {
    let plans = Idea {
        parent: wish("steps"),
        ..Idea::plans()
    };
    let below = [Idea::steps(), plans];
    let ideas = [&below[..], &[marks()]].concat();
    let stage = Stage::with(School::invented(), &ideas);
    stage.machines.lie(they_lie);
    let trials = stage.program();
    for idea in &below {
        stage.build(idea);
        let id = version(idea.id);
        run(trials.start(&ana(), &id)).unwrap();
        run(trials.yes(&ana(), &id)).unwrap();
    }
    stage.outside.forget();
    stage
}

/// And `marks` has passed its check.
fn ready(they_lie: bool) -> Stage {
    let stage = on_two_wishes(they_lie);
    stage.build(&marks());
    stage
}

fn starts(stage: &Stage) -> Result<Stands, Problem> {
    run(stage.program().start(&ana(), &its_id()))
}

fn trying(stands: Result<Stands, Problem>) -> Trying {
    match stands {
        Ok(Stands::Trying(trying)) => *trying,
        other => panic!("{other:?}"),
    }
}

/// Every machine lies that can, each time in another way: from the first question about `steps` on. What Ana reads before
/// a yes, what the ledger keeps and what is in their app stay the same to the letter.
#[test]
fn a_trial_is_the_same_whatever_the_machines_say() {
    let tries = |they_lie: bool| {
        let stage = ready(they_lie);
        let shown = trying(starts(&stage));
        let others = stage.machines.asked_for_files();
        let is_main = others.iter().all(|point| *point == stage.base);
        assert!(is_main, "{others:?}, and the main app is {:?}", stage.base);
        let build = stage.record("marks").build.unwrap();
        let files = stage.files(&stage.their_fork());
        (shown, build, files, stage.model.asked())
    };
    let honest = tries(false);
    let expected = [
        ("pages/home.php", "my home\nMy marks\nOne\n"),
        ("pages/plans.php", "My plans\nOne\n"),
        ("pages/steps.php", "My steps\nOne\n"),
        ("pages/tasks.php", "tasks\n"),
    ];
    let expected = expected.map(|(path, text)| (path.to_owned(), Hash::of(text.as_bytes())));
    assert_eq!(honest.2, BTreeMap::from(expected));
    assert_eq!(tries(true), honest);
}

/// The first half went well, and by now the ledger says something else. Nothing is published, no trial begins, and Ana can
/// try another wish.
#[test]
fn a_wish_whose_app_cannot_be_made_again_ends() {
    let ends = |change: &dyn Fn(&Stage)| {
        let stage = ready(false);
        change(&stage);
        let before = (stage.row(&ana()), stage.left());
        let answer = starts(&stage);
        assert!(!stage.outside.calls().contains(&"publish"), "{answer:?}");
        assert_eq!((stage.row(&ana()), stage.left()), before, "{answer:?}");
        let record = stage.record("marks");
        let state = (record.state, record.build);
        assert_eq!(state, (WishState::NotBuilt, None), "{answer:?}");
        assert!(stage.open().is_empty(), "{answer:?}");
        answer
    };
    let one = release("release-1");
    let no_base = ends(&|stage| run(stage.ledger.remove_base(&one)).unwrap());
    assert_eq!(no_base, Err(Problem::Changed));
    for id in ["steps", "plans"] {
        for (what, goes) in GONE {
            let answer = ends(&|stage| stage.machines.change_version(id, goes));
            assert_eq!(answer, Err(Problem::Changed), "{id}: {what}");
        }
        for (what, breaks) in WRONG {
            let build = ready(false).record(id).build.unwrap();
            let answer = ends(&|stage| {
                let breaks = |row: &mut VersionRecord| breaks(row.build.as_mut().unwrap());
                stage.machines.change_version(id, breaks);
            });
            let Err(Problem::Owner { why }) = answer else {
                panic!("{id}: {what}: {answer:?}")
            };
            // Nothing else says which one it is.
            assert!(why.contains(build.hash.0.as_str()), "{id}: {what}: {why}");
            assert!(!why.contains("secret"), "{id}: {what}: {why}");
        }
    }
}

/// The calls so far that ask the ledger for what is below.
fn looks(stage: &Stage) -> Vec<usize> {
    let calls = stage.outside.calls().into_iter().enumerate();
    let looks = calls.filter(|(_, name)| ["base", "version"].contains(name));
    let looks: Vec<_> = looks.map(|(number, _)| number).collect();
    // The main app, and the two wishes.
    assert!(looks.len() >= 3, "{looks:?}");
    looks
}

/// It says nothing about the versions below. Each of these calls gets no answer once: the wish waits, and then it goes on.
#[test]
fn a_ledger_that_does_not_answer_ends_no_wish() {
    let undisturbed = on_two_wishes(false);
    let made = match undisturbed.ask(&marks()) {
        Ok(End::Checked(made)) => *made,
        other => panic!("{other:?}"),
    };
    for number in looks(&undisturbed) {
        let stage = on_two_wishes(false);
        stage.outside.trouble(number, Trouble::Lost);
        let first = stage.ask(&marks());
        assert!(
            matches!(first, Err(NotYet::Later { .. })),
            "call {number}: {first:?}"
        );
        assert_eq!(stage.checked("marks"), made, "call {number}");
    }

    let undisturbed = ready(false);
    let shown = trying(starts(&undisturbed));
    for number in looks(&undisturbed) {
        let stage = ready(false);
        stage.outside.trouble(number, Trouble::Lost);
        let first = starts(&stage);
        assert!(
            matches!(first, Err(Problem::Later { .. })),
            "call {number}: {first:?}"
        );
        assert_eq!(trying(starts(&stage)), shown, "call {number}");
    }
}

/// "Gone" would leave the version behind, or ask again for nothing.
#[test]
fn a_ledger_that_does_not_answer_is_no_missing_version_for_a_rebuild() {
    let order = RebuildOrder {
        version: its_id(),
        new_parent: wish("plans"),
        release: release("release-1"),
        words: Text::new(marks().words).unwrap(),
        old_change: parse(&marks().change).unwrap(),
        names: ready(false).checked("marks").check.names,
        try_number: 1,
        last_failure: None,
    };
    let rebuilds = |stage: &Stage| run(stage.builder().rebuild(&order));
    let undisturbed = ready(false);
    let made = rebuilds(&undisturbed).unwrap();
    for number in looks(&undisturbed) {
        let stage = ready(false);
        stage.outside.trouble(number, Trouble::Lost);
        let first = rebuilds(&stage);
        let is_ours = matches!(first, Err(RebuildError::Fleet(FleetError::Ledger(_))));
        assert!(is_ours, "call {number}: {first:?}");
        assert_eq!(rebuilds(&stage).as_ref(), Ok(&made), "call {number}");
    }
}
