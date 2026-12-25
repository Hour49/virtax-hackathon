//! A first build on top of other wishes. What the app below it is comes from the ledger: the files of the main app, and
//! then the change of each build on the way. Nobody asks the machine of another wish, because it can say anything.

use super::code::{CODE, checked, code_says};
use super::runs::{CHECK, Setup, check_says, honest, wish};
use super::support::{NOTHING, app, as_part, part};
use crate::build::{End, NewWish, No, NotYet};
use crate::versions::{GONE, WRONG};
use serde_json::json;
use std::collections::BTreeMap;
use std::slice;
use yours_core::operation::StepState;
use yours_core::ports::ledger::{Ledger, OperationLog};
use yours_core::ports::model::ModelError;
use yours_core::serves::AppVersion;
use yours_core::version::{Base, VersionRecord, WishState};
use yours_testkit::build::{file, operation, release, version, wish as version_of};
use yours_testkit::model::Recording;
use yours_testkit::run;

/// The first wish has changed a page of the main app, and the second one has made a page. The new one changes the page of
/// the first again: whoever looks only at the main app or at the build of the parent has another page there.
const FIRST: &str = "CHANGE 1\nFILE pages/home.php\nSEARCH\nhome\nREPLACE\nhome\nfirst\nEND\nDONE";
const SECOND: &str = "CHANGE 1\nNEW pages/second.php\nCONTENT\nsecond\nEND\nDONE";
/// It has what `CHECK` looks for.
pub const THIRD: &str =
    "CHANGE 1\nFILE pages/home.php\nSEARCH\nfirst\nREPLACE\nfirst\nMy notes\nHello\nEND\nDONE";
/// The same, and a page that the check does not miss.
pub const TWO_BLOCKS: &str = "CHANGE 1\nFILE pages/home.php\nSEARCH\nfirst\nREPLACE\nfirst\nMy notes\nHello\nEND\nNEW pages/more.php\nCONTENT\nmore\nEND\nDONE";

/// Somebody uses `second`, which stands on `first`.
pub fn on_two_wishes() -> Setup {
    on_two_wishes_with(THIRD)
}

/// The same, and this change is the answer about the code of the third one.
pub fn on_two_wishes_with(change: &str) -> Setup {
    on_two_wishes_saying(vec![check_says(1, CHECK), code_says(1, change)])
}

/// The same, with all answers of the AI.
pub fn on_two_wishes_saying(answers: Vec<Recording>) -> Setup {
    let mut setup = Setup::new(app(), answers, honest);
    let machines = &setup.fakes.machines;
    machines.add_version("first", AppVersion::Main, "release-1", FIRST);
    machines.add_version("second", version_of("first"), "release-1", SECOND);
    setup.fakes.nothing_is_ours();
    setup
}

pub fn third() -> NewWish {
    NewWish {
        parent: version_of("second"),
        ..wish()
    }
}

fn main_app(setup: &Setup) -> Base {
    let base = run(setup.fakes.ledger.base(&release("release-1")));
    base.unwrap().unwrap()
}

/// The machine of another wish has more than its files, and the version that people get doesn't have that. So each test
/// world starts from the main app. The files of the wishes below and of the change come in one go, each once: PHP sees by
/// the time of a file that it has changed.
#[test]
fn every_test_world_starts_from_the_main_app_with_the_files_of_all_below() {
    let setup = on_two_wishes_with(TWO_BLOCKS);
    checked(setup.start_with(third()));
    let machines = &setup.fakes.machines;
    for id in ["first", "second"] {
        let point = setup.record(&version(id)).build.unwrap().clean_point;
        assert_eq!(machines.wanted(&point), 0, "{id}");
    }
    let (worlds, runs) = (machines.worlds(), setup.runs());
    // Two without the change. With it, its own check and those of the two below, twice. One without each of its blocks.
    assert_eq!((worlds.len(), runs.len()), (10, 10));
    for (number, (world, found)) in (1..).zip(worlds.iter().zip(&runs)) {
        assert_eq!(world.from, main_app(&setup).point, "run {number}");
        let (has_notes, has_more) = match number {
            1 | 2 => (false, false),
            9 => (false, true),
            10 => (true, false),
            _ => (true, true),
        };
        let notes = if has_notes { "My notes\nHello\n" } else { "" };
        let home = file("pages/home.php", &format!("home\nfirst\n{notes}"));
        let more = has_more.then(|| file("pages/more.php", "more\n"));
        let second = file("pages/second.php", "second\n");
        let expected: Vec<_> = [home].into_iter().chain(more).chain([second]).collect();
        assert_eq!(world.written, slice::from_ref(&expected), "run {number}");
        // All that the main app has besides them is there, too.
        let all = app().into_iter().chain(expected).map(|file| {
            let text = String::from_utf8(file.content).unwrap();
            (file.path.to_string(), text)
        });
        assert_eq!(found.files, BTreeMap::from_iter(all), "run {number}");
    }
}

/// What the step "app" says in a program from before the worlds started at the main app: `parent` is the clean point of the
/// wish below, and nothing says which files are from there. Such a wish goes on, and nobody pays twice.
#[test]
fn a_wish_that_an_older_program_has_begun_goes_on() {
    let undisturbed = on_two_wishes();
    let made = checked(undisturbed.start_with(third()));
    // Before the question about the check, and before the one about the code.
    for after_run in [0, 2] {
        let setup = on_two_wishes();
        setup.after_run(after_run, |setup| {
            setup.fakes.model.faults.next((), ModelError::Busy);
        });
        let end = setup.start_with(third());
        assert!(matches!(end, Err(NotYet::Later { .. })), "{end:?}");
        let parent = setup.record(&version("second")).build.unwrap();
        let said = json!({ "app": {
            "release": "release-1",
            "parent": parent.clean_point,
            "school": main_app(&setup).school,
            "files": {
                "pages/home.php": "home\nfirst\n",
                "pages/second.php": "second\n",
                "pages/tasks.php": "one\ntwo\n",
            },
        } });
        let (id, done) = (operation("notes"), StepState::Done(said));
        run(setup.fakes.ledger.set_step(&id, 0, &done)).unwrap();

        assert_eq!(checked(setup.go_on()), made, "after run {after_run}");
        for found in setup.runs() {
            let page = |name: &str| found.files.get(&format!("pages/{name}.php"));
            let second = page("second").map(String::as_str);
            assert_eq!(second, Some("second\n"), "after run {after_run}");
            let home = page("home").unwrap();
            assert!(home.starts_with("home\nfirst\n"), "{home}");
        }
        let [spent, expected] =
            [&setup, &undisturbed].map(|one| one.fakes.model.spent_micro_dollars());
        assert_eq!(spent, expected, "after run {after_run}");
        assert_eq!(setup.fakes.left(), NOTHING, "after run {after_run}");
    }
}

/// Every machine lies that can, each time in another way. The questions, the version and what the ledger keeps of them
/// stay the same to the letter.
#[test]
fn a_first_build_is_the_same_whatever_the_machines_say() {
    let builds = |they_lie: bool| {
        let setup = on_two_wishes();
        setup.fakes.machines.lie(they_lie);
        let made = checked(setup.start_with(third()));
        let kept = run(setup.fakes.ledger.operation(&operation("notes"))).unwrap();
        let base = run(setup.fakes.ledger.base(&release("release-1"))).unwrap();
        let asked = setup.fakes.machines.asked_for_files();
        assert_eq!(asked, [base.unwrap().point], "they lie: {they_lie}");
        (made, setup.questions(), kept)
    };
    let (made, questions, kept) = builds(false);
    // The check, the code, and what the AI decided.
    assert_eq!(questions.len(), 3);
    for question in &questions {
        let page = |name: &str| part(question, &format!("THE APP: pages/{name}.php"));
        assert_eq!(page("home"), as_part("home\nfirst\n"));
        assert_eq!(page("second"), as_part("second\n"));
        assert_eq!(page("tasks"), as_part("one\ntwo\n"));
    }
    assert_eq!(builds(true), (made, questions, kept));
}

/// The ledger says the same tomorrow, so the wish ends at once, and nobody pays for a question.
#[test]
fn a_first_build_whose_app_cannot_be_made_again_pays_for_nothing() {
    let ends = |id: &str, change: &dyn Fn(&mut VersionRecord)| {
        let setup = on_two_wishes();
        setup.fakes.machines.change_version(id, change);
        let end = setup.start_with(third());
        assert_eq!(setup.asked(), NOTHING, "{end:?}");
        assert_eq!(
            setup.record(&wish().version).state,
            WishState::NotBuilt,
            "{end:?}"
        );
        assert_eq!(setup.fakes.left(), NOTHING, "{end:?}");
        match end {
            Ok(End::No(no)) => no,
            other => panic!("{other:?}"),
        }
    };
    // An update has built the parent again. Nobody can say that of the one below it.
    assert_eq!(ends("second", &|row| row.build = None), No::Updated);
    for (what, goes) in GONE {
        let no = ends("first", &goes);
        assert!(matches!(no, No::Owner { .. }), "{what}: {no:?}");
    }
    for (what, breaks) in WRONG {
        for id in ["first", "second"] {
            let build = on_two_wishes().record(&version(id)).build.unwrap();
            let no = ends(id, &|row| breaks(row.build.as_mut().unwrap()));
            let No::Owner { why, .. } = no else {
                panic!("{what}, {id}: {no:?}")
            };
            // Nothing else says which one it is.
            assert!(why.contains(build.hash.0.as_str()), "{what}, {id}: {why}");
            assert!(!why.contains("secret"), "{what}, {id}: {why}");
        }
    }
}

/// An update tests each version with the checks of all that it stands on, each in a world of its own. So a chain has to
/// end somewhere, and it ends before anybody pays.
#[test]
fn thirty_two_wishes_can_stand_on_each_other() {
    let on = |below: usize| {
        let answers = vec![check_says(1, CHECK), code_says(1, CODE)];
        let mut setup = Setup::new(app(), answers, honest);
        let mut parent = AppVersion::Main;
        for number in 1..=below {
            let id = format!("below-{number}");
            let page = format!("CHANGE 1\nNEW pages/{id}.php\nCONTENT\n{id}\nEND\nDONE");
            let machines = &setup.fakes.machines;
            machines.add_version(&id, parent, "release-1", &page);
            parent = version_of(&id);
        }
        setup.fakes.nothing_is_ours();
        let end = setup.start_with(NewWish { parent, ..wish() });
        assert_eq!(setup.fakes.left(), NOTHING);
        (end, setup.asked())
    };
    let (last, _) = on(31);
    assert!(matches!(last, Ok(End::Checked(_))), "{last:?}");
    let (one_more, asked) = on(32);
    let is_for_the_owner = matches!(one_more, Ok(End::No(No::Owner { .. })));
    assert!(is_for_the_owner, "{one_more:?}");
    assert_eq!(asked, NOTHING);
}
