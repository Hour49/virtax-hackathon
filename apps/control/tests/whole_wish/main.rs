//! Golden path 1 with everything real except virtax and the AI: the `live` wiring of `control`, its databases, the class
//! app in containers, and one wish from the sentence to the yes. `whole-wish.sh` starts it.
//!
//! In the place of `claude` stands a program that gives the answers of the AI to this very wish
//! (`stored_answers.py`). So our adapter, its ledger of costs, the builder and the wish's own test are the real ones.
//! virtax is a fake, so this says nothing about isolation, forks of memory or times. Nothing looks at the syntax of a
//! changed file either: that command runs in a machine, and the fake only says that all is well.
#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

#[path = "../whole_update/apps.rs"]
mod apps;
#[path = "../whole_update/docker.rs"]
mod docker;
mod person;
mod stage;
#[path = "../whole_update/virtax.rs"]
mod virtax;
#[allow(dead_code)]
#[path = "../release_checks/wire.rs"]
mod wire;

use control::shell::log::log;
use control::shell::settings::{LiveSchool, Way};
use control::wiring::live;
use person::{Page, Person};
use stage::{Open, Server};
use std::collections::BTreeSet;
use std::fs;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::time::sleep;
use tracing_subscriber::filter::LevelFilter;
use tracing_subscriber::util::SubscriberInitExt;
use yours_core::ids::Epoch;
use yours_core::machine::{MachineRecord, Purpose};
use yours_core::serves::{Serves, World};
use yours_core::version::{Build, VersionRecord, WishState};

/// Wish 3 of `evidence/ten-wishes`, and who asked for it.
const WISH: &str = "Show me one page with everything for this week.";
const AUTHOR: &str = "parent-1";
/// A parent too, and a pupil. Neither asks for anything.
const OTHERS: [&str; 2] = ["parent-2", "pupil-3"];
/// Only the wish has these.
const LINK: &str = "This week";
const HEADINGS: [&str; 2] = ["Due this week", "Messages this week"];
/// The pages of a wish that somebody still works on.
const NOT_YET: [&str; 2] = ["Your wish is in line", "We are working on your wish"];
const LONGEST: Duration = Duration::from_secs(300);
/// The regular work comes every minute, and the last of it needs a second round.
const CLEARED: Duration = Duration::from_secs(200);

fn is_the_normal_app(page: &Page) {
    assert_eq!(page.status, 200, "{}", page.text());
    assert!(page.heading().starts_with("Hello, "), "{}", page.text());
    assert!(!page.has_link(LINK), "{}", page.text());
}

async fn has_the_wish(who: &mut Person, home: &Page) {
    assert!(home.heading().starts_with("Hello, "), "{}", home.text());
    let week = who.follows(home, LINK).await;
    assert_eq!((week.status, week.heading().as_str()), (200, LINK));
    assert_eq!(week.texts("h2"), HEADINGS);
}

/// What the stand-in of `claude` was asked, one line for each question.
fn asked(server: &Server) -> Vec<String> {
    let Way::Claude { config, .. } = &server.real().ai.as_ref().unwrap().way else {
        panic!("the profile has another way to an AI")
    };
    let said = fs::read_to_string(config.join("asked")).unwrap_or_default();
    said.lines().map(str::to_owned).collect()
}

async fn the_wish(open: &Open) -> VersionRecord {
    let mut rows = open.ledger.versions().await.unwrap();
    assert_eq!(rows.len(), 1, "{rows:?}");
    rows.remove(0)
}

/// Person, version and trial of everybody who is not on the main app or tries something.
fn not_on_the_main_app(server: &Server) -> String {
    server.sql(
        "SELECT concat_ws(' ', person, version, coalesce(trial_version, '-')) FROM access \
         WHERE version <> 'main' OR trial_version IS NOT NULL ORDER BY person",
    )
}

fn everything(server: &Server) -> BTreeSet<String> {
    server.virtax.fake.everything().into_iter().collect()
}

/// Until it is ready to try. The others stay on the normal app all the time.
async fn sends_the_wish(author: &mut Person, others: &mut [Person]) -> Page {
    let ours = author.opens_ours().await;
    // The bar calls it that for whoever has no wish yet.
    let wishes = author.follows(&ours, "Make a wish").await;
    assert_eq!(wishes.heading(), "Make a wish");
    let mut page = author.presses(&wishes, "Send my wish", Some(WISH)).await;
    let (since, mut last) = (Instant::now(), String::new());
    loop {
        let heading = page.heading();
        if heading != last {
            println!("{:>6} ms  {heading}", since.elapsed().as_millis());
        }
        if !NOT_YET.contains(&heading.as_str()) {
            break;
        }
        last = heading;
        for who in others.iter_mut() {
            is_the_normal_app(&who.opens_the_app().await);
        }
        assert!(since.elapsed() < LONGEST, "not ready in time: {last}");
        sleep(Duration::from_millis(500)).await;
        page = author.loads_again(&page).await;
    }
    assert_eq!(
        page.heading(),
        "Your wish is ready to try",
        "{}",
        page.text()
    );
    page
}

/// How many of the apps that run have the changed files as they passed the test.
async fn apps_with(server: &Server, build: &Build) -> usize {
    let files = build.files.iter();
    let wanted: Vec<_> = files
        .map(|(path, hash)| (path.as_str(), hash.as_str()))
        .collect();
    let apps = server.files().await;
    let has_it = |app: &&std::collections::BTreeMap<String, String>| {
        wanted
            .iter()
            .all(|(path, hash)| app.get(*path).is_some_and(|there| there == hash))
    };
    apps.iter().filter(has_it).count()
}

async fn from_the_sentence_to_the_yes(server: Arc<Server>, open: Arc<Open>) {
    let mut author = Person::signs_in(AUTHOR, open.address).await;
    let mut others = Vec::new();
    for id in OTHERS {
        others.push(Person::signs_in(id, open.address).await);
    }
    for who in others.iter_mut().chain([&mut author]) {
        is_the_normal_app(&who.opens_the_app().await);
    }
    assert_eq!(not_on_the_main_app(&server), "");
    let before = everything(&server);

    let page = sends_the_wish(&mut author, &mut others).await;
    assert_eq!(asked(&server), ["wish-check-2", "wish-code-3"]);

    let trial = author.follows(&page, "Try it").await;
    assert_eq!(trial.heading(), "You are trying a new version");
    let inside = author.looks_into(&trial).await;
    has_the_wish(&mut author, &inside).await;
    let tried = the_wish(&open).await;
    let build = tried.build.clone().unwrap();
    assert_eq!(
        not_on_the_main_app(&server),
        format!("{AUTHOR} main {}", tried.id)
    );
    // Only the trial runs what passed the test.
    assert_eq!(apps_with(&server, &build).await, 1, "{:?}", build.files);
    for who in others.iter_mut().chain([&mut author]) {
        is_the_normal_app(&who.opens_the_app().await);
    }

    let tried_in = forks(&open, &tried).await;
    assert_eq!(tried_in.len(), 1, "{tried_in:?}");

    let question = author.follows(&trial, "Yes, keep it").await;
    assert_eq!(question.heading(), "Keep this version?");
    let done = author.presses(&question, "Keep it", None).await;
    assert_eq!(done.heading(), "This is your app now", "{}", done.text());

    let ours = author.follows(&done, "Open my app").await;
    assert_eq!(ours.texts(".whose"), [format!("Your version: {WISH}")]);
    let inside = author.looks_into(&ours).await;
    has_the_wish(&mut author, &inside).await;
    for who in &mut others {
        is_the_normal_app(&who.opens_the_app().await);
    }
    let accepted = the_wish(&open).await;
    let state = WishState::Accepted;
    assert_eq!(accepted, VersionRecord { state, ..tried });
    let rows = not_on_the_main_app(&server);
    assert_eq!(rows, format!("{AUTHOR} {} -", accepted.id));

    is_cleared(&server, &open, &before, &accepted, &tried_in[0].1).await;
    // They still have it after all of that.
    let inside = author.opens_the_app().await;
    has_the_wish(&mut author, &inside).await;
}

/// The forks of this version that its author has, the oldest first.
async fn forks(open: &Open, wish: &VersionRecord) -> Vec<(Epoch, MachineRecord)> {
    let mut forks = Vec::new();
    for one in open.ledger.machines_there().await.unwrap() {
        if let Purpose::App(Serves::Private {
            version,
            person,
            epoch,
        }) = &one.purpose
            && one.world == World::Live
            && (version, person) == (&wish.id, &wish.author)
        {
            forks.push((*epoch, one));
        }
    }
    forks.sort_by_key(|(epoch, _)| *epoch);
    forks
}

/// Of all that the wish needed, only this is left: the clean point of the version, the fork that its author uses,
/// and `trial`, the one fork in which they tried it. The yes doesn't end that one: nobody can reach it any more, and
/// it is idle for too short a time here (`the_fork_of_a_trial_goes_although_its_person_uses_their_version`).
async fn is_cleared(
    server: &Server,
    open: &Open,
    before: &BTreeSet<String>,
    wish: &VersionRecord,
    trial: &MachineRecord,
) {
    let since = Instant::now();
    loop {
        let mut wanted = before.clone();
        wanted.insert(wish.build.as_ref().unwrap().clean_point.to_string());
        let forks = forks(open, wish).await;
        for (_, one) in &forks {
            let its = [
                one.id.to_string(),
                one.disk.to_string(),
                one.network.to_string(),
            ];
            wanted.extend(its);
        }
        let is_two =
            matches!(&forks[..], [(old, tried), (now, _)] if tried.id == trial.id && old < now);
        let there = everything(server);
        let operations = open.ledger.open_operations().await.unwrap();
        let databases = server.virtax.databases.lock().unwrap().len();
        if there == wanted && is_two && operations.is_empty() && databases == 1 {
            println!(
                "{:>6} ms  the builder has left nothing",
                since.elapsed().as_millis()
            );
            break;
        }
        assert!(
            since.elapsed() < CLEARED,
            "left over: {:?}, gone: {:?}, databases: {databases}, open: {operations:?}, its forks: {forks:?}",
            there.difference(&wanted).collect::<Vec<_>>(),
            wanted.difference(&there).collect::<Vec<_>>(),
        );
        sleep(Duration::from_secs(1)).await;
    }
    let Way::Claude { scratch, .. } = &server.real().ai.as_ref().unwrap().way else {
        panic!("the profile has another way to an AI")
    };
    assert_eq!(
        fs::read_dir(scratch).unwrap().count(),
        0,
        "a folder of a question is left"
    );
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs the images of whole-wish.sh"]
async fn a_sentence_becomes_an_app_of_ones_own_through_the_live_wiring() {
    let _ = log(LevelFilter::INFO, std::io::stderr).try_init();
    let server = Arc::new(Server::new().await);
    let (platform, streams) = (server.virtax.clone(), server.virtax.clone());
    let database = live::first_database(server.real(), LiveSchool::Test, platform, streams).await;
    let database = database.unwrap();
    let open = Arc::new(server.opens().await);
    // In a task of its own, so that a failure can still be explained.
    let path = from_the_sentence_to_the_yes(server.clone(), open.clone());
    let went = tokio::spawn(path).await;
    let open = Arc::try_unwrap(open).ok().unwrap();
    open.stops().await;
    if let Err(failed) = went {
        for line in asked(&server) {
            println!("the stored answers were asked: {line}");
        }
        server.says_why(&database).await;
        std::panic::resume_unwind(failed.into_panic());
    }
}
