//! The port `Rebuild`, and the prompt that it shares with a first build.

use super::support::{FAMILY, Fakes, NOTHING, app, as_part, names, part, settings};
use crate::build::Builder;
use crate::change::{apply, parse};
use crate::versions::{GONE, WRONG};
use serde_json::{Value, json};
use std::fs;
use std::path::Path;
use std::sync::Arc;
use yours_core::formats::change::{Change, SourceFile};
use yours_core::formats::check::{Failure, Names};
use yours_core::ids::Hash;
use yours_core::operation::NoHook;
use yours_core::ports::fleet::FleetError;
use yours_core::ports::ledger::Ledger;
use yours_core::ports::model::ModelError;
use yours_core::ports::versions::{LastFailure, Rebuild, RebuildError, RebuildOrder, Rebuilt};
use yours_core::serves::AppVersion;
use yours_core::text::Text;
use yours_core::version::{MadeBy, VersionRecord};
use yours_testkit::answers::FakeChecks;
use yours_testkit::build::{built, family, file, release, version, wish};
use yours_testkit::fleet::{FleetCall, FleetFault};
use yours_testkit::guest::PlainApp;
use yours_testkit::model::Recording;
use yours_testkit::{run, suite};

const PROMPT: &str = include_str!("../prompts/wish-code-3.md");

/// It fits the files of `release-2`, and not those of `release-1`.
const NEW_CHANGE: &str = "CHANGE 1\nFILE pages/tasks.php\nSEARCH\nthree\nREPLACE\nfour\nEND\nDONE";
const OLD_CHANGE: &str = "CHANGE 1\nFILE pages/tasks.php\nSEARCH\ntwo\nREPLACE\nfour\nEND\nDONE\n";

fn contract(path: &str) -> String {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    fs::read_to_string(root.join(path)).unwrap()
}

/// The answer to the question for this try.
pub fn says(try_number: u8, reply: &str) -> Recording {
    Recording::new("wish-code", reply).on_try(try_number)
}

/// A wish that was built on `release-1`. The files of `release-2` are others, and it is not live yet.
pub fn world(answers: Vec<Recording>) -> Fakes {
    let mut fakes = Fakes::new(Arc::new(PlainApp), app(), answers);
    let new = vec![
        file("pages/home.php", "home\n"),
        file("pages/tasks.php", "one\nthree\n"),
    ];
    fakes.add_release("release-2", Arc::new(PlainApp), new);
    let row = VersionRecord {
        family: family(FAMILY),
        ..built("notes")
    };
    run(fakes.ledger.save_version(&row)).unwrap();
    fakes
}

fn builder(fakes: &Fakes) -> Builder {
    let checks = FakeChecks::new(|_, _, _| panic!("a rebuild runs no check"));
    Builder::new(fakes.ports(Arc::new(checks), Arc::new(NoHook)), settings()).unwrap()
}

pub fn order(try_number: u8) -> RebuildOrder {
    let names: Names = serde_json::from_value(json!({
        "links": ["My notes"], "headings": [], "labels": ["Note"], "records": [],
    }))
    .unwrap();
    RebuildOrder {
        version: version("notes"),
        new_parent: AppVersion::Main,
        release: release("release-2"),
        words: Text::new("Let me keep a note.").unwrap(),
        old_change: parse(OLD_CHANGE).unwrap(),
        names,
        try_number,
        last_failure: None,
    }
}

pub fn rebuild(fakes: &Fakes, order: &RebuildOrder) -> Result<Rebuilt, RebuildError> {
    let rebuilt = run(builder(fakes).rebuild(order));
    assert_eq!(fakes.left(), NOTHING);
    rebuilt
}

#[test]
fn the_port_suite_passes() {
    run(suite::rebuild::run(async || suite::rebuild::Setup {
        rebuild: Arc::new(builder(&world(vec![
            says(1, "Here it is."),
            says(2, NEW_CHANGE),
        ]))),
        order: order(1),
    }));
}

#[test]
fn rebuild_asks_once() {
    let fakes = world(vec![says(1, NEW_CHANGE)]);
    let rebuilt = rebuild(&fakes, &order(1)).unwrap();
    let prompt_version = "wish-code-3".to_owned();
    let made_by = MadeBy {
        model: "a-model".to_owned(),
        prompt_version,
    };
    assert_eq!(
        rebuilt,
        Rebuilt {
            change: parse(NEW_CHANGE).unwrap(),
            made_by
        }
    );

    let asked = fakes.model.asked();
    assert_eq!(asked.len(), 1);
    let parts = [
        "THE APP: pages/home.php",
        "THE APP: pages/tasks.php",
        "THE TEST SCHOOL",
        "NAMES",
        "FAMILY ID",
        "THE WISH",
        "AN EARLIER CHANGE",
    ];
    assert_eq!(names(&asked[0]), parts);
    let text = |name: &str| part(&asked[0], name);
    // The files of the release that comes, not of the live one.
    assert_eq!(text("THE APP: pages/tasks.php"), as_part("one\nthree\n"));
    let its_names: Value = serde_json::from_str(&text("NAMES").unwrap()).unwrap();
    assert_eq!(its_names, json!({ "version": 1, "names": order(1).names }));
    // The small records that people have saved belong to this family.
    assert_eq!(text("FAMILY ID"), as_part(FAMILY));
    assert_eq!(text("THE WISH"), as_part("Let me keep a note."));
    assert_eq!(text("AN EARLIER CHANGE"), as_part(OLD_CHANGE));
}

#[test]
fn a_rebuild_starts_from_its_parent() {
    let mut fakes = world(vec![says(1, NEW_CHANGE)]);
    let page = "CHANGE 1\nNEW pages/parent.php\nCONTENT\nPage of the parent\nEND\nDONE";
    let machines = &fakes.machines;
    machines.add_version("parent", AppVersion::Main, "release-2", page);
    fakes.nothing_is_ours();
    rebuild(
        &fakes,
        &RebuildOrder {
            new_parent: wish("parent"),
            ..order(1)
        },
    )
    .unwrap();
    let page = part(&fakes.model.asked()[0], "THE APP: pages/parent.php");
    assert_eq!(page, as_part("Page of the parent"));
}

/// Two wishes on the app of `release-2`, and the third one is built again. The first one has changed the page that
/// `NEW_CHANGE` changes.
fn on_two_wishes() -> (Fakes, RebuildOrder) {
    let mut fakes = world(vec![says(1, NEW_CHANGE)]);
    let first = "CHANGE 1\nFILE pages/tasks.php\nSEARCH\nthree\nREPLACE\nthree\nfirst\nEND\nDONE";
    let second = "CHANGE 1\nNEW pages/second.php\nCONTENT\nsecond\nEND\nDONE";
    let machines = &fakes.machines;
    machines.add_version("first", AppVersion::Main, "release-2", first);
    machines.add_version("second", wish("first"), "release-2", second);
    fakes.nothing_is_ours();
    let order = RebuildOrder {
        new_parent: wish("second"),
        ..order(1)
    };
    (fakes, order)
}

/// A paid answer is found again by its whole question, and after "not now" the same try comes again. Every machine lies
/// that can, each time in another way: if one of them could change the question, each of these calls would be paid.
#[test]
fn a_rebuild_asks_the_same_question_whatever_the_machines_say() {
    let asks = |they_lie: bool| {
        let (fakes, order) = on_two_wishes();
        fakes.machines.lie(they_lie);
        let first = rebuild(&fakes, &order);
        assert!(first.is_ok(), "{first:?}");
        let spent = fakes.model.spent_micro_dollars();
        assert_eq!(rebuild(&fakes, &order), first);
        let paid = fakes.model.spent_micro_dollars() - spent;
        assert_eq!(paid, 0, "the same try is paid twice");
        let base = run(fakes.ledger.base(&release("release-2"))).unwrap();
        let main = base.unwrap().point;
        assert_eq!(fakes.machines.asked_for_files(), [main.clone(), main]);
        fakes.model.asked()
    };
    let asked = asks(true);
    let page = |name: &str| part(&asked[0], &format!("THE APP: pages/{name}.php"));
    assert_eq!(page("tasks"), as_part("one\nthree\nfirst\n"));
    assert_eq!(page("second"), as_part("second\n"));
    assert_eq!(asks(false), asked);
}

/// Nobody pays for a question then. "Gone" is `NotBuilt`, as it always was: the caller reads the ledger again. The rest
/// uses up the try, because the ledger says the same tomorrow.
#[test]
fn a_rebuild_whose_app_cannot_be_made_again_pays_for_nothing() {
    let answers = |change: &dyn Fn(&Fakes)| {
        let (fakes, order) = on_two_wishes();
        change(&fakes);
        (rebuild(&fakes, &order), fakes.model.asked().len())
    };
    let is_gone = || (Err(FleetError::NotBuilt.into()), 0);
    let release_2 = release("release-2");
    let no_base = answers(&|fakes| run(fakes.ledger.remove_base(&release_2)).unwrap());
    assert_eq!(no_base, is_gone());
    for id in ["first", "second"] {
        for (what, goes) in GONE {
            let answer = answers(&|fakes| fakes.machines.change_version(id, goes));
            assert_eq!(answer, is_gone(), "{id}: {what}");
        }
        for (what, breaks) in WRONG {
            let why = "The files of the version that this one is built on can't be made again.";
            let why = why.to_owned();
            let answer = answers(&|fakes| {
                let breaks = |row: &mut VersionRecord| breaks(row.build.as_mut().unwrap());
                fakes.machines.change_version(id, breaks);
            });
            let not_usable = Err(RebuildError::NotUsable { why });
            assert_eq!(answer, (not_usable, 0), "{id}: {what}");
        }
    }
}

/// Only a first build has one. Here it would leave people behind.
#[test]
fn a_rebuild_has_no_limit_for_wishes_on_each_other() {
    let mut fakes = world(vec![says(1, NEW_CHANGE)]);
    let mut new_parent = AppVersion::Main;
    for number in 1..=40 {
        let id = format!("below-{number}");
        let page = format!("CHANGE 1\nNEW pages/{id}.php\nCONTENT\n{id}\nEND\nDONE");
        let machines = &fakes.machines;
        machines.add_version(&id, new_parent, "release-2", &page);
        new_parent = wish(&id);
    }
    fakes.nothing_is_ours();
    let order = RebuildOrder {
        new_parent,
        ..order(1)
    };
    rebuild(&fakes, &order).unwrap();
    // Two of the main app, and one of each wish.
    let asked = names(&fakes.model.asked()[0]);
    let pages = asked.iter().filter(|name| name.starts_with("THE APP: "));
    assert_eq!(pages.count(), 42);
}

#[test]
fn a_rebuild_says_why_it_failed() {
    // It fits only the old files.
    let blocks = parse(OLD_CHANGE).unwrap();
    let new = [file("pages/tasks.php", "one\nthree\n")];
    let misfit = apply(&new, blocks.as_slice()).unwrap_err().to_string();
    let same = NEW_CHANGE.replace("four", "three");
    let cases = [
        (OLD_CHANGE, misfit),
        (&same, "The change fits, but it changes nothing.".to_owned()),
        ("Here it is.", parse("Here it is.").unwrap_err().to_string()),
    ];
    for (answer, why) in cases {
        let fakes = world(vec![says(1, answer)]);
        assert_eq!(
            rebuild(&fakes, &order(1)),
            Err(RebuildError::NotUsable { why })
        );
        assert_eq!(fakes.model.asked().len(), 1);
    }

    // Counting is the caller's job, so it gets our own trouble as it is.
    let fakes = world(vec![says(1, NEW_CHANGE)]);
    fakes.model.faults.next((), ModelError::CutOff);
    assert_eq!(rebuild(&fakes, &order(1)), Err(ModelError::CutOff.into()));
    fakes
        .fleet
        .faults
        .next(FleetCall::Workspace, FleetFault::Full);
    assert_eq!(rebuild(&fakes, &order(1)), Err(FleetError::Full.into()));
    let nobodys = RebuildOrder {
        version: version("nobodys"),
        ..order(1)
    };
    assert_eq!(rebuild(&fakes, &nobodys), Err(FleetError::NotBuilt.into()));

    // The next try learns what happened, and nothing else about the check.
    let failure = contract("contracts/failure/examples/valid-page.json");
    let failure: Failure = serde_json::from_str(&failure).unwrap();
    let fakes = world(vec![says(2, NEW_CHANGE), says(3, NEW_CHANGE)]);
    let last_failure = Some(LastFailure::CheckFailed(failure.clone()));
    rebuild(
        &fakes,
        &RebuildOrder {
            last_failure,
            ..order(2)
        },
    )
    .unwrap();
    let last_failure = Some(LastFailure::NotUsable {
        why: "It does not fit.".to_owned(),
    });
    rebuild(
        &fakes,
        &RebuildOrder {
            last_failure,
            ..order(3)
        },
    )
    .unwrap();
    let asked = fakes.model.asked();
    let what = part(&asked[0], "WHAT HAPPENED").unwrap();
    assert_eq!(serde_json::from_str::<Failure>(&what).unwrap(), failure);
    assert_eq!(
        part(&asked[1], "WHAT HAPPENED"),
        as_part("It does not fit.")
    );
}

/// A release that names an image can have such a file, and nobody sees it before. The owner reads this.
#[test]
fn a_rebuild_names_a_file_that_is_no_text() {
    let mut fakes = world(vec![says(1, NEW_CHANGE)]);
    let new = vec![
        file("pages/home.php", "home\r\n"),
        file("pages/tasks.php", "one\nthree\n"),
    ];
    fakes.add_release("release-3", Arc::new(PlainApp), new);
    let order = RebuildOrder {
        release: release("release-3"),
        ..order(1)
    };
    let why = "pages/home.php is not UTF-8 text with LF line ends.".to_owned();
    let answer = rebuild(&fakes, &order);
    assert_eq!(answer, Err(RebuildError::NotUsable { why }));
    // The AI would not get the whole app, so nobody pays for a question.
    assert_eq!(fakes.model.asked(), []);
}

#[test]
fn a_change_becomes_its_text_again() {
    let code = [
        "",
        "CHANGE 1",
        "SEARCH",
        "REPLACE",
        "CONTENT",
        "END",
        "DONE",
        "FILE a",
        "NEW b",
        "FILE",
        r"\END",
        r"\\NEW b",
        r"\App\run();",
        r"\",
        " END",
        "END ",
        "ă",
        "",
    ];
    // Each of these lines, as `parse` wants to have it.
    let escaped: Vec<_> = code
        .iter()
        .map(|line| {
            let word = line.trim_start_matches('\\');
            let is_keyword = ["CHANGE 1", "SEARCH", "REPLACE", "CONTENT", "END", "DONE"];
            let is_block = word.starts_with("FILE ") || word.starts_with("NEW ");
            let escape = if is_keyword.contains(&word) || is_block {
                r"\"
            } else {
                ""
            };
            format!("{escape}{line}\n")
        })
        .collect();
    let code = escaped.concat();
    let every_escape = format!(
        "CHANGE 1\nFILE pages/a.php\nSEARCH\n{code}REPLACE\n{code}END\nFILE pages/b.php\nSEARCH\nx\nREPLACE\nEND\nNEW lib/c.php\nCONTENT\n{code}END\nNEW lib/d.php\nCONTENT\nEND\nDONE\n"
    );
    let changes = [
        contract("contracts/change/examples/valid-edit.txt"),
        contract("contracts/change/examples/valid-new-page.txt"),
        every_escape,
    ];
    for text in changes {
        let old_change: Change = parse(&text).unwrap();
        let fakes = world(vec![says(1, NEW_CHANGE)]);
        rebuild(
            &fakes,
            &RebuildOrder {
                old_change: old_change.clone(),
                ..order(1)
            },
        )
        .unwrap();
        let again = part(&fakes.model.asked()[0], "AN EARLIER CHANGE").unwrap();
        assert_eq!(parse(&again), Ok(old_change), "{again}");
    }
}

/// The text between two others.
fn between<'a>(text: &'a str, start: &str, end: &str) -> &'a str {
    let (_, rest) = text.split_once(start).unwrap();
    rest.split_once(end).unwrap().0
}

#[test]
fn the_code_prompt_keeps_its_word() {
    let fakes = world(vec![says(1, NEW_CHANGE)]);
    rebuild(&fakes, &order(1)).unwrap();
    let asked = fakes.model.asked().remove(0);
    assert_eq!(
        (asked.prompt.as_str(), asked.prompt_version),
        ("wish-code", 3)
    );
    assert_eq!(asked.instructions, PROMPT);
    assert_eq!(
        (asked.model, asked.max_answer_tokens),
        ("a-model".to_owned(), 16_000)
    );
    // A new text needs a new number, and starts with a case that failed.
    let hash = "523094d5b1713916a2d6585abab0f6075700aa05818a4cc6e46d4bd99e70394d";
    assert_eq!(Hash::of(PROMPT.as_bytes()).as_str(), hash);

    // The rules that hold for every check, word for word and in the same order. Only their lines may break elsewhere.
    let rules = |text: &str, start: &str| -> Vec<String> {
        let list = between(text, start, "\n\n").trim_start_matches("- ");
        let one_line = |rule: &str| rule.split_whitespace().collect::<Vec<_>>().join(" ");
        list.split("\n- ").map(one_line).collect()
    };
    let told = rules(PROMPT, "leave it\nas it is.\n\n");
    let agreed = rules(
        &contract("contracts/check/README.md"),
        "the code-writing call is always told them:\n\n",
    );
    assert_eq!(told.len(), 9);
    assert_eq!(told, agreed);

    // What the prompt shows as an answer can be used as one, on release 1 of the class app.
    let smallest = contract("guests/class-app/README.md");
    let smallest = between(&smallest, "```php\n", "```");
    let home = file(
        "pages/home.php",
        &contract("guests/class-app/pages/home.php"),
    );
    let examples: Vec<_> = PROMPT.split("```\nCHANGE 1\n").skip(1).collect();
    assert_eq!(examples.len(), 2);
    for (example, count) in examples.into_iter().zip([2, 1]) {
        let text = format!("CHANGE 1\n{}", example.split("```").next().unwrap());
        let change = parse(&text).unwrap();
        let made: Vec<SourceFile> = apply(std::slice::from_ref(&home), change.as_slice()).unwrap();
        assert_eq!(made.len(), count);
        if count == 2 {
            // The smallest page is the one in the README of the app.
            assert_eq!(made[0].content, smallest.as_bytes());
        }
    }
}
