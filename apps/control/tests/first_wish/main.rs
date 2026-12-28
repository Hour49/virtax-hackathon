//! A whole wish on the real class app: from the words to a change that passed its check. `tests/first-wish.sh`
//! starts both tests. Real are the builder, the check runner, the visits, the access check, the data endpoint and
//! the PHP of the class app, in one container. The machines, points and forks, the database, the ledger and the
//! clock are fakes, so nothing here says anything about virtax.
#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

mod cards;
mod notes;
mod stage;
#[path = "../release_checks/wire.rs"]
mod wire;

use notes::Notes;
use serde_json::json;
use stage::{Stage, Wish, changed};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;
use yours_adapter_llm::{Claude, Client, Paid, Price, Settings, Way};
use yours_core::secret::Secret;
use yours_testkit::model::{FakeModel, Recording};
use yours_wishes::build::{End, NotYet};

/// The four tasks of `pupil-1` that are open in the test school, by their deadlines.
const CHECK: &str = r#"{"says":"The test opens the list as a pupil.","check":{"version":1,
"names":{"links":["My open tasks"],"headings":["My open tasks"],"labels":[],"records":[]},
"scenes":[{"as":"pupil-1","steps":[{"open":"/"},{"follow":{"link":"My open tasks"}},
{"expect_order":{"in":{"heading":"My open tasks"},
"texts":["Read a weather chart","Compare two leaves","Build a careful field notebook","A short reflection"]}}]}]}}"#;

/// A page with these lines in its handler, before the list.
fn page(lines: &str) -> String {
    format!(
        "CHANGE 1
NEW pages/open.php
CONTENT
<?php
return ['menu' => 'My open tasks', 'roles' => ['pupil'], 'order' => 50,
    'handler' => static function (DataApi $api, array $me): string {{
        $done = array_column($api->submissions(), 'assignment');
        $tasks = $api->assignments();
{lines}
        echo '<h1>My open tasks</h1><ul>';
        foreach ($tasks as $task) {{ echo '<li>' . h($task['title']) . '</li>'; }}
        echo '</ul>';
        return 'My open tasks';
    }}];
END
DONE"
    )
}

/// The stage itself, without the AI: only the right change passes, and each wrong one is refused for its own fault.
#[tokio::test]
#[ignore = "needs the class app in a container: tests/first-wish.sh stage"]
async fn the_stage_tells_a_right_change_from_a_wrong_one() {
    let open =
        "$tasks = array_filter($tasks, fn(array $t): bool => !in_array($t['id'], $done, true));";
    let right = page(open);
    let answers = [
        ("wish-check", 1, CHECK.to_owned()),
        ("wish-code", 1, page("$tasks = = $tasks;")),
        ("wish-code", 2, page("")),
        ("wish-code", 3, right.clone()),
    ];
    let answers =
        answers.map(|(prompt, number, text)| Recording::new(prompt, &text).on_try(number));
    let answers = answers.into_iter().chain([Recording::okay()]);
    let stage = Stage::new().await;
    let (end, said) = stage
        .build(
            Wish::first(),
            Arc::new(FakeModel::new(answers.collect())),
            "a-model",
        )
        .await;
    let Ok(End::Checked(checked)) = end else {
        panic!("{end:?}: {said:#?}");
    };
    assert_eq!(checked.change, yours_wishes::change::parse(&right).unwrap());
    let why: Vec<_> = said.iter().filter_map(|(_, why)| why.as_deref()).collect();
    let [syntax, all] = why[..] else {
        panic!("{said:#?}");
    };
    assert!(
        syntax.contains("syntax error") && syntax.contains("pages/open.php"),
        "{syntax}"
    );
    assert!(all.contains("expectation_failed"), "{all}");

    // Another pupil has handed in other tasks, and a teacher has no such page.
    let pages: BTreeMap<_, _> = stage.look(&checked.change).await.into_iter().collect();
    let page = String::from_utf8_lossy(&pages["pupil-2-open-200.html"]);
    assert!(page.contains("Observe the winter sky") && !page.contains("Compare two leaves"));
    assert!(
        pages.contains_key("teacher-1-open-403.html"),
        "{:?}",
        pages.keys()
    );
}

const MODEL: &str = "claude-opus-5-6";

/// `claude -p` with the normal sign-in, and a cap in micro-dollars of list price.
fn paid(folder: &Path) -> Paid {
    let price = Price {
        input: 4_000_000,
        output: 20_000_000,
    };
    let claude = Claude {
        program: of("CLAUDE_PROGRAM").into(),
        config: of("CLAUDE_CONFIG_DIR").into(),
        address: Secret::new(of("CLAUDE_ADDRESS")),
        scratch: folder.join("scratch"),
    };
    Paid {
        way: Way::Claude(claude),
        prices: BTreeMap::from([(MODEL.to_owned(), price)]),
        cap_micro_dollars: of("FIRST_WISH_CAP").parse().unwrap(),
    }
}

fn of(name: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| panic!("{name} is missing"))
}

/// The frozen words, and nothing of what the judge gets.
#[test]
fn a_frozen_wish_is_its_words_and_its_role() {
    let wish = Wish::frozen("10");
    let words = "Warn me before I give a class two deadlines on the same day.";
    assert_eq!((wish.author, wish.words.as_str()), ("teacher-1", words));
    for number in 1..=10 {
        let words = Wish::frozen(&number.to_string()).words;
        assert!(!words.contains(['\n', '*', '"']), "{words}");
    }
}

/// One attempt with the real AI. Whatever comes of it is a result, so it only fails if the wish has not ended.
#[tokio::test]
#[ignore = "asks the AI, with the sign-in of this computer: tests/first-wish.sh ai"]
async fn a_wish_through_claude_p() {
    let folder = PathBuf::from(of("FIRST_WISH_FOLDER"));
    let (name, wish) = match std::env::var("FIRST_WISH_NUMBER") {
        Ok(number) => (format!("wish-{number:0>2}"), Wish::frozen(&number)),
        Err(_) => ("attempt".to_owned(), Wish::first()),
    };
    let client = Client::open(Settings {
        folder: folder.join("client"),
        paid: Some(paid(&folder)),
    });
    let notes = Notes::new(client.unwrap(), folder.join(name));
    let stage = Stage::new().await;
    let started = Instant::now();
    let (words, role) = (wish.words.clone(), wish.role);
    let (end, said) = stage.build(wish, notes.clone(), MODEL).await;
    let steps = said
        .iter()
        .map(|(step, why)| json!({ "step": step, "why_not_used": why }));
    let mut result = json!({
        "words": words,
        "role": role,
        "seconds": started.elapsed().as_secs(),
        "questions": notes.asked(),
        "steps": steps.collect::<Vec<_>>(),
    });
    match &end {
        Ok(End::Checked(checked)) => {
            result["end"] = json!("checked");
            result["says"] = json!(checked.says);
            result["blocks"] = json!(checked.change.as_slice().len());
            result["not_noticed"] = json!(checked.not_noticed);
            result["not_looked_at"] = json!(checked.not_looked_at);
            notes.keep(
                "check.json",
                format!("{:#}\n", json!(checked.check)).as_bytes(),
            );
            for file in changed(&checked.change) {
                notes.keep(&format!("files/{}", file.path), &file.content);
            }
        }
        Ok(End::No(no)) => result["end"] = json!({ "no": no, "text": no.to_string() }),
        Err(NotYet::Later { .. }) => result["end"] = json!("later"),
        Err(other) => result["end"] = json!(other.to_string()),
    }
    notes.keep("result.json", format!("{result:#}\n").as_bytes());
    println!("{result:#}");
    assert!(end.is_ok(), "the wish has not ended");
}
