//! The pages that the owner compares are there before the question, and gone after the update.

use crate::outside::until_it_ends;
use crate::stage::{
    BROKEN, GOOD, LOOKS_NEW, LOOKS_NEW_TOO, NEW, Now, Program, Stage, Wish, a_wish, answer,
    two_pages,
};
use yours_core::ids::BuildHash;
use yours_core::ports::kept_pages::KeptPagesError;
use yours_core::version::OldVersionSafety::Unsafe;
use yours_core::version::{Part, UpdateState, Verdict};
use yours_testkit::build::{release, update};
use yours_testkit::kept_pages::KeptCall;
use yours_testkit::places::Places;
use yours_testkit::run;

const ASKS: [Wish; 3] = [
    a_wish(
        "steps",
        &["pupil-1"],
        &[BROKEN, LOOKS_NEW, LOOKS_NEW_TOO],
        Some(Unsafe),
    ),
    a_wish("good", &["pupil-2"], &[GOOD], None),
    a_wish("dark", &["pupil-3"], &[LOOKS_NEW], Some(Unsafe)),
];

fn begun(wishes: &[Wish]) -> (Stage, Program) {
    let stage = Stage::new(wishes);
    let program = stage.program();
    stage.begins(&program);
    (stage, program)
}

/// The version and the build of everything that is kept.
fn kept(stage: &Stage) -> Vec<(String, BuildHash)> {
    let all = stage.kept.all().into_iter();
    all.map(|one| {
        assert_eq!(one.differs, two_pages());
        assert_eq!(one.update, stage.record().id);
        (one.version.to_string(), one.build)
    })
    .collect()
}

fn is_asked_about(stage: &Stage, id: &str) -> Option<BuildHash> {
    let new = stage.candidate(id)?;
    let verdict = new.found.get(&Part::Comparison);
    (verdict == Some(&Verdict::LooksDifferent)).then_some(new.build)
}

#[test]
fn each_question_has_its_pages_also_after_a_restart() {
    let (stage, program) = begun(&ASKS);
    let mut asked: Vec<_> = program.questions().into_iter().collect();
    asked.sort_by_key(|one| one.version.to_string());
    let expected: Vec<_> = asked
        .iter()
        .map(|one| (one.version.to_string(), one.build.clone()))
        .collect();
    assert_eq!(expected.len(), 2);
    assert_eq!(kept(&stage), expected);
    assert_eq!(stage.program().questions().len(), 2);
    assert_eq!(kept(&stage), expected);
}

/// The next try of a version has pages of its own. Those of the last one would show the wrong app.
#[test]
fn a_no_and_another_try_leave_only_the_new_pages() {
    let (stage, program) = begun(&ASKS);
    let first = is_asked_about(&stage, "steps");
    assert_eq!(first, None);
    let questions = program.questions();
    let steps = questions.iter().find(|one| one.version.as_str() == "steps");
    run(program.updates.owner_says(&answer(steps.unwrap(), false))).unwrap();
    let next = program.questions();
    let build = |id: &str| is_asked_about(&stage, id).unwrap();
    assert_ne!(steps.unwrap().build, build("steps"));
    assert_eq!(next.len(), 2);
    let expected = ["dark", "steps"].map(|id| (id.to_owned(), build(id)));
    assert_eq!(kept(&stage), expected);
}

/// If the ledger knew the question first and the program ended, the owner would never see the pages: a
/// comparison that has an answer does not come again.
#[test]
fn wherever_the_program_ends_no_question_is_without_its_pages() {
    let mut questions = 0;
    for place in 1.. {
        let stage = Stage::new(&ASKS[2..]);
        let program = stage.start(Places::ending_at(place));
        until_it_ends(async {
            if program.updates.recover().await.is_ok() {
                let _ = program.updates.begin(&release(NEW)).await;
            }
        });
        program.goes_as_far_as_it_can();
        if program.places.passed() < place {
            break;
        }
        let updates = run(yours_core::ports::ledger::Ledger::updates(&*stage.ledger));
        if updates.unwrap().is_empty() {
            continue;
        }
        if let Some(build) = is_asked_about(&stage, "dark") {
            assert_eq!(kept(&stage), [("dark".to_owned(), build)], "place {place}");
            questions += 1;
        }
        let program = stage.start(Places::default());
        while run(program.updates.recover()).is_err() {}
        if program.goes_on() != Now::NoUpdate {
            let build = is_asked_about(&stage, "dark").unwrap();
            assert_eq!(kept(&stage), [("dark".to_owned(), build)], "place {place}");
            run(program.updates.stop("enough")).unwrap();
            assert_eq!(program.goes_on(), Now::NoUpdate);
        }
        // It looks that no pages are left.
        assert!(!stage.check(&program), "nobody said yes");
    }
    assert!(questions > 0, "it never ended with a question");
}

fn disk_is_full() -> KeptPagesError {
    let why = "the disk is full".to_owned();
    KeptPagesError::Failed { why }
}

/// It is our own failure, so it costs the version nothing, and the update waits.
#[test]
fn pages_that_cannot_be_stored_are_no_question_yet() {
    let (stage, program) = begun(&ASKS[2..]);
    for _ in 0..4 {
        stage.kept.faults.next(KeptCall::Keep, disk_is_full());
        let why = program.why_not_now();
        assert!(why.contains("the disk is full"), "{why}");
        assert_eq!(is_asked_about(&stage, "dark"), None);
        assert_eq!(stage.rounds("dark"), 0, "the round is given back");
        assert_eq!(stage.worlds(), 0);
    }
    assert_eq!(program.questions().len(), 1);
    assert_eq!(kept(&stage).len(), 1);
    assert_eq!(stage.builds.orders().len(), 1, "it is still the first try");
}

/// They are copies of what real people wrote, so the update is not over while one is left.
#[test]
fn they_go_away_with_the_update_however_it_ends() {
    for is_switched in [true, false] {
        let (stage, program) = begun(&ASKS);
        let questions = program.questions();
        if is_switched {
            for one in &questions {
                run(program.updates.owner_says(&answer(one, true))).unwrap();
            }
        } else {
            run(program.updates.stop("I changed my mind")).unwrap();
        }
        assert_eq!(kept(&stage).len(), 2, "the owner may think again");
        for _ in 0..2 {
            stage.kept.faults.next(KeptCall::Remove, disk_is_full());
            let why = program.why_not_now();
            assert!(why.contains("the disk is full"), "{why}");
            assert!(!stage.record().cleared_up);
        }
        let state = if is_switched {
            UpdateState::Done
        } else {
            UpdateState::Stopped
        };
        assert_eq!(stage.record().state, state);
        assert_eq!(program.goes_on(), Now::NoUpdate);
        assert_eq!(stage.check(&program), is_switched);
        assert_eq!(stage.kept.all(), []);
    }
}

#[test]
fn only_the_pages_of_this_update_are_removed() {
    let (stage, program) = begun(&ASKS[2..]);
    program.questions();
    let mut other = stage.kept.all().remove(0);
    other.update = update("another-update");
    let store: &dyn yours_core::ports::kept_pages::KeptPages = &*stage.kept;
    run(store.keep(&other)).unwrap();
    run(program.updates.stop("enough")).unwrap();
    assert_eq!(program.goes_on(), Now::NoUpdate);
    assert_eq!(stage.kept.all(), [other]);
}

/// Everything passes or fails without a person, so nobody has to look at anything.
#[test]
fn without_a_question_nothing_is_kept() {
    let wishes = [
        a_wish("good", &["pupil-2"], &[GOOD], None),
        a_wish("lost", &["pupil-3"], &[BROKEN; 3], Some(Unsafe)),
    ];
    let (stage, program) = begun(&wishes);
    while stage.record().state != UpdateState::Ready {
        assert_eq!(run(program.updates.go_on()), Now::GoOn);
        assert_eq!(stage.kept.all(), []);
    }
}
