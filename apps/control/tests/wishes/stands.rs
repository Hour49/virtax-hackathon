//! What the stores say, and what the page shows then. The person is `pupil-1`, whose name the test data has.

use control::manage::wishes::places::Unsure;
use control::manage::wishes::stands::{
    Answers, App, At, Became, Built, Choice, Earlier, Facts, NotHere, Now, Unclear,
};
use yours_core::access::PersonAccess;
use yours_core::ids::OperationId;
use yours_core::serves::AppVersion;
use yours_core::text::Text;
use yours_core::time::Time;
use yours_core::version::{
    OldVersionSafety, OldVersionTest, TestedVersion, UpdateRecord, UpdateState, VersionRecord,
    WishState, WishWords,
};
use yours_testkit::build::{
    asked, built, family, person, release, school_time, update, version, wish,
};
use yours_wishes::accept::{Problem, Stands, Trying};
use yours_wishes::build::{Doing, End, Look, No, NotNoticed, NotYet};
use yours_wishes::owner::ForOwner;

/// Each wish has words of its own: its name.
fn words(id: &str) -> WishWords {
    Text::new(format!("the words of {id}")).unwrap()
}

/// Not built, or not yet.
fn at(id: &str, state: WishState) -> VersionRecord {
    VersionRecord {
        state,
        words: words(id),
        ..asked(id)
    }
}

/// They said yes to it, and it works with `release-1`.
fn kept(id: &str) -> VersionRecord {
    VersionRecord {
        words: words(id),
        ..built(id)
    }
}

/// An update made this version of the wish `of`, for `release-2`.
fn again(id: &str, of: &str) -> VersionRecord {
    let mut record = VersionRecord {
        family: family(of),
        words: words(of),
        ..kept(id)
    };
    record.build.as_mut().unwrap().release = release("release-2");
    record
}

fn on(parent: &str, record: VersionRecord) -> VersionRecord {
    VersionRecord {
        parent: wish(parent),
        ..record
    }
}

fn of_ben(record: VersionRecord) -> VersionRecord {
    VersionRecord {
        author: person("pupil-2"),
        ..record
    }
}

/// `uses`: `main` or a version.
fn facts(uses: &str, versions: &[VersionRecord]) -> Facts {
    let uses = AppVersion::try_from(uses.to_owned()).unwrap();
    Facts {
        person: person("pupil-1"),
        access: PersonAccess::new_person().move_to(uses).unwrap(),
        versions: versions.to_vec(),
        updates: vec![],
    }
}

fn an_update(to: &str, state: UpdateState, cleared_up: bool) -> UpdateRecord {
    UpdateRecord {
        id: update("update-1"),
        from: release("release-1"),
        to: release(to),
        state,
        switch: None::<OperationId>,
        versions: [].into(),
        used_before: [].into(),
        lost_switches: 0,
        later_copies: 0,
        without_the_owner: false,
        why_stopped: None,
        cleared_up,
    }
}

fn sent() -> Time {
    Time::from_seconds(school_time().seconds() - 240).unwrap()
}

fn working(doing: Doing, try_number: u8) -> Built {
    Built::Working {
        since: sent(),
        doing,
        try_number,
    }
}

/// The trial has not begun, and nothing is wrong.
fn builder_says(built: Built) -> Answers {
    Answers {
        built,
        tried: Ok(None),
        waits: false,
        before: 0,
        asks_if_okay: true,
    }
}

fn trials_say(tried: Result<Option<Stands>, Problem>) -> Answers {
    Answers {
        tried,
        ..builder_says(Built::Checked)
    }
}

fn trying() -> Trying {
    Trying {
        wish: version("steps"),
        until: school_time().plus(86_400),
        says: "It ticks two steps.".to_owned(),
        not_noticed: vec![NotNoticed {
            block: 1,
            file: "pages/steps.php".to_owned().try_into().unwrap(),
            with: vec![],
        }],
        not_looked_at: vec![],
        cards: vec![],
        owner_checks: yours_wishes::build::OwnerChecks::Passed,
    }
}

/// What the page is about when `steps` is the only wish of this person.
fn now(uses: &str, record: VersionRecord, answers: &Answers) -> Result<Now, Unclear> {
    let page = facts(uses, &[kept("colours"), record]).page(Some(answers));
    page.map(|page| page.now)
}

#[test]
fn an_open_wish_shows_what_is_done_with_it() {
    use WishState::{Asked, Building, Checking, Sorted};
    let words = || words("steps");
    let at_work = |at, try_number| Now::Working {
        words: words(),
        since: Some(sent()),
        at,
        try_number,
        asks_if_okay: true,
    };
    for (state, doing, shows) in [
        (
            Asked,
            working(Doing::Nothing, 1),
            Now::InLine {
                words: words(),
                before: 0,
            },
        ),
        (
            Asked,
            working(Doing::WritesTest, 1),
            at_work(At::WritesTest, 1),
        ),
        (
            Sorted,
            working(Doing::WritesTest, 3),
            at_work(At::WritesTest, 3),
        ),
        (
            Building,
            working(Doing::WritesCode, 2),
            at_work(At::WritesCode, 2),
        ),
        (
            Checking,
            working(Doing::RunsTest, 2),
            at_work(At::RunsTest, 2),
        ),
        (
            Checking,
            Built::Checked,
            Now::Working {
                words: words(),
                since: None,
                at: At::GetsReady,
                try_number: 1,
                asks_if_okay: true,
            },
        ),
    ] {
        let answers = builder_says(doing.clone());
        let shown = now("main", at("steps", state), &answers);
        assert_eq!(shown, Ok(shows), "{doing:?}");
    }
}

#[test]
fn a_wish_in_line_says_how_many_come_first() {
    let answers = Answers {
        before: 3,
        ..builder_says(working(Doing::Nothing, 1))
    };
    let shows = Now::InLine {
        words: words("steps"),
        before: 3,
    };
    let shown = now("main", at("steps", WishState::Asked), &answers);
    assert_eq!(shown, Ok(shows));
}

/// "We are building it" would not be true then.
#[test]
fn trouble_of_our_own_comes_first() {
    use WishState::{Asked, Building, Checking, Sorted};
    for (state, built) in [
        (Asked, working(Doing::Nothing, 1)),
        (Asked, working(Doing::WritesTest, 1)),
        (Sorted, working(Doing::WritesTest, 3)),
        (Building, working(Doing::WritesCode, 2)),
        (Checking, working(Doing::RunsTest, 2)),
        (Checking, Built::Checked),
    ] {
        let answers = Answers {
            waits: true,
            ..builder_says(built.clone())
        };
        let waits = Now::Waits {
            words: words("steps"),
        };
        let shown = now("main", at("steps", state), &answers);
        assert_eq!(shown, Ok(waits), "{built:?}");
    }
}

/// The row in the live database counts. The ledger follows it a moment later.
#[test]
fn a_trial_and_its_end_come_from_the_trials() {
    let tried = VersionRecord {
        state: WishState::Trying,
        ..kept("steps")
    };
    let says = |uses, stands| now(uses, tried.clone(), &trials_say(Ok(Some(stands))));
    let unsure = Unsure {
        places: vec!["the new page".to_owned()],
        parts: vec!["It still passed without part 1 (pages/steps.php).".to_owned()],
    };
    let ready = Now::Ready {
        words: words("steps"),
        trying: trying(),
        unsure,
    };
    assert_eq!(says("main", Stands::Trying(Box::new(trying()))), Ok(ready));
    let own = Now::Own {
        words: Some(words("steps")),
    };
    assert_eq!(says("steps", Stands::Accepted), Ok(own.clone()));
    let over = Now::Over {
        words: words("steps"),
    };
    assert_eq!(says("main", Stands::Ended), Ok(over.clone()));

    // Written down, so nobody has to say it any more.
    let silent = Answers {
        tried: Err(Problem::NoSuchWish),
        ..builder_says(Built::NoAnswer)
    };
    assert_eq!(now("steps", kept("steps"), &silent), Ok(own));
    assert_eq!(now("main", kept("steps"), &silent), Ok(Now::Normal));
    let colours = Now::Own {
        words: Some(words("colours")),
    };
    assert_eq!(now("colours", kept("steps"), &silent), Ok(colours));
    assert_eq!(
        now("main", at("steps", WishState::Refused), &silent),
        Ok(over)
    );
}

#[test]
fn a_wish_that_came_to_nothing_says_why() {
    let not_built = |answers| now("main", at("steps", WishState::NotBuilt), &answers);
    let no = |no| Now::NotBuilt {
        words: words("steps"),
        no,
    };
    let answers = builder_says(Built::No(No::Scripts));
    assert_eq!(not_built(answers), Ok(no(No::Scripts)));
    let changed = Now::OutOfDate {
        words: words("steps"),
    };
    assert_eq!(not_built(trials_say(Err(Problem::Changed))), Ok(changed));
    let why = "the build does not start".to_owned();
    let reason = ForOwner::DoesNotStart;
    let owner = Problem::Owner {
        reason,
        why: why.clone(),
    };
    let told = No::Owner { reason, why };
    assert_eq!(not_built(trials_say(Err(owner))), Ok(no(told)));
}

/// "If you change to the normal app, this wish ends." So it has to look like that at once, and not only
/// when the builder comes to its end minutes later.
#[test]
fn a_wish_for_another_app_is_out_of_date_and_not_open() {
    use WishState::{Asked, Building, Checking, Sorted};
    for state in [Asked, Sorted, Building, Checking] {
        let answers = builder_says(working(Doing::WritesCode, 1));
        let shows = now("colours", at("steps", state), &answers);
        let expected = Now::OutOfDate {
            words: words("steps"),
        };
        assert_eq!(shows, Ok(expected.clone()), "{state:?}");
        assert!(!expected.is_open());
        // Back on the app that it is made for, it goes on.
        let on_colours = on("colours", at("steps", state));
        let shows = now("colours", on_colours, &answers).unwrap();
        assert!(
            matches!(shows, Now::Working { .. }) && shows.is_open(),
            "{shows:?}"
        );
    }
}

/// Another wish is only taken when none is open.
#[test]
fn only_what_can_still_become_their_app_is_open() {
    let words = || words("steps");
    let no = No::NoCode;
    for (now, is_open) in [
        (Now::NoWish, false),
        (
            Now::Again {
                words: words(),
                card: None,
            },
            false,
        ),
        (
            Now::InLine {
                words: words(),
                before: 1,
            },
            true,
        ),
        (
            Now::Working {
                words: words(),
                since: None,
                at: At::GetsReady,
                try_number: 1,
                asks_if_okay: true,
            },
            true,
        ),
        (Now::Waits { words: words() }, true),
        (
            Now::Ready {
                words: words(),
                trying: trying(),
                unsure: Unsure::default(),
            },
            true,
        ),
        (
            Now::Own {
                words: Some(words()),
            },
            false,
        ),
        (Now::Normal, false),
        (Now::Over { words: words() }, false),
        (Now::NotBuilt { words: words(), no }, false),
        (Now::OutOfDate { words: words() }, false),
    ] {
        assert_eq!(now.is_open(), is_open, "{now:?}");
    }
}

/// "Nothing is wrong" would be a guess, and so would "it failed".
#[test]
fn without_an_answer_nobody_guesses() {
    let later = || Problem::Later {
        kind: "virtax: no answer",
        why: "the disk of machine-7".to_owned(),
    };
    let checking = || at("steps", WishState::Checking);
    // With an answer it works, so what follows fails because there is none.
    assert!(now("main", checking(), &builder_says(Built::Checked)).is_ok());
    for answers in [
        builder_says(Built::NoAnswer),
        trials_say(Err(later())),
        trials_say(Err(Problem::Updating)),
        // It says that a trial runs, and the ledger has no build that could tell what is in it.
        trials_say(Ok(Some(Stands::Trying(Box::new(trying()))))),
    ] {
        let error = now("main", checking(), &answers).unwrap_err();
        assert!(!error.to_string().contains("machine-7"), "{error}");
    }
    let nobody_was_asked = facts("main", &[checking()]).page(None);
    assert!(nobody_was_asked.is_err());
}

#[test]
fn the_builders_answer_is_read_as_it_is() {
    let doing = Look::Working {
        since: sent(),
        doing: Doing::RunsTest,
        try_number: 2,
        asks_if_okay: true,
    };
    let why = || "the wish of ana".to_owned();
    for (says, built) in [
        (Ok(doing), working(Doing::RunsTest, 2)),
        (
            Ok(Look::Ended(End::No(No::Scripts))),
            Built::No(No::Scripts),
        ),
        (Err(NotYet::NoSuchWish), Built::NotAWish),
        (Err(NotYet::Later { why: why() }), Built::NoAnswer),
        (Err(NotYet::Running), Built::NoAnswer),
    ] {
        assert_eq!(Built::from(says), built);
    }
}

#[test]
fn the_page_is_about_the_open_wish_or_else_the_latest() {
    use WishState::{Asked, Checking, NotBuilt, Refused, Trying};
    let about = |uses, versions: &[VersionRecord]| {
        let facts = facts(uses, versions);
        facts.wish().map(|wish| wish.id.to_string())
    };
    let is = |id: &str| Some(id.to_owned());
    assert_eq!(about("main", &[]), None);
    assert_eq!(about("main", &[of_ben(at("bens", Asked))]), None);
    let two = [
        at("one", Refused),
        at("two", NotBuilt),
        of_ben(at("bens", Asked)),
    ];
    assert_eq!(about("main", &two), is("two"));
    // The first is open again, because they are back on the app that it is made for.
    for state in [Asked, Checking, Trying] {
        let made = [
            at("one", state),
            on("one", at("two", state)),
            at("three", NotBuilt),
        ];
        assert_eq!(about("main", &made), is("one"), "{state:?}");
        assert_eq!(about("colours", &made), is("three"), "{state:?}");
    }
    // After an update, `one` has a new version. It is still an older wish than `two`.
    let updated = [kept("one"), at("two", Refused), again("one-again", "one")];
    assert_eq!(about("one-again", &updated), is("two"));
    // Of one wish, the version in use counts, else the newest.
    let updated = [kept("one"), again("one-again", "one")];
    assert_eq!(about("one", &updated), is("one"));
    assert_eq!(about("main", &updated), is("one-again"));
}

fn app(id: &str, of: &str, is: Choice) -> App {
    App {
        version: wish(id),
        words: Some(words(of)),
        is,
    }
}

fn normal(is: Choice) -> App {
    App {
        version: AppVersion::Main,
        words: None,
        is,
    }
}

fn apps(uses: &str, versions: &[VersionRecord], updates: Vec<UpdateRecord>) -> Vec<App> {
    let facts = Facts {
        updates,
        ..facts(uses, versions)
    };
    let page = facts.page_of_the_app();
    let answers = builder_says(Built::No(No::Scripts));
    // The list is the same, whatever the page is about.
    assert_eq!(facts.page(Some(&answers)).unwrap().apps, page.apps);
    page.apps
}

#[test]
fn there_is_one_line_for_each_wish_that_they_said_yes_to() {
    use Choice::{InUse, LeftBehind, Possible, Updating};
    let never = [at("one", WishState::Refused), of_ben(kept("bens"))];
    assert_eq!(apps("main", &never, vec![]), []);
    let two = [
        kept("one"),
        at("no", WishState::NotBuilt),
        kept("two"),
        of_ben(kept("bens")),
    ];
    let expected = [
        normal(Possible),
        app("one", "one", Possible),
        app("two", "two", InUse),
    ];
    assert_eq!(apps("two", &two, vec![]), expected);
    let expected = [
        normal(InUse),
        app("one", "one", Possible),
        app("two", "two", Possible),
    ];
    assert_eq!(apps("main", &two, vec![]), expected);

    // An update made a new version, and the old one lost its build.
    let old = VersionRecord {
        build: None,
        ..kept("one")
    };
    let updated = [old.clone(), again("one-again", "one")];
    let expected = [normal(InUse), app("one-again", "one", Possible)];
    assert_eq!(apps("main", &updated, vec![]), expected);
    let expected = [normal(Possible), app("one-again", "one", InUse)];
    assert_eq!(apps("one-again", &updated, vec![]), expected);

    // Nothing came along, or what came doesn't start.
    let broken = VersionRecord {
        cannot_start: true,
        ..kept("one")
    };
    for left in [old, broken] {
        let expected = [normal(InUse), app("one", "one", LeftBehind)];
        assert_eq!(apps("main", &[left], vec![]), expected);
    }

    // While it is tested, the new version is nobody's app yet, but the old one still works.
    let tested = [kept("one"), again("one-again", "one")];
    let testing = an_update("release-2", UpdateState::Migrated, false);
    let expected = [normal(InUse), app("one", "one", Possible)];
    assert_eq!(apps("main", &tested, vec![testing]), expected);
    // After the switch, nobody has looked yet which versions are left.
    let switched = |cleared_up| vec![an_update("release-2", UpdateState::Done, cleared_up)];
    let expected = [normal(InUse), app("one-again", "one", Updating)];
    assert_eq!(apps("main", &tested, switched(false)), expected);
    let expected = [normal(Possible), app("one-again", "one", InUse)];
    assert_eq!(apps("one-again", &tested, switched(false)), expected);
    let expected = [normal(InUse), app("one-again", "one", Possible)];
    assert_eq!(apps("main", &tested, switched(true)), expected);
}

/// The update from this release to the next one is over. `says`: its test of the old version `one`, and whose
/// build that was.
fn after(number: u8, state: UpdateState, says: Option<(&str, OldVersionSafety)>) -> UpdateRecord {
    let old_version = says.map(|(whose, safety)| OldVersionTest {
        build: kept(whose).build.unwrap().hash,
        safety,
    });
    let tested = TestedVersion {
        old_version,
        ..TestedVersion::default()
    };
    UpdateRecord {
        id: update(&format!("update-{number}")),
        from: release(&format!("release-{number}")),
        versions: [(version("one"), tested)].into(),
        ..an_update(&format!("release-{}", number + 1), state, true)
    }
}

/// `one` is built for `release-1`. A version keeps its build as long as another one is built on it, so
/// `may_return` alone doesn't say that it works with the data of today.
#[test]
fn an_old_version_is_a_choice_if_the_last_update_found_it_safe() {
    use Choice::{LeftBehind, Possible};
    use OldVersionSafety::{Safe, Unsafe};
    use UpdateState::{Done, Stopped};
    let line = |versions: &[VersionRecord], updates| apps("main", versions, updates).pop();
    let was_safe = || after(1, Done, Some(("one", Safe)));
    for (is, updates) in [
        (Possible, vec![was_safe()]),
        (LeftBehind, vec![after(1, Done, Some(("one", Unsafe)))]),
        // Nobody has tested it.
        (LeftBehind, vec![after(1, Done, None)]),
        (LeftBehind, vec![an_update("release-2", Done, true)]),
        // It had another build then.
        (LeftBehind, vec![after(1, Done, Some(("two", Safe)))]),
        // That was with the data of `release-2`.
        (LeftBehind, vec![was_safe(), after(2, Done, None)]),
        // `release-3` never became live, whatever its tests said.
        (
            Possible,
            vec![was_safe(), after(2, Stopped, Some(("one", Unsafe)))],
        ),
        (
            LeftBehind,
            vec![after(1, Done, None), after(2, Stopped, Some(("one", Safe)))],
        ),
    ] {
        let shown = line(&[kept("one")], updates.clone());
        assert_eq!(shown, Some(app("one", "one", is)), "{updates:?}");
    }

    // The update could not build it again, and what came of its tries has lost its build.
    let failed = VersionRecord {
        build: None,
        ..again("one-again", "one")
    };
    let shown = line(&[kept("one"), failed], vec![was_safe()]);
    assert_eq!(shown, Some(app("one", "one", Possible)));
    // If they could go to both, it is the newest.
    let shown = line(&[kept("one"), again("one-again", "one")], vec![was_safe()]);
    assert_eq!(shown, Some(app("one-again", "one", Possible)));
}

/// The builder refuses every wish for a version of an older release. So the page asks for none, also if that version is
/// safe with the new data and they can go on with it.
#[test]
fn a_version_from_before_the_last_update_gets_no_wish() {
    use OldVersionSafety::{Safe, Unsafe};
    use UpdateState::{Done, Stopped, Switching};
    let mut made = [
        kept("one"),
        again("one-again", "one"),
        again("newest", "one"),
        of_ben(kept("bens")),
    ];
    made[2].build.as_mut().unwrap().release = release("release-3");
    let is_safe = |state| after(1, state, Some(("one", Safe)));
    let old = Some(NotHere::OldVersion);
    for (uses, updates, not_here) in [
        ("one", vec![is_safe(Done)], old),
        ("one", vec![after(1, Done, Some(("one", Unsafe)))], old),
        // Nobody has tested it.
        ("one", vec![an_update("release-2", Done, false)], old),
        ("one", vec![is_safe(Done), after(2, Done, None)], old),
        // It came along, but not to the release after that.
        ("one-again", vec![is_safe(Done)], None),
        ("one-again", vec![is_safe(Done), after(2, Done, None)], old),
        // `release-2` is not the live one yet, or it never was.
        ("one", vec![], None),
        ("one", vec![is_safe(Switching)], None),
        ("one", vec![is_safe(Stopped)], None),
        (
            "one-again",
            vec![is_safe(Done), after(2, Stopped, None)],
            None,
        ),
        // The live database has just switched to `release-3`, and the ledger doesn't know it yet.
        (
            "newest",
            vec![is_safe(Done), after(2, Switching, None)],
            None,
        ),
        ("main", vec![is_safe(Done)], None),
        // An update that brings it along would not help.
        ("bens", vec![is_safe(Done)], Some(NotHere::AnothersWish)),
    ] {
        let facts = Facts {
            updates,
            ..facts(uses, &made)
        };
        let page = facts.page_of_the_app();
        assert_eq!(page.not_here, not_here, "{uses}: {:?}", facts.updates);
        assert_eq!(facts.not_here(), not_here, "{uses}: {:?}", facts.updates);
    }
}

#[test]
fn what_came_to_nothing_can_be_found_again() {
    use Became::{NotBuilt, NotKept, OutOfDate};
    let line = |id: &str, became| Earlier {
        wish: version(id),
        words: words(id),
        became,
    };
    let made = [
        at("one", WishState::Refused),
        kept("kept"),
        at("two", WishState::NotBuilt),
        of_ben(at("bens", WishState::Refused)),
        on("kept", at("three", WishState::Checking)),
        at("four", WishState::Refused),
    ];
    let facts = facts("main", &made);
    let silent = trials_say(Err(Problem::NoSuchWish));
    let page = facts.page(Some(&silent)).unwrap();
    // The newest first. The page is about `four`, and `kept` is among the apps.
    let earlier = [
        line("three", OutOfDate),
        line("two", NotBuilt),
        line("one", NotKept),
    ];
    assert_eq!(
        (page.now.clone(), &page.earlier[..]),
        (
            Now::Over {
                words: words("four")
            },
            &earlier[..]
        )
    );

    let about_the_app = facts.page_of_the_app();
    assert_eq!(about_the_app.now, Now::Normal);
    let all = [&[line("four", NotKept)], &earlier[..]].concat();
    assert_eq!(about_the_app.earlier, all);

    // "Ask again" for one of them: then the page is about that one, and `four` is among the others.
    let again = facts.again(page.clone(), "two");
    assert_eq!(
        again.now,
        Now::Again {
            words: words("two"),
            card: None,
        }
    );
    assert_eq!(
        again.earlier,
        [all[0].clone(), all[1].clone(), all[3].clone()]
    );
    assert_eq!(again.apps, page.apps);
    // Also for one that was left behind by an update.
    assert_eq!(
        facts.again(page.clone(), "kept").now,
        Now::Again {
            words: words("kept"),
            card: None,
        }
    );
    for not_theirs in ["bens", "nobodys", "", "main", "../one"] {
        assert_eq!(facts.again(page.clone(), not_theirs), page, "{not_theirs}");
    }
}

#[test]
fn an_open_wish_leaves_no_room_for_another_one() {
    let made = [
        at("one", WishState::Refused),
        at("two", WishState::Checking),
    ];
    let facts = facts("main", &made);
    let page = facts.page(Some(&builder_says(Built::Checked))).unwrap();
    assert!(page.now.is_open(), "{page:?}");
    assert_eq!(facts.again(page.clone(), "one"), page);
}

#[test]
fn nobody_sees_anything_of_somebody_else() {
    let mine = [kept("one"), at("two", WishState::Refused)];
    let bens = [
        of_ben(kept("three")),
        of_ben(at("four", WishState::Checking)),
        of_ben(at("five", WishState::Refused)),
    ];
    let both = [&mine[..], &bens[..]].concat();
    let silent = trials_say(Ok(Some(Stands::Ended)));
    let page = facts("one", &mine).page(Some(&silent)).unwrap();
    assert!(!page.apps.is_empty());
    assert_eq!(facts("one", &both).page(Some(&silent)).unwrap(), page);
    // Ben's app, which is shared with them (#50): its words are Ben's.
    let shared = facts("three", &both);
    assert_eq!(shared.page_of_the_app().now, Now::Own { words: None });
    assert_eq!(shared.page_of_the_app().apps[0], normal(Choice::Possible));
    // "You can go back at any time", also for somebody who has no app of their own.
    let back = facts("three", &bens).page_of_the_app().apps;
    assert_eq!(back, [normal(Choice::Possible)]);
}
