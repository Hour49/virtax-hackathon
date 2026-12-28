//! Asks the AI to build a wish of release 1 again on release 2 (`guests/team-app-v2`), with the question that an update asks at its
//! second try: at the first one the old code still fitted the files, and then the wish's own check failed.
//! Nothing runs here but the question and the answer: what the new code does is looked at afterwards.

use crate::notes::Notes;
use crate::stage::{FAMILY, Files, Folder, Wish, files_in};
use crate::{MODEL, of, paid, wish};
use control::wiring::package::AppPackage;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;
use yours_adapter_llm::{Client, Settings};
use yours_core::files::apply;
use yours_core::formats::change::{Change, SourceFile};
use yours_core::formats::check::{Check, Failure};
use yours_core::formats::release::{AppSource, ImageRef};
use yours_core::operation::{NoHook, Runner};
use yours_core::ports::fleet::Fleet;
use yours_core::ports::ledger::Ledger;
use yours_core::ports::versions::{LastFailure, Rebuild, RebuildOrder};
use yours_core::serves::{AppVersion, World};
use yours_core::version::{VersionRecord, WishWords};
use yours_testkit::answers::FakeChecks;
use yours_testkit::build::{built, family, release, version};
use yours_testkit::connections::FakeConnections;
use yours_testkit::fleet::FakeFleet;
use yours_testkit::guest::{Inside, PlainApp};
use yours_testkit::ledger::FakeLedger;
use yours_testkit::live::FakeLive;
use yours_testkit::platform::FakePlatform;
use yours_testkit::system::FakeClock;
use yours_testkit::updates::FakeReleases;
use yours_wishes::build::{Builder, Package, Ports, Settings as Asks};
use yours_wishes::change::parse;

const RELEASE: &str = "release-2";
/// The version as it was before the update.
const OLD: &str = "before";
/// What an update writes in the place of the page (`yours_updates::rebuild`).
const NO_PAGE: &str =
    "What the page showed is not said here, because it can be about a real person.";

/// What the AI hears about release 2: as `AppPackage::for_questions` has it, which only `control` itself can call.
fn next_package(guests: &Path) -> (AppPackage, Package) {
    let next = guests.join("team-app-v2/package");
    let both = [guests.join("team-app/package"), next.clone()];
    let package = AppPackage::read_all(&both).unwrap().unwrap();
    let steps = package.contracts.steps();
    let data = steps.fold((*package.data).clone(), |data, step| step.data(&data));
    let text = |name: &str| std::fs::read_to_string(next.join(name)).unwrap();
    let contract = package.contracts.newest().clone();
    let texts = [contract.text().to_owned(), data.text(), text("names.json")];
    let questions = Package::new(text("about.md"), texts, &contract, &data);
    (package, questions)
}

/// The first failure of the old code on release 2, as an update stores it: without the text of the page and without
/// what stands after the `?`.
fn what_failed(file: &Path) -> LastFailure {
    let mut failure: Value = serde_json::from_slice(&std::fs::read(file).unwrap()).unwrap();
    let seen = &mut failure["observed"];
    let path = seen["path"].as_str().unwrap().split('?').next().unwrap();
    *seen = json!({ "path": path, "status": seen["status"], "text": NO_PAGE, "truncated": false });
    let failure: Failure = serde_json::from_value(failure).unwrap();
    LastFailure::CheckFailed(failure)
}

/// What the first run of the wish left behind: its words, its code and its check.
struct Before {
    wish: Wish,
    code: Change,
    check: Check,
}

impl Before {
    fn read(guests: &Path, name: &str) -> Self {
        let run = guests.join("../evidence/team-app-wishes/run").join(name);
        let read = |file: &str| std::fs::read_to_string(run.join(file)).unwrap();
        Self {
            wish: wish(&Folder::read(), name),
            code: parse(&read("app-wish-code-try-1.txt")).unwrap(),
            check: serde_json::from_str(&read("check.json")).unwrap(),
        }
    }
}

/// The builder for release 2, whose files are `files`. The ledger knows the version of the wish.
async fn builder(
    package: AppPackage,
    questions: Package,
    files: &Files,
    model: Arc<Notes>,
) -> Builder {
    let platform = Arc::new(FakePlatform::default());
    let ledger = Arc::new(FakeLedger::default());
    let clock = Arc::new(FakeClock::new(package.now()));
    let live = FakeLive::default();
    let (now, contracts) = (release(RELEASE), package.contracts.clone());
    live.add_app(World::Live, contracts, &package.data, now.clone());
    let live = Arc::new(live);
    let fleet = FakeFleet::new(platform.clone(), ledger.clone(), clock.clone());
    let fleet = Arc::new(fleet.with_live(live.clone()));
    let image = format!("team-app-v2@sha256:{}", "b".repeat(64));
    let reference = ImageRef::new(image).unwrap();
    let source = AppSource::Image { reference };
    let inside = Inside {
        files: files.clone(),
        ..Inside::default()
    };
    fleet.add_app(&source, Arc::new(PlainApp), inside).unwrap();
    let data = fleet.capture_database().await.unwrap();
    fleet.build_base(&now, &source, &data).await.unwrap();
    let row = VersionRecord {
        family: family(FAMILY),
        ..built(OLD)
    };
    ledger.save_version(&row).await.unwrap();
    let ports = Ports {
        model,
        checks: Arc::new(FakeChecks::new(|_, _, _| panic!("no check runs here"))),
        connections: Arc::new(FakeConnections::new(platform.clone(), live.clone())),
        fleet,
        workspace: platform.clone(),
        dialer: platform,
        store: live.clone(),
        release: live,
        runner: Arc::new(Runner::new(ledger.clone(), Arc::new(NoHook))),
        ledger,
        releases: Arc::new(FakeReleases::default()),
        clock,
    };
    let asks = Asks {
        model: MODEL.to_owned(),
        max_answer_tokens: 32_000,
    };
    // With one package there is no other contract that the release could have.
    Builder::for_package(ports, asks, questions, vec![]).unwrap()
}

#[tokio::test]
#[ignore = "asks the AI, with the sign-in of this computer: tests/package-wish.sh again"]
async fn a_wish_is_built_again_through_claude_p() {
    let guests = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../guests");
    let (out, name) = (PathBuf::from(of("PACKAGE_WISH_FOLDER")), of("PACKAGE_WISH"));
    let before = Before::read(&guests, &name);
    let client = Client::open(Settings {
        folder: out.join("client"),
        paid: Some(paid(&out)),
    });
    let notes = Notes::new(client.unwrap(), out.join(&name));
    let (package, questions) = next_package(&guests);
    let files = files_in(&guests.join("team-app-v2"));
    let builder = builder(package, questions, &files, notes.clone()).await;
    let failure = what_failed(Path::new(&of("PACKAGE_WISH_FAILURE")));
    let order = RebuildOrder {
        version: version(OLD),
        new_parent: AppVersion::Main,
        release: release(RELEASE),
        words: WishWords::new(before.wish.words.clone()).unwrap(),
        old_change: before.code,
        names: before.check.names,
        try_number: 2,
        last_failure: Some(failure.clone()),
    };
    let started = Instant::now();
    let answer = builder.rebuild(&order).await;
    let mut result = json!({
        "as": before.wish.author,
        "words": before.wish.words,
        "release": RELEASE,
        "what_failed": failure,
        "seconds": started.elapsed().as_secs(),
        "questions": notes.asked(),
    });
    match &answer {
        Ok(rebuilt) => {
            result["end"] = json!("rebuilt");
            result["made_by"] = json!(rebuilt.made_by);
            result["blocks"] = json!(rebuilt.change.as_slice().len());
            let files = files.into_iter();
            let files = files.map(|(path, content)| SourceFile { path, content });
            let files: Vec<_> = files.collect();
            for file in apply(&files, rebuilt.change.as_slice()).unwrap() {
                notes.keep(&format!("files/{}", file.path), &file.content);
            }
        }
        Err(error) => result["end"] = json!(error.to_string()),
    }
    notes.keep("result.json", format!("{result:#}\n").as_bytes());
    println!("{result:#}");
    assert!(answer.is_ok(), "there is no answer that can be used");
}
