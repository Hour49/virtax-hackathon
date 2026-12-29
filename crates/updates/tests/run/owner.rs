//! "A person decides": a page looks different, and all else fits.

use crate::stage::{GOOD, LOOKS_NEW, Now, Stage, Wish, a_wish, answer};
use yours_core::ports::versions::LastFailure;
use yours_core::version::OldVersionSafety::{Safe, Unsafe};
use yours_core::version::{OldVersionSafety, UpdateState};
use yours_testkit::run;
use yours_updates::plan::Refused;
use yours_updates::run::{NotDone, OwnerSays};

const fn asks(old: OldVersionSafety) -> [Wish; 2] {
    [
        a_wish("steps", &["pupil-1"], &[LOOKS_NEW, GOOD], Some(old)),
        a_wish("good", &["pupil-2"], &[GOOD], None),
    ]
}

#[test]
fn the_update_waits_for_the_owner_also_after_a_restart() {
    let stage = Stage::new(&asks(Unsafe));
    let program = stage.program();
    stage.begins(&program);
    let questions = program.questions();
    assert_eq!(questions.len(), 1);
    let candidate = stage.candidate("steps").unwrap();
    assert_eq!(questions[0].version.as_str(), "steps");
    assert_eq!(questions[0].new, candidate.version);
    assert_eq!(questions[0].build, candidate.build);

    let asked = stage.asked().len();
    for _ in 0..3 {
        // The program ends without a word, and the next one asks the same.
        let program = stage.program();
        assert_eq!(program.questions(), questions);
        assert_eq!(program.questions(), questions);
    }
    assert_eq!(stage.asked().len(), asked, "nothing is tested again");
    assert_eq!(stage.record().state, UpdateState::Migrated);
    assert_eq!(stage.uses("pupil-1"), "steps, old");
    assert_eq!(stage.uses("pupil-2"), "good, old");

    let program = stage.program();
    let yes = answer(&questions[0], true);
    assert_eq!(run(program.updates.owner_says(&yes)), Ok(()));
    assert_eq!(program.goes_on(), Now::NoUpdate);
    assert!(stage.check(&program));
    assert_eq!(stage.uses("pupil-1"), "steps, new");
    assert_eq!(stage.builds.orders().len(), 2);
}

/// Whoever asks later why it came along has to find that the owner did not see everything.
#[test]
fn the_row_says_if_the_yes_was_also_to_something_unseen() {
    for also_unseen in [true, false] {
        let stage = Stage::new(&asks(Unsafe));
        let program = stage.program();
        stage.begins(&program);
        let question = program.questions().remove(0);
        let yes = OwnerSays {
            also_unseen,
            ..answer(&question, true)
        };
        assert_eq!(run(program.updates.owner_says(&yes)), Ok(()));
        let said = stage.candidate("steps").unwrap().owner.unwrap();
        assert_eq!((said.is_fine, said.also_unseen), (true, also_unseen));
    }
}

#[test]
fn a_no_makes_the_try_fail_and_the_next_one_knows_why() {
    let stage = Stage::new(&asks(Unsafe));
    let program = stage.program();
    stage.begins(&program);
    let question = program.questions().remove(0);
    let no = answer(&question, false);
    assert_eq!(run(program.updates.owner_says(&no)), Ok(()));
    assert_eq!(program.goes_on(), Now::NoUpdate);
    assert!(stage.check(&program));
    assert_eq!(stage.uses("pupil-1"), "steps, new");
    let orders = stage.builds.orders().into_iter();
    let mut its = orders.filter(|order| order.old.id.as_str() == "steps");
    let second = its.nth(1).unwrap();
    assert_eq!(second.number, 2);
    // The row doesn't say which of the two it was. Without the second one, the AI could look for something that isn't there.
    let why = "a page looks different from before, or a list is read in smaller pieces, and the owner did not want \
               that";
    let why = why.to_owned();
    assert_eq!(second.last_failure, Some(LastFailure::OtherTest { why }));
}

/// Their people don't go to a version that nobody has said yes to.
#[test]
fn without_an_answer_nobody_goes_to_the_new_version() {
    for (old, to) in [(Safe, "steps, old"), (Unsafe, "main")] {
        let stage = Stage::new(&asks(old));
        let program = stage.program();
        stage.begins(&program);
        program.questions();
        assert_eq!(run(program.updates.go_without_the_owner()), Ok(()));
        // That is stored.
        let program = stage.program();
        assert_eq!(program.goes_on(), Now::NoUpdate);
        assert!(stage.check(&program));
        assert_eq!(stage.uses("pupil-1"), to);
        assert_eq!(stage.uses("pupil-2"), "good, new");
        assert_eq!(stage.version("steps").cannot_start, old == Unsafe);
    }
}

#[test]
fn an_answer_counts_only_for_the_question_that_was_asked() {
    let stage = Stage::new(&asks(Unsafe));
    let program = stage.program();
    stage.begins(&program);
    let early = run(program.updates.go_without_the_owner());
    assert!(matches!(early, Err(NotDone::Refused(_))), "{early:?}");
    let question = program.questions().remove(0);
    let mut other = answer(&question, true);
    other.build = stage.candidate("good").unwrap().build;
    let refused = run(program.updates.owner_says(&other));
    assert_eq!(refused, Err(Refused::OtherBuild.into()));
    // Nobody asked about this one: it is the same as before.
    other.version = yours_testkit::build::version("good");
    let refused = run(program.updates.owner_says(&other));
    assert_eq!(refused, Err(Refused::NotAsked.into()));
    assert_eq!(program.questions(), [question]);
}

#[test]
fn without_an_update_there_is_nothing_to_answer() {
    let stage = Stage::new(&asks(Unsafe));
    let program = stage.program();
    stage.begins(&program);
    let question = program.questions().remove(0);
    let yes = answer(&question, true);
    run(program.updates.owner_says(&yes)).unwrap();
    program.goes_on();
    for refused in [
        run(program.updates.owner_says(&yes)),
        run(program.updates.go_without_the_owner()),
        run(program.updates.stop("too late")),
    ] {
        assert_eq!(refused, Err(NotDone::NoUpdate));
    }
    assert!(stage.check(&program), "the update stays as it was");
}
