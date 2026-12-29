//! The owner's checks of the live release on a new wish (spec 04, "What the owner's checks say about it"). They warn,
//! and never say no.

use super::code::{CODE, code_says};
use super::runs::{CHECK, Fails, Run, Setup, check_says, honest, wish};
use super::support::{NOTHING, app};
use super::trouble::{FOR_EVER, Slow, crash_everywhere};
use crate::build::{Checked, End, Misses, NewWish, NotYet, OwnerChecks};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::sync::Arc;
use yours_core::Answer;
use yours_core::access::Role;
use yours_core::formats::Label;
use yours_core::formats::check::{Check, FailureReason};
use yours_core::formats::release::{AppSource, ImageRef};
use yours_core::ids::{FamilyId, Hash};
use yours_core::ports::fleet::TestWorld;
use yours_core::ports::guest::DialError;
use yours_core::ports::updates::{NewRelease, ReleaseError};
use yours_core::ports::versions::{CheckError, CheckRun, Checks, StepRun, VisitError};
use yours_core::serves::AppVersion;
use yours_core::text::Text;
use yours_core::version::WishState;
use yours_testkit::build::{release, version};
use yours_testkit::fleet::{FleetCall, FleetFault};
use yours_testkit::run;

/// It has what `CHECK` looks for, and takes away what the owner's second check looks for. A wish that writes
/// "tomorrow" in place of a date is like this.
const NO_DATES: &str = "CHANGE 1
FILE pages/tasks.php
SEARCH
one
REPLACE
My notes
Hello
END
DONE
";

fn check(person: &str, steps: Value) -> Check {
    let check = json!({
        "version": 1,
        "names": { "links": [], "headings": [], "labels": [], "records": [] },
        "scenes": [{ "as": person, "steps": steps }],
    });
    serde_json::from_value(check).unwrap()
}

/// This text has to be on the first page.
fn shows(person: &str, text: &str) -> Check {
    let expect = json!({ "expect_text": { "target": { "page": true }, "contains": text } });
    check(person, json!([{ "open": "/" }, expect]))
}

/// `home` stands in `pages/home.php`. `one` and `two` stand in `pages/tasks.php`.
fn three() -> Vec<Check> {
    vec![
        shows("teacher-1", "home"),
        shows("teacher-2", "one"),
        shows("pupil-1", "two"),
    ]
}

/// The live release has these checks of the owner.
fn with_checks(setup: &Setup, checks: &[Check]) {
    let image = format!("app@sha256:{}", Hash::of(b"release-1"));
    setup.fakes.releases.add(NewRelease {
        id: release("release-1"),
        previous: None,
        app: AppSource::Image {
            reference: ImageRef::new(image).unwrap(),
        },
        migrations: vec![],
        owner_checks: checks.to_vec(),
        contract: 1.try_into().unwrap(),
        keeps: vec![],
        renames: vec![],
        label_renames: vec![],
        endless_pages: [].into(),
    });
}

fn setup_over(
    change: &str,
    judge: impl Fn(usize, &Run) -> Result<Fails, CheckError> + Send + Sync + 'static,
) -> Setup {
    let answers = vec![check_says(1, CHECK), code_says(1, change)];
    let setup = Setup::new(app(), answers, judge);
    with_checks(&setup, &three());
    setup
}

fn setup(change: &str) -> Setup {
    setup_over(change, honest)
}

fn checked(end: Result<End, NotYet>) -> Checked {
    match end {
        Ok(End::Checked(checked)) => *checked,
        other => panic!("{other:?}"),
    }
}

/// What the wish of `NO_DATES` hears.
fn no_date() -> OwnerChecks {
    OwnerChecks::Fails {
        role: Role::Teacher,
        misses: Misses::Text(Text::new("one").unwrap()),
    }
}

/// The runs of the owner's checks. Those of a wish have a family.
fn of_the_owner(setup: &Setup) -> Vec<Run> {
    let runs = setup.runs().into_iter();
    runs.filter(|run| run.family.is_none()).collect()
}

/// The runs in each world, in order: with which check, and whether the wish is in the app.
fn worlds(runs: &[Run]) -> Vec<(bool, Vec<Check>)> {
    let mut worlds: Vec<(bool, Vec<Check>)> = vec![];
    for (number, run) in runs.iter().enumerate() {
        let has_wish = run.files.values().any(|file| file.contains("My notes"));
        if number == 0 || runs[number - 1].world != run.world {
            worlds.push((has_wish, vec![]));
        }
        let (had_wish, checks) = worlds.last_mut().unwrap();
        assert_eq!(*had_wish, has_wish, "nobody changes the app of a world");
        checks.push(run.check.clone());
    }
    worlds
}

#[test]
fn a_check_that_fails_is_told_and_refuses_nothing() {
    let setup = setup(NO_DATES);
    let made = checked(setup.start());
    assert_eq!(made.owner_checks, no_date());
    // The wish has used one try of each, and nobody was asked again.
    assert_eq!(setup.asked(), ["wish-check 1", "wish-code 1"]);
    assert_eq!(setup.record(&wish().version).state, WishState::Checking);
    assert_eq!(setup.fakes.left(), NOTHING);
}

/// The first ones share a world, as in an update. The second one is the normal app, to know if it is the wish.
#[test]
fn they_share_one_world_and_the_first_that_fails_is_the_last() {
    let setup = setup(NO_DATES);
    checked(setup.start());
    let two = three()[..2].to_vec();
    let owners = of_the_owner(&setup);
    assert_eq!(worlds(&owners), [(true, two.clone()), (false, two)]);

    let all = setup.runs();
    // The checks of the wish were through before.
    let before = all.len() - owners.len();
    assert!(all[..before].iter().all(|run| run.family.is_some()));
    // What the wish's own check leaves behind would make a right wish look wrong.
    for of_wish in &all[..before] {
        assert!(owners.iter().all(|run| run.world != of_wish.world));
    }
    for run in &owners {
        run.is_ready();
    }
}

#[test]
fn if_all_of_them_pass_nobody_asks_the_normal_app() {
    let setup = setup(CODE);
    let made = checked(setup.start());
    assert_eq!(made.owner_checks, OwnerChecks::Passed);
    assert_eq!(worlds(&of_the_owner(&setup)), [(true, three())]);
}

/// Otherwise the warning is about another app than the one that the person gets.
#[test]
fn it_is_the_app_that_the_wishs_own_check_saw() {
    let setup = setup(CODE);
    let first = "CHANGE 1\nFILE pages/tasks.php\nSEARCH\ntwo\nREPLACE\nthree\nEND\nDONE";
    let machines = &setup.fakes.machines;
    machines.add_version("first", AppVersion::Main, "release-1", first);
    with_checks(&setup, &[shows("teacher-1", "one")]);

    let parent = AppVersion::Wish(version("first"));
    let made = checked(setup.start_with(NewWish { parent, ..wish() }));
    assert_eq!(made.owner_checks, OwnerChecks::Passed);
    let has_wish = |run: &&Run| run.files.values().any(|file| file.contains("My notes"));
    // The first run with the wish has the whole change in it. The later ones leave parts out.
    let runs = setup.runs();
    let own = runs.iter().filter(|run| run.family.is_some());
    let own = own.clone().find(has_wish).unwrap();
    assert_eq!(own.files["pages/tasks.php"], "one\nthree\n");
    let owners = of_the_owner(&setup);
    assert_eq!(owners.len(), 1);
    assert_eq!(owners[0].files, own.files);
    assert_eq!(owners[0].serves, own.serves);
    // Every world of this wish starts from the main app's clean point.
    let from: BTreeSet<_> = machines
        .worlds()
        .into_iter()
        .map(|world| world.from)
        .collect();
    assert_eq!(from.len(), 1);
}

/// The check is out of date, or our test school is another one than it needs. The wish is not why.
#[test]
fn a_check_that_fails_on_the_normal_app_too_says_nothing() {
    // Only the second one passes without the wish.
    for (text, expected) in [("gone", OwnerChecks::NotTried), ("one", no_date())] {
        let setup = setup(NO_DATES);
        with_checks(&setup, &[shows("teacher-1", text)]);
        assert_eq!(checked(setup.start()).owner_checks, expected, "{text}");
    }
}

/// Only the check that fails with the wish counts there. One before it can have been out of date for long, and pass by
/// chance with the wish.
#[test]
fn another_check_that_fails_on_the_normal_app_takes_no_warning_away() {
    let setup = setup(NO_DATES);
    with_checks(
        &setup,
        &[shows("teacher-1", "My notes"), shows("teacher-2", "one")],
    );
    assert_eq!(checked(setup.start()).owner_checks, no_date());
    let owners = of_the_owner(&setup);
    assert_eq!(owners.len(), 4);
}

/// An earlier wish can be why a check fails. Then the new one, which is built on it, won't come along either.
#[test]
fn the_normal_app_is_the_one_without_any_wish() {
    let setup = setup(CODE);
    let first = "CHANGE 1\nFILE pages/tasks.php\nSEARCH\none\nREPLACE\ntomorrow\nEND\nDONE";
    let machines = &setup.fakes.machines;
    machines.add_version("first", AppVersion::Main, "release-1", first);
    machines.change_version("first", |row| {
        row.build.as_mut().unwrap().check = shows("teacher-1", "tomorrow").into();
    });

    let parent = AppVersion::Wish(version("first"));
    let made = checked(setup.start_with(NewWish { parent, ..wish() }));
    assert_eq!(made.owner_checks, no_date());
    let plain = of_the_owner(&setup).pop().unwrap();
    assert_eq!(plain.files["pages/tasks.php"], "one\ntwo\n");
}

#[test]
fn each_kind_of_step_says_what_it_looked_for() {
    let label = |text: &str| Label::new(text).unwrap();
    let text = |text: &str| Text::new(text).unwrap();
    let form = |form: Value| json!({ "submit": { "form": form, "fields": [] } });
    let page = json!({ "page": true });
    for (step, misses) in [
        (
            json!({ "expect_text": { "target": page, "contains": "22 Jan" } }),
            Misses::Text(text("22 Jan")),
        ),
        (
            json!({ "expect_absent": { "target": page, "text": "22 Jan" } }),
            Misses::NotAbsent(text("22 Jan")),
        ),
        (
            json!({ "follow": { "link": "Tasks" } }),
            Misses::Link(label("Tasks")),
        ),
        (
            form(json!({ "label": "Hand in" })),
            Misses::Form(label("Hand in")),
        ),
        (
            form(json!({ "heading": "Your work" })),
            Misses::Form(label("Your work")),
        ),
        (form(json!({ "data_id": "assignment-1" })), Misses::Else),
        (
            json!({ "follow": { "data_id": "assignment-1" } }),
            Misses::Else,
        ),
        (json!({ "expect_status": 200 }), Misses::Else),
        (json!({ "open": "/assignments" }), Misses::Else),
    ] {
        // The second step of the owner's check fails, and only with the wish. As in the real runner: what is expected
        // isn't so, and what should be clicked isn't there.
        let expects = step.to_string().starts_with("{\"expect_");
        let reason = if expects {
            FailureReason::ExpectationFailed
        } else {
            FailureReason::NotFound
        };
        let setup = setup_over(CODE, move |number, run| {
            let has_wish = run.files.contains_key("pages/notes.php");
            match run.family {
                None if has_wish => Ok(vec![(1, 2, reason)]),
                None => Ok(vec![]),
                Some(_) => honest(number, run),
            }
        });
        let owners = check("parent-1", json!([{ "open": "/" }, step]));
        with_checks(&setup, &[owners]);
        let role = Role::Parent;
        let expected = OwnerChecks::Fails { role, misses };
        assert_eq!(checked(setup.start()).owner_checks, expected, "{step}");
    }
}

/// If the place of a text is missing or there twice, nobody has looked for the text. It can stand elsewhere or nowhere.
#[test]
fn a_place_that_is_not_there_once_says_nothing_about_the_text() {
    use FailureReason::{AmbiguousTarget, ExpectationFailed, NotFound};
    let page = json!({ "page": true });
    let expect = json!({ "expect_text": { "target": page, "contains": "22 Jan" } });
    let absent = json!({ "expect_absent": { "target": page, "text": "22 Jan" } });
    let text = Text::new("22 Jan").unwrap();
    for (step, reason, misses) in [
        (&expect, ExpectationFailed, Misses::Text(text.clone())),
        (&expect, NotFound, Misses::Text(text.clone())),
        (&expect, AmbiguousTarget, Misses::Else),
        (&absent, ExpectationFailed, Misses::NotAbsent(text)),
        (&absent, NotFound, Misses::Else),
        (&absent, AmbiguousTarget, Misses::Else),
    ] {
        let setup = setup_over(CODE, move |number, run| {
            let has_wish = run.files.contains_key("pages/notes.php");
            match run.family {
                None if has_wish => Ok(vec![(1, 2, reason)]),
                None => Ok(vec![]),
                Some(_) => honest(number, run),
            }
        });
        with_checks(&setup, &[check("parent-1", json!([{ "open": "/" }, step]))]);
        let role = Role::Parent;
        let expected = OwnerChecks::Fails { role, misses };
        let what = format!("{step} {reason:?}");
        assert_eq!(checked(setup.start()).owner_checks, expected, "{what}");
    }
}

/// The warning is only information, so our own trouble never stops a wish, and it never blames one.
#[test]
fn trouble_warns_nobody() {
    let no_world = |setup: &Setup| {
        let faults = &setup.fakes.fleet.faults;
        faults.next(FleetCall::CopyWorld, FleetFault::Full);
    };
    // Four runs of the wish's check come first. Run 5 is the owner's first check, and run 7 begins on the normal app.
    // The last number: how many runs the owner's checks get. Nothing is tried twice.
    for (what, after, plan, runs) in [
        ("no room for the first world", 4, no_world as fn(&Setup), 0),
        ("no room for the normal app", 6, no_world, 2),
        ("no visit with the wish", 4, |setup| setup.break_runs(9), 1),
        (
            "no visit in the normal app",
            6,
            |setup| setup.break_runs(9),
            3,
        ),
    ] {
        let setup = setup(NO_DATES);
        setup.after_run(after, plan);
        let made = checked(setup.start());
        assert_eq!(made.owner_checks, OwnerChecks::NotTried, "{what}");
        assert_eq!(of_the_owner(&setup).len(), runs, "{what}");
        assert_eq!(setup.fakes.left(), NOTHING, "{what}");
        assert_eq!(setup.asked().len(), 2, "{what}");
    }

    for error in [
        ReleaseError::Missing,
        ReleaseError::Failed {
            why: "no disk".to_owned(),
        },
    ] {
        let setup = setup(NO_DATES);
        // The question about the check needs the release, too. After run 2, that check is locked.
        setup.after_run(2, move |setup| {
            setup.fakes.releases.faults.next((), error);
        });
        let made = checked(setup.start());
        assert_eq!(made.owner_checks, OwnerChecks::NotTried);
    }
}

#[test]
fn a_check_without_an_end_warns_nobody() {
    let setup = setup(NO_DATES);
    let slow = Slow::new(&setup, &[0, 0, 0, 0, FOR_EVER]);
    let made = checked(run(setup.builder_over(slow).start(wish())));
    assert_eq!(made.owner_checks, OwnerChecks::NotTried);
    assert_eq!(setup.fakes.left(), NOTHING);
}

/// Each check could take that long. Together they would keep the wish waiting for many minutes.
#[test]
fn the_checks_of_one_world_have_120_seconds_together() {
    for (seconds, expected) in [(50, no_date()), (70, OwnerChecks::NotTried)] {
        let setup = setup(NO_DATES);
        // Two runs with the wish, and two on the normal app.
        let slow = Slow::new(&setup, &[0, 0, 0, 0, seconds, seconds, seconds, seconds]);
        let made = checked(run(setup.builder_over(slow).start(wish())));
        assert_eq!(made.owner_checks, expected, "{seconds}");
        assert_eq!(setup.fakes.left(), NOTHING, "{seconds}");
    }
}

/// There is no run, so nobody knows which step it was and what the check expects. An update counts `NotTyped` as a
/// fault of the version.
#[test]
fn an_error_of_the_check_runner_warns_nobody() {
    let why = || "why".to_owned();
    for error in [
        CheckError::NotTyped { why: why() },
        CheckError::BadCheck { why: why() },
        VisitError::NotShown { why: why() }.into(),
        VisitError::Dial(DialError::NoAnswer { why: why() }).into(),
    ] {
        let what = error.to_string();
        let setup = setup_over(NO_DATES, move |number, run| match run.family {
            None => Err(error.clone()),
            Some(_) => honest(number, run),
        });
        let made = checked(setup.start());
        assert_eq!(made.owner_checks, OwnerChecks::NotTried, "{what}");
        assert_eq!(of_the_owner(&setup).len(), 1, "{what}");
        assert_eq!(setup.asked().len(), 2, "{what}");
        assert_eq!(setup.fakes.left(), NOTHING, "{what}");
    }
}

/// A step without an answer can be our own silence, and what fails after it can come from it.
#[test]
fn the_first_step_that_fails_decides() {
    use FailureReason::{ExpectationFailed, PageTooLarge, RequestFailed};
    let steps = json!([
        { "open": "/" },
        { "expect_text": { "target": { "page": true }, "contains": "one" } },
    ]);
    let two_scenes = json!({
        "version": 1,
        "names": { "links": [], "headings": [], "labels": [], "records": [] },
        "scenes": [{ "as": "teacher-1", "steps": steps }, { "as": "pupil-1", "steps": steps }],
    });
    let two_scenes: Check = serde_json::from_value(two_scenes).unwrap();
    for (fails, expected) in [
        (vec![(1, 1, RequestFailed)], OwnerChecks::NotTried),
        (vec![(1, 1, PageTooLarge)], OwnerChecks::NotTried),
        (
            vec![(1, 1, RequestFailed), (2, 2, ExpectationFailed)],
            OwnerChecks::NotTried,
        ),
        (
            vec![(1, 2, ExpectationFailed), (2, 1, RequestFailed)],
            no_date(),
        ),
    ] {
        let planned = fails.clone();
        let setup = setup_over(NO_DATES, move |number, run| {
            let has_wish = run.files.values().any(|file| file.contains("My notes"));
            match run.family {
                None if has_wish => Ok(planned.clone()),
                None => Ok(vec![]),
                Some(_) => honest(number, run),
            }
        });
        with_checks(&setup, std::slice::from_ref(&two_scenes));
        assert_eq!(checked(setup.start()).owner_checks, expected, "{fails:?}");
    }
}

/// Every page of the owner's checks has this status in the app with the wish.
struct Shows(Arc<dyn Checks>, u64);

impl Checks for Shows {
    fn run<'a>(
        &'a self,
        check: &'a Check,
        family: Option<&'a FamilyId>,
        world: &'a TestWorld,
    ) -> Answer<'a, CheckRun, CheckError> {
        Box::pin(async move {
            let mut run = self.0.run(check, family, world).await?;
            for step in &mut run.steps {
                if let (StepRun::Failed(failure), None) = (step, family) {
                    failure.observed.status = Some(self.1.try_into().unwrap());
                }
            }
            Ok(run)
        })
    }
}

/// The app says 502 also if our own data service gave no answer (spec 05, "An error page can be our own silence").
#[test]
fn an_error_page_that_can_be_ours_warns_nobody() {
    for (status, expected) in [
        (500, no_date()),
        (502, OwnerChecks::NotTried),
        (503, OwnerChecks::NotTried),
        (504, OwnerChecks::NotTried),
    ] {
        let setup = setup(NO_DATES);
        let checks = Arc::new(Shows(setup.checks(), status));
        let made = checked(run(setup.builder_over(checks).start(wish())));
        assert_eq!(made.owner_checks, expected, "{status}");
    }
}

/// From 500 on, the check runner lets no step pass that looks at the page, also not one that says what is not there. So the
/// text need not be there, and nobody may read that it is.
#[test]
fn a_page_that_breaks_does_not_have_the_text_that_should_be_gone() {
    let absent = json!({ "expect_absent": { "target": { "page": true }, "text": "22 Jan" } });
    let has_it = Misses::NotAbsent(Text::new("22 Jan").unwrap());
    for (status, misses) in [
        (200, has_it.clone()),
        (404, has_it),
        (500, Misses::Else),
        (501, Misses::Else),
        (505, Misses::Else),
        (599, Misses::Else),
    ] {
        let setup = setup_over(CODE, |number, run| {
            let has_wish = run.files.contains_key("pages/notes.php");
            match run.family {
                None if has_wish => Ok(vec![(1, 2, FailureReason::ExpectationFailed)]),
                None => Ok(vec![]),
                Some(_) => honest(number, run),
            }
        });
        with_checks(
            &setup,
            &[check("parent-1", json!([{ "open": "/" }, absent]))],
        );
        let checks = Arc::new(Shows(setup.checks(), status));
        let made = checked(run(setup.builder_over(checks).start(wish())));
        let role = Role::Parent;
        let expected = OwnerChecks::Fails { role, misses };
        assert_eq!(made.owner_checks, expected, "{status}");
    }
}

/// The runs of the owner's checks end like this, whatever they found.
struct EndsWith(Arc<dyn Checks>, fn(&mut CheckRun));

impl Checks for EndsWith {
    fn run<'a>(
        &'a self,
        check: &'a Check,
        family: Option<&'a FamilyId>,
        world: &'a TestWorld,
    ) -> Answer<'a, CheckRun, CheckError> {
        Box::pin(async move {
            let mut run = self.0.run(check, family, world).await?;
            if family.is_none() {
                self.1(&mut run);
            }
            Ok(run)
        })
    }
}

/// Nothing failed in it, and it proves nothing all the same.
#[test]
fn a_run_that_was_cut_off_warns_nobody() {
    let cut_off: fn(&mut CheckRun) = |run| run.steps.truncate(1);
    let not_reached: fn(&mut CheckRun) = |run| run.steps[1] = StepRun::NotReached;
    for (what, end) in [("no result", cut_off), ("not reached", not_reached)] {
        let setup = setup(CODE);
        let checks = Arc::new(EndsWith(setup.checks(), end));
        let made = checked(run(setup.builder_over(checks).start(wish())));
        assert_eq!(made.owner_checks, OwnerChecks::NotTried, "{what}");
    }
}

/// No wish ends while a world of it is still there.
#[test]
fn a_world_that_stays_lets_the_wish_wait() {
    // After the owner's last run with the wish, and after the last one on the normal app.
    for after in [6, 8] {
        let setup = setup(NO_DATES);
        setup.after_run(after, |setup| {
            let faults = &setup.fakes.fleet.faults;
            faults.next(FleetCall::Retire, FleetFault::Lost);
        });
        let end = setup.start();
        assert!(matches!(end, Err(NotYet::Later { .. })), "{after}: {end:?}");
        assert_eq!(checked(setup.go_on()).owner_checks, no_date());
        assert_eq!(setup.fakes.left(), NOTHING);
    }
}

/// One check, so that every run has a world of its own, as this helper needs it.
#[test]
fn a_crash_changes_nothing() {
    crash_everywhere(|| {
        let setup = setup(NO_DATES);
        with_checks(&setup, &[shows("teacher-2", "one")]);
        setup
    });
}
