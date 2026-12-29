//! A whole wish on the app of a package (spec 10): from the words to a change that passed its check.
//! `tests/package-wish.sh` starts both tests. Real are the builder, the check runner, the visits, the access check, the
//! data endpoint and the PHP of the app, in one container. The machines, points and forks, the database, the ledger and
//! the clock are fakes, so nothing here says anything about virtax or Postgres.
#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

mod again;
#[path = "../first_wish/notes.rs"]
mod notes;
mod stage;
#[path = "../release_checks/wire.rs"]
mod wire;

use notes::Notes;
use serde_json::{Value, json};
use stage::{Folder, Stage, Wish};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;
use yours_adapter_llm::{Claude, Client, Paid, Price, Settings, Way};
use yours_core::secret::Secret;
use yours_testkit::model::{FakeModel, Recording};
use yours_wishes::build::{End, NotYet};

/// Who asks and their words, from `guests/team-app/wishes`.
fn wish(folder: &Folder, name: &str) -> Wish {
    let text = folder.text(&format!("wishes/{name}/wish.json"));
    let its: Value = serde_json::from_str(&text).unwrap();
    let text = |field: &str| its[field].as_str().unwrap().to_owned();
    Wish {
        author: text("as"),
        words: text("wish"),
    }
}

/// The three wishes with our own checks and changes in the place of the AI's: each goes through. The second try of the
/// first one has the right change, after one that changes nothing that the check sees.
#[tokio::test]
#[ignore = "needs the team app in a container: tests/package-wish.sh stage"]
async fn the_wishes_that_we_wrote_by_hand_go_through() {
    for name in ["busy-people", "paste-a-list", "waiting-for"] {
        let folder = Folder::read();
        let check: Value =
            serde_json::from_str(&folder.text(&format!("wishes/{name}/check.json"))).unwrap();
        let check = json!({ "says": "We wrote this test by hand.", "check": check }).to_string();
        let change = folder.text(&format!("wishes/{name}/change.txt"));
        let wrong =
            "CHANGE 1\nFILE public/app.css\nSEARCH\n/* Tokens */\nREPLACE\n/* None */\nEND\nDONE\n";
        let answers = vec![
            Recording::okay(),
            Recording::new("app-wish-check", &check),
            Recording::new("app-wish-code", wrong),
            Recording::new("app-wish-code", &change).on_try(2),
        ];
        let wish = wish(&folder, name);
        let stage = Stage::new(folder).await;
        let model = Arc::new(FakeModel::new(answers));
        let (end, said) = stage.build(wish, model, "a-model").await;
        let Ok(End::Checked(checked)) = end else {
            panic!("{name}: {end:?}: {said:#?}");
        };
        assert_eq!(
            checked.change,
            yours_wishes::change::parse(&change).unwrap()
        );
        let why: Vec<_> = said.iter().filter_map(|(_, why)| why.as_deref()).collect();
        assert!(
            matches!(why[..], [one] if one.contains("failed") || one.contains("not_found")),
            "{name}: {said:#?}"
        );
        println!("{name}: checked, not noticed: {:?}", checked.not_noticed);
    }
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
        cap_micro_dollars: of("PACKAGE_WISH_CAP").parse().unwrap(),
    }
}

fn of(name: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| panic!("{name} is missing"))
}

/// One attempt with the real AI. Whatever comes of it is a result, so it only fails if the wish has not ended.
#[tokio::test]
#[ignore = "asks the AI, with the sign-in of this computer: tests/package-wish.sh ai"]
async fn a_wish_through_claude_p() {
    let out = PathBuf::from(of("PACKAGE_WISH_FOLDER"));
    let name = of("PACKAGE_WISH");
    let client = Client::open(Settings {
        folder: out.join("client"),
        paid: Some(paid(&out)),
    });
    let notes = Notes::new(client.unwrap(), out.join(&name));
    let folder = Folder::read();
    let wish = wish(&folder, &name);
    let stage = Stage::new(folder).await;
    let (author, words) = (wish.author.clone(), wish.words.clone());
    let started = Instant::now();
    let (end, said) = stage.build(wish, notes.clone(), MODEL).await;
    let steps = said
        .iter()
        .map(|(step, why)| json!({ "step": step, "why_not_used": why }));
    let mut result = json!({
        "as": author,
        "words": words,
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
            let check = format!("{:#}\n", json!(checked.check));
            notes.keep("check.json", check.as_bytes());
            for file in stage.folder().changed(&checked.change) {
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
