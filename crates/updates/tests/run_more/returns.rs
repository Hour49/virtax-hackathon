//! A new version has the state of the old one from its first moment: accepted. Nobody gets it for that
//! before the update is over, not even its author.

use crate::outside::until_it_ends;
use crate::stage::{BROKEN, GOOD, How, Now, Stage, Wish, a_wish, id};
use yours_core::choice::{NoReturn, may_return};
use yours_core::ports::ledger::Ledger;
use yours_core::sharing::{NamedWish, Open, OwnersNo, SharedWish};
use yours_core::version::OldVersionSafety::{Safe, Unsafe};
use yours_core::version::{UpdateState, VersionRecord, WishState};
use yours_testkit::build::{family, person, version};
use yours_testkit::places::{Hangs, Places};
use yours_testkit::run;

/// One comes along at once, one at the second try, and one never.
const SCHOOL: [Wish; 3] = [
    a_wish("good", &["pupil-1"], &[GOOD], None),
    a_wish("second", &["pupil-2"], &[BROKEN, GOOD], Some(Safe)),
    a_wish("never", &["pupil-3"], &[BROKEN; 3], Some(Unsafe)),
];

/// The versions that an update has made, and that are still there.
fn new_ones(stage: &Stage) -> Vec<VersionRecord> {
    let mut all = run(stage.ledger.versions()).unwrap();
    all.retain(|row| row.id.as_str() != row.family.as_str() && row.build.is_some());
    all
}

/// Its author asks for it by its ID.
fn asks_for(stage: &Stage, version: &VersionRecord) -> Result<(), NoReturn> {
    let updates = run(stage.ledger.updates()).unwrap();
    may_return(&version.author, version, None, &updates)
}

fn nobody_gets_a_new_one(stage: &Stage) -> usize {
    let new = new_ones(stage);
    for version in &new {
        assert_eq!(version.state, WishState::Accepted);
        let state = stage.record().state;
        let answer = asks_for(stage, version);
        assert_eq!(answer, Err(NoReturn::Updating), "{state:?}: {version:?}");
    }
    new.len()
}

/// Also between the switch and the clearing up, when a build that failed is still there and is one for the
/// live release.
#[test]
fn nobody_gets_a_new_version_before_the_update_is_over() {
    let stage = Stage::new(&SCHOOL);
    let program = stage.program();
    stage.begins(&program);
    let mut seen = Vec::new();
    while !stage.record().cleared_up {
        if nobody_gets_a_new_one(&stage) > 0 {
            seen.push(stage.record().state);
        }
        // An old one can be used until the switch, and then nobody knows yet if it is safe.
        let old = asks_for(&stage, &stage.version("never"));
        let is_over = stage.record().state == UpdateState::Done;
        assert_eq!(old.is_err(), is_over);
        run(program.updates.go_on());
    }
    seen.dedup();
    let states = [
        UpdateState::Migrated,
        UpdateState::VersionsTested,
        UpdateState::Ready,
        UpdateState::Done,
    ];
    assert_eq!(seen, states);

    let new = new_ones(&stage);
    let families: Vec<_> = new.iter().map(|row| row.family.as_str()).collect();
    assert_eq!(new.len(), 2, "{families:?}");
    for version in &new {
        assert_eq!(asks_for(&stage, version), Ok(()));
    }
    let never = asks_for(&stage, &stage.version("never"));
    assert_eq!(never, Err(NoReturn::NotUsable));
}

/// The owner stops it at any moment. The old ones can be used all the time, and the new ones never.
#[test]
fn nobody_gets_a_new_version_of_an_update_that_was_stopped() {
    let mut had_new_ones = 0;
    for pieces in 0.. {
        let stage = Stage::new(&SCHOOL);
        let program = stage.program();
        stage.begins(&program);
        for _ in 0..pieces {
            assert_eq!(run(program.updates.go_on()), Now::GoOn);
        }
        if stage.record().state == UpdateState::Done {
            break;
        }
        let made = new_ones(&stage);
        assert_eq!(run(program.updates.stop("another day")), Ok(()));
        had_new_ones += nobody_gets_a_new_one(&stage);
        assert!(matches!(program.ends(), How::Stopped { .. }));
        for version in made {
            let version = stage.version(version.id.as_str());
            assert_eq!(asks_for(&stage, &version), Err(NoReturn::NotUsable));
        }
        for wish in SCHOOL {
            assert_eq!(asks_for(&stage, &stage.version(wish.id)), Ok(()));
        }
    }
    assert!(had_new_ones > 5, "{had_new_ones}");
}

/// The program ends after the new version was saved and before the update knows of it.
#[test]
fn nobody_gets_a_new_version_that_the_update_does_not_know_yet() {
    let stage = Stage::new(&SCHOOL[..1]);
    let program = stage.start(Places::hanging_at("replace_version", Hangs::After));
    run(program.updates.recover()).unwrap();
    stage.begins(&program);
    while until_it_ends(program.updates.go_on()).is_some() {}
    assert_eq!(stage.candidate("good"), None);
    assert_eq!(nobody_gets_a_new_one(&stage), 1);
}

#[test]
fn a_version_is_only_for_its_author_and_whoever_joined_it() {
    let stage = Stage::new(&SCHOOL[..1]);
    let good = stage.version("good");
    let other = person("pupil-2");
    assert_eq!(
        may_return(&other, &good, None, &[]),
        Err(NoReturn::NotTheirs)
    );
    assert_eq!(may_return(&good.author, &good, None, &[]), Ok(()));
    for state in [WishState::Trying, WishState::Checking, WishState::Refused] {
        let not_yet = VersionRecord {
            state,
            ..good.clone()
        };
        let answer = may_return(&good.author, &not_yet, None, &[]);
        assert_eq!(answer, Err(NoReturn::NotUsable));
    }
    assert_eq!(good.id, id("good"));

    // Somebody's wish was only named as alike. Another person joined.
    let joined = person("pupil-3");
    let mut shared = SharedWish {
        family: good.family.clone(),
        wishes: vec![NamedWish {
            version: version("plan"),
            family: family("plan"),
            build: good.build.as_ref().unwrap().hash.clone(),
            author: other.clone(),
        }],
        joined: [joined.clone()].into(),
        factory: None,
        open: None,
    };
    let back = |who, shared: &SharedWish| may_return(who, &good, Some(shared), &[]);
    assert_eq!(back(&joined, &shared), Ok(()));
    assert_eq!(back(&good.author, &shared), Ok(()));
    assert_eq!(back(&other, &shared), Err(NoReturn::NotTheirs));
    let gone = VersionRecord {
        cannot_start: true,
        ..good.clone()
    };
    let answer = may_return(&joined, &gone, Some(&shared), &[]);
    assert_eq!(answer, Err(NoReturn::NotUsable));
    // An owner took it back, for everybody but its author.
    shared.open = Some(Open {
        offered: None,
        approved: None,
        taken_back: Some(OwnersNo {
            by: person("teacher-1"),
            at: yours_testkit::build::school_time(),
        }),
    });
    assert_eq!(back(&joined, &shared), Err(NoReturn::NotTheirs));
    assert_eq!(back(&good.author, &shared), Ok(()));
    shared.open = None;
    shared.family = family("another");
    assert_eq!(back(&joined, &shared), Err(NoReturn::NotTheirs));
}
