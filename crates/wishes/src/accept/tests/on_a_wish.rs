//! A wish on top of other wishes, from its first question to its trial. What the app below it is comes from the ledger.
//! Nobody asks the machine of another wish for its files, because whoever made that wish decides what it says.

use super::outside::Trouble;
use super::stage::{Idea, Stage, ana};
use crate::accept::{Problem, Stands, Trying};
use crate::build::{End, NotYet};
use crate::change::parse;
use crate::owner::ForOwner;
use crate::versions::{GONE, WRONG};
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};
use std::slice;
use yours_core::formats::change::FilePath;
use yours_core::ids::{BuildHash, Hash, OperationId, VersionId};
use yours_core::operation::{Operation, OperationState, PlannedStep, StepState};
use yours_core::ports::fleet::{FleetError, NewBuild};
use yours_core::ports::ledger::{Ledger, OperationLog};
use yours_core::ports::versions::{Rebuild, RebuildError, RebuildOrder};
use yours_core::serves::AppVersion;
use yours_core::text::Text;
use yours_core::version::{Build, BuiltOn, VersionRecord, WishState};
use yours_testkit::build::{file, release, version, wish};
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

fn plans_on_steps() -> Idea {
    Idea {
        parent: wish("steps"),
        ..Idea::plans()
    }
}

/// Ana uses the last one of these wishes, and each stands on the one before. Nobody has asked for the next one yet.
fn on(below: &[Idea], next: &Idea, they_lie: bool) -> Stage {
    let ideas = [below, slice::from_ref(next)].concat();
    let stage = Stage::with(School::invented(), &ideas);
    stage.machines.lie(they_lie);
    let trials = stage.program();
    for idea in below {
        stage.build(idea);
        let id = version(idea.id);
        run(trials.start(&ana(), &id)).unwrap();
        run(trials.yes(&ana(), &id)).unwrap();
    }
    stage.outside.forget();
    stage
}

/// Ana uses `plans`, which stands on `steps`. Nobody has asked for `marks` yet.
fn on_two_wishes(they_lie: bool) -> Stage {
    on(&[Idea::steps(), plans_on_steps()], &marks(), they_lie)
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

/// What the fleet got for the last version that Ana tries.
fn published(stage: &Stage) -> NewBuild {
    stage.machines.published().pop().unwrap()
}

/// A version is tested in one machine and published from another. So people get what has passed: the same files, on the same
/// start. Each of these wishes has one block, so the last run had the whole change in it.
#[test]
fn what_people_try_is_what_was_tested() {
    for (below, idea) in [
        (vec![], Idea::plans()),
        (vec![Idea::steps()], plans_on_steps()),
        (vec![Idea::steps(), plans_on_steps()], marks()),
    ] {
        let (what, id) = (format!("on {} wishes", below.len()), version(idea.id));
        let stage = on(&below, &idea, false);
        stage.build(&idea);
        let (start, files) = stage.last_tested();
        trying(run(stage.program().start(&ana(), &id)));
        let new = published(&stage);
        assert_eq!((new.version, new.parent), (id, start), "{what}");
        assert_eq!(stage.files(&stage.their_fork()), files, "{what}");
    }
}

/// Three wishes that work on one page. The second one takes a line of the first away, puts another one in the place of the
/// next, and makes a page. The third one changes both pages again.
fn on_one_page() -> [Idea; 3] {
    let idea = |id, family, parent, (words, page), change: &str| Idea {
        id,
        family,
        parent,
        words,
        page,
        change: format!("CHANGE 1\n{change}DONE\n"),
        ..Idea::steps()
    };
    let first = "FILE pages/home.php\nSEARCH\nhome\nREPLACE\nhome\nMy lines\nOne\nTwo\nEND\n";
    let second = "FILE pages/home.php\nSEARCH\nOne\nTwo\nREPLACE\nThree\nEND\n\
                  NEW pages/more.php\nCONTENT\nMy more\nOne\nEND\n";
    let third = "FILE pages/home.php\nSEARCH\nThree\nREPLACE\nMy most\nThree\nEND\n\
                 FILE pages/more.php\nSEARCH\nOne\nREPLACE\nOne\nTwo\nEND\n";
    let main = AppVersion::Main;
    [
        idea("lines", "1a1a", main, ("I want lines.", "My lines"), first),
        idea(
            "more",
            "2b2b",
            wish("lines"),
            ("I want more.", "My more"),
            second,
        ),
        idea(
            "most",
            "3c3c",
            wish("more"),
            ("I want the most.", "My most"),
            third,
        ),
    ]
}

/// The machine of another wish has more than its files. So a trial starts from the main app, and nobody wants a machine of a
/// wish below. The fleet gets each file of the wishes on the way and of the change once, as it is at the end. The build and
/// its hash have only those of the change, or nobody could make the wish on top of it again.
#[test]
fn a_trial_starts_from_the_main_app_with_the_files_of_all_on_the_way() {
    let (home, more) = ("pages/home.php", "pages/more.php");
    for (chain, expected, own) in [
        (
            [Idea::steps(), plans_on_steps(), marks()],
            vec![
                file(home, "my home\nMy marks\nOne\n"),
                file("pages/plans.php", "My plans\nOne\n"),
                file("pages/steps.php", "My steps\nOne\n"),
            ],
            vec![home],
        ),
        (
            on_one_page(),
            vec![
                file(home, "home\nMy lines\nMy most\nThree\n"),
                file(more, "My more\nOne\nTwo\n"),
            ],
            vec![home, more],
        ),
    ] {
        let [first, second, idea] = chain;
        let (what, id) = (idea.id, version(idea.id));
        let below = [first, second];
        let stage = on(&below, &idea, false);
        stage.build(&idea);
        trying(run(stage.program().start(&ana(), &id)));

        let new = published(&stage);
        assert_eq!(
            (new.version, new.parent),
            (id, stage.base.clone()),
            "{what}"
        );
        assert_eq!(new.files, expected, "{what}");
        let build = stage.record(what).build.unwrap();
        let named: Vec<_> = build.files.keys().map(FilePath::as_str).collect();
        assert_eq!(named, own, "{what}");
        let [first, second] = below.map(|idea| stage.record(idea.id).build.unwrap());
        let on = BuiltOn::Version(second.hash);
        let hash = BuildHash::of(&on, &build.files, &build.check);
        assert_eq!(build.hash, hash.unwrap(), "{what}");
        let wanted = [first.clean_point, second.clean_point].map(|one| stage.machines.wanted(&one));
        assert_eq!(wanted, [0, 0], "{what}");
    }
}

/// "Try it" keeps its plan, and this one is from a program that still published from the clean point of the parent. It has
/// that point, and only the files of the change. On the main app these alone would make another version than the tested one.
#[test]
fn a_click_that_an_older_program_took_ends_well() {
    let undisturbed = ready(false);
    // That program knew no cards.
    let shown = Trying {
        cards: vec![],
        ..trying(starts(&undisturbed))
    };
    let stage = ready(false);
    let parent = stage.record("plans").build.unwrap();
    let home = Hash::of(b"my home\nMy marks\nOne\n");
    let input = json!({
        "person": "pupil-1",
        "wish": "marks",
        "parent": "plans",
        "point": parent.clean_point,
        "release": "release-1",
        "change": [{
            "kind": "edit",
            "file": "pages/home.php",
            "find": "my home\n",
            "replace": "my home\nMy marks\nOne\n",
        }],
        "files": { "pages/home.php": home },
        "check": {
            "version": 1,
            "names": { "links": ["My marks"], "headings": ["My marks"], "labels": [], "records": [] },
            "scenes": [{ "as": "pupil-1", "steps": [
                { "open": "/" },
                { "follow": { "link": "My marks" } },
                { "expect_text": { "target": { "heading": "My marks" }, "contains": "One" } },
            ] }],
        },
        "made_by": { "model": "a-model", "prompt_version": "wish-code-3" },
        "says": "The test opens My marks.",
        "not_noticed": [],
        "not_looked_at": [],
    });
    let steps = ["publish", "trial"].map(|name| PlannedStep {
        name: name.to_owned(),
        state: StepState::Waiting,
    });
    let click = Operation {
        id: OperationId::new(Hash::of(b"try-wish/marks").as_str()).unwrap(),
        kind: "try-wish".to_owned(),
        input,
        steps: steps.into(),
        state: OperationState::Open,
    };
    run(stage.ledger.add_operation(&click)).unwrap();

    assert_eq!(trying(starts(&stage)), shown);
    let [new, expected] = [&stage, &undisturbed].map(published);
    assert_eq!(new.parent, stage.base);
    assert_eq!(new.files, expected.files);
    let [build, expected] = [&stage, &undisturbed].map(|one| one.record("marks").build.unwrap());
    assert_eq!((build.hash, build.files), (expected.hash, expected.files));
    let [app, expected] = [&stage, &undisturbed].map(|one| one.files(&one.their_fork()));
    assert_eq!(app, expected);
}

/// The first half went well, and by now the ledger says something else. Nothing is published, no trial begins, and Ana can
/// try another wish.
fn ends(change: &dyn Fn(&Stage)) -> Result<Stands, Problem> {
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
}

/// An update brings a new release, and builds the parent of a wish again. It never does that with one below it alone:
/// if that one is gone, the next wish would end like this one, so nobody is told to ask again.
#[test]
fn a_wish_that_stands_on_something_that_is_gone_ends() {
    let one = release("release-1");
    let no_base = ends(&|stage| run(stage.ledger.remove_base(&one)).unwrap());
    assert_eq!(no_base, Err(Problem::Changed));
    for (what, goes) in GONE {
        let parent = ends(&|stage| stage.machines.change_version("plans", goes));
        assert_eq!(parent, Err(Problem::Changed), "{what}");
        let below = ends(&|stage| stage.machines.change_version("steps", goes));
        let Err(Problem::Owner { why, .. }) = below else {
            panic!("{what}: {below:?}")
        };
        assert!(why.contains("steps"), "{what}: {why}");
    }
}

#[test]
fn a_wish_whose_app_cannot_be_made_again_ends() {
    for id in ["steps", "plans"] {
        for (what, breaks) in WRONG {
            let build = ready(false).record(id).build.unwrap();
            let answer = ends(&|stage| {
                let breaks = |row: &mut VersionRecord| breaks(row.build.as_mut().unwrap());
                stage.machines.change_version(id, breaks);
            });
            let Err(Problem::Owner { why, .. }) = answer else {
                panic!("{id}: {what}: {answer:?}")
            };
            // Nothing else says which one it is.
            assert!(why.contains(build.hash.0.as_str()), "{id}: {what}: {why}");
            assert!(!why.contains("secret"), "{id}: {what}: {why}");
        }
    }
}

/// The owner reads only this, because the text beside it can quote somebody's code.
#[test]
fn each_end_for_the_owner_has_its_reason() {
    let reason = |answer: Result<Stands, Problem>| match answer {
        Err(Problem::Owner { reason, .. }) => reason,
        other => panic!("{other:?}"),
    };
    for (what, goes) in GONE {
        let below = ends(&|stage| stage.machines.change_version("steps", goes));
        assert_eq!(reason(below), ForOwner::BelowIsGone, "{what}");
    }
    for (what, breaks) in WRONG {
        for id in ["steps", "plans"] {
            let others = ends(&|stage| {
                let breaks = |row: &mut VersionRecord| breaks(row.build.as_mut().unwrap());
                stage.machines.change_version(id, breaks);
            });
            let others = reason(others);
            assert_eq!(others, ForOwner::BelowHasOtherFiles, "{what}, {id}");
        }
    }
    // Nothing is below this one, and its own change makes other files now.
    let stage = Stage::new();
    let page = file("pages/home.php", "home\nmore\n");
    stage.outside.lie_about(page);
    let own = run(stage.program().start(&ana(), &version("steps")));
    assert_eq!(reason(own), ForOwner::OtherFiles);
}

/// Another honest build of `plans`: its page has another line, and its check is the same. Nobody has it as their app.
fn another_build(stage: &Stage) -> Build {
    let page = "CHANGE 1\nNEW pages/plans.php\nCONTENT\nMy plans\nTwo\nEND\nDONE\n";
    let machines = &stage.machines;
    let row = machines.add_version("again", wish("steps"), "release-1", page);
    Build {
        check: stage.record("plans").build.unwrap().check,
        ..row.build.unwrap()
    }
}

/// The clean point says which build of its parent the wish was checked on. With another one in the row, people would
/// get files that nobody has tested together.
#[test]
fn a_wish_whose_parent_has_another_clean_point_by_now_ends() {
    let its_point = ends(&|stage| {
        let clean_point = another_build(stage).clean_point;
        stage.machines.change_version("plans", |row| {
            row.build.as_mut().unwrap().clean_point = clean_point;
        });
    });
    assert_eq!(its_point, Err(Problem::Changed), "only the point");
    let all_of_it = ends(&|stage| {
        let build = another_build(stage);
        let machines = &stage.machines;
        machines.change_version("plans", |row| row.build = Some(build));
    });
    assert_eq!(all_of_it, Err(Problem::Changed), "another build");
}

/// The AI reads the files of the parent, and the clean point says which build they are from. Whenever the row gets
/// another build, both are of the same one.
#[test]
fn a_first_build_takes_the_files_and_the_clean_point_from_one_build() {
    let undisturbed = on_two_wishes(false);
    undisturbed.ask(&marks()).unwrap();
    let mut seen = BTreeSet::new();
    for number in looks(&undisturbed) {
        let stage = on_two_wishes(false);
        let old = stage.record("plans").build.unwrap();
        let new = another_build(&stage);
        let points = [old.clean_point, new.clean_point.clone()];
        let machines = stage.machines.clone();
        stage.outside.before(number, move || {
            machines.change_version("plans", |row| row.build = Some(new));
        });
        let made = match stage.ask(&marks()) {
            Ok(End::Checked(made)) => *made,
            other => panic!("call {number}: {other:?}"),
        };
        let question = stage.model.asked().pop().unwrap().input;
        let pages = ["My plans\nOne\n", "My plans\nTwo\n"];
        let is_read = pages.map(|page| question.contains(page));
        let is_parent = points.map(|point| made.parent == point);
        assert_eq!(is_read, is_parent, "before call {number}");
        seen.insert(is_parent);
    }
    assert_eq!(seen.len(), 2, "each of the two was the parent once");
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
