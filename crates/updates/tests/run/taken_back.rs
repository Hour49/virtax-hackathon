//! Somebody used the change of another person, and an owner has taken it back (spec 13). They get the normal app at each page,
//! and their row still names the version. So an update doesn't count them any more.

use crate::stage::{GOOD, How, LOSES_ONE, Now, Stage, Wish, a_wish};
use yours_core::ports::ledger::Ledger;
use yours_core::sharing::{NamedWish, Open, OwnersNo, SharedWish};
use yours_core::version::OldVersionSafety::Unsafe;
use yours_core::version::{UpdateState, WishState};
use yours_testkit::build::{person, school_time};
use yours_testkit::run;

const AUTHOR: &str = "pupil-2";
/// `LOSES_ONE` loses the records of exactly this person.
const JOINED: &str = "pupil-1";

const fn steps(tries: &'static [&'static str]) -> Wish {
    a_wish("steps", &[AUTHOR, JOINED], tries, Some(Unsafe))
}

fn open(is_taken_back: bool) -> Open {
    let no = OwnersNo {
        by: person("teacher-1"),
        at: school_time(),
    };
    Open {
        offered: Some(school_time()),
        approved: None,
        taken_back: is_taken_back.then_some(no),
    }
}

/// `JOINED` has joined the wish of `AUTHOR`, and both have a record in it.
fn shared(tries: &'static [&'static str], is_taken_back: bool) -> Stage {
    let stage = Stage::new(&[steps(tries)]);
    let row = stage.version("steps");
    let wish = SharedWish {
        family: row.family.clone(),
        wishes: vec![NamedWish {
            version: row.id.clone(),
            family: row.family.clone(),
            build: row.build.as_ref().unwrap().hash.clone(),
            author: row.author.clone(),
        }],
        joined: [person(JOINED)].into(),
        factory: None,
        open: Some(open(is_taken_back)),
    };
    run(stage.ledger.add_shared_wish(&wish)).unwrap();
    stage
}

/// **Red when they still count:** no build keeps their records, so the author loses their own change with each update, because
/// of somebody who must not use it any more.
#[test]
fn whoever_lost_it_by_the_owners_no_does_not_break_the_next_build() {
    let stage = shared(&[LOSES_ONE; 3], true);
    let program = stage.updates();
    assert!(stage.check(&program));
    assert_eq!(stage.uses(AUTHOR), "steps, new");
    assert_eq!(stage.in_the_copies(JOINED), Vec::<Vec<String>>::new());
    // The no is not for the author, whose records are looked for as always.
    assert_eq!(
        stage.times_asked(&format!("records of {AUTHOR} in steps")),
        1
    );
    assert_eq!(stage.builds.orders().len(), 1, "no try was lost");
    // Nothing of theirs is thrown away.
    assert!(stage.has(JOINED, "steps", "kept"), "a record is lost");
}

/// Without a no they count, whether or not the owner has said yes to this build. Or the test above would say nothing.
#[test]
fn whoever_uses_it_still_counts() {
    let stage = shared(&[LOSES_ONE; 3], false);
    let program = stage.updates();
    assert!(stage.check(&program));
    assert_eq!(
        (stage.uses(AUTHOR), stage.uses(JOINED)),
        ("main".into(), "main".into())
    );
    assert!(!stage.in_the_copies(JOINED).is_empty());

    let stage = shared(&[GOOD], false);
    let program = stage.updates();
    assert!(stage.check(&program));
    assert_eq!(stage.uses(AUTHOR), "steps, new");
    assert_eq!(stage.uses(JOINED), "steps, new");
}

fn an_owner_says_no(stage: &Stage) {
    let family = stage.version("steps").family;
    let changed = stage
        .ledger
        .change_open(&family, Some(&open(false)), &open(true));
    run(changed).unwrap();
}

/// The no comes at any moment before the switch. The update looks again who uses what, so from then on their records are not looked
/// for, and the author comes along.
#[test]
fn a_no_during_the_tests_counts_at_once() {
    let mut states = vec![];
    for pieces in 1.. {
        let stage = shared(&[LOSES_ONE, GOOD], false);
        let program = stage.program();
        stage.begins(&program);
        for _ in 0..pieces {
            assert_eq!(run(program.updates.go_on()), Now::GoOn);
        }
        let state = stage.record().state;
        if state == UpdateState::Done {
            break;
        }
        an_owner_says_no(&stage);
        let looked = stage.in_the_copies(JOINED).len();
        assert_eq!(program.ends(), How::Switched, "after {pieces}");
        assert!(stage.check(&program), "after {pieces}");
        assert_eq!(stage.uses(AUTHOR), "steps, new", "after {pieces}");
        assert_eq!(stage.in_the_copies(JOINED).len(), looked, "after {pieces}");
        states.push(state);
    }
    states.dedup();
    assert!(states.contains(&UpdateState::Migrated), "{states:?}");
    assert!(states.contains(&UpdateState::Ready), "{states:?}");
}

/// What the clearing up leaves: each version, whether it has a build and whether it can start.
fn left(stage: &Stage) -> Vec<(String, WishState, bool, bool)> {
    let all = run(stage.ledger.versions()).unwrap().into_iter();
    let all = all.map(|row| {
        let has_build = row.build.is_some();
        (
            row.family.to_string(),
            row.state,
            has_build,
            row.cannot_start,
        )
    });
    all.collect()
}

/// The switch went by the records of all who counted then, and nobody came along. **A no between the switch and the clearing up
/// doesn't change what the switch has done.** Or the ledger would say that a build has passed which nobody got.
#[test]
fn a_no_after_the_switch_does_not_change_its_result() {
    let ends = |is_taken_back: bool| {
        let stage = shared(&[LOSES_ONE; 3], false);
        let program = stage.program();
        stage.begins(&program);
        while stage.record().state != UpdateState::Done {
            assert_eq!(run(program.updates.go_on()), Now::GoOn);
        }
        assert!(!stage.record().cleared_up);
        if is_taken_back {
            an_owner_says_no(&stage);
        }
        assert_eq!(program.ends(), How::Switched);
        assert!(stage.check(&program));
        assert_eq!(stage.uses(AUTHOR), "main");
        left(&stage)
    };
    assert_eq!(ends(true), ends(false));
}
