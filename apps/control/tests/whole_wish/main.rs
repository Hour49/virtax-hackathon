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
mod many_people;
mod person;
mod second_app;
mod second_update;
mod stage;
#[path = "../whole_update/virtax.rs"]
mod virtax;
#[allow(dead_code)]
#[path = "../release_checks/wire.rs"]
mod wire;
mod wire_tests;

use control::shell::log::log;
use control::shell::settings::Way;
use person::{Page, Person};
use stage::{Open, Server};
use std::collections::BTreeSet;
use std::fs;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tokio::time::sleep;
use tracing_subscriber::filter::LevelFilter;
use tracing_subscriber::util::SubscriberInitExt;
use yours_core::ids::Epoch;
use yours_core::machine::{MachineRecord, Purpose};
use yours_core::serves::{Serves, World};
use yours_core::time::{TextTime, Time};
use yours_core::version::{Build, VersionRecord, WishState};

/// Wish 3 of `evidence/ten-wishes`, and who asked for it.
const WISH: &str = "Show me one page with everything for this week.";
const AUTHOR: &str = "parent-1";
/// A parent too, and a pupil. Neither asks for anything.
const OTHERS: [&str; 2] = ["parent-2", "pupil-3"];
/// Only the wish has these.
const LINK: &str = "This week";
const HEADINGS: [&str; 2] = ["Due this week", "Messages this week"];
/// A teacher of the author's child, and the child.
const TEACHER: &str = "teacher-1";
const CHILD: &str = "Ana Mără";
/// Of the author's other child, from 18 December 2026. Their week is over for good.
const OLD_TASK: &str = "Count the garden birds";
const OLD_MESSAGE: &str = "There is no task due this week.";
/// What the stored answers cost: the test and the code, and then what the AI decided.
const STORED: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../evidence/ten-wishes/run/wish-03/result.json"
);
const DECIDED: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../evidence/ten-wishes/cards/run/wish-03-product/result.json"
);
/// The run that asked if the sentences of these tests are okay (spec 11).
const OKAY: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../evidence/wish-okay/results/2026-12-28-163605.json"
);
/// The pages of a wish that somebody still works on.
const NOT_YET: [&str; 2] = ["Your wish is in line", "We are working on your wish"];
const READY: &str = "Your wish is ready to try";
const LONGEST: Duration = Duration::from_secs(300);
/// The regular work comes every minute, and the last of it needs a second round.
const CLEARED: Duration = Duration::from_secs(200);

fn is_the_normal_app(page: &Page) {
    assert_eq!(page.status, 200, "{}", page.text());
    assert!(page.heading().starts_with("Hello, "), "{}", page.text());
    assert!(!page.has_link(LINK), "{}", page.text());
}

/// The last minute of this week, as a person types it. The school runs on the real clock, and its weeks begin on
/// Monday at 00:00 UTC. If the next one is near, this waits for it, or the week could change before somebody looks.
async fn end_of_the_week() -> String {
    const DAY: u64 = 24 * 60 * 60;
    loop {
        let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
        // The first day of 1970 was a Thursday.
        let day = now.as_secs() / DAY;
        let monday = Duration::from_secs((day - (day + 3) % 7 + 7) * DAY);
        let left = monday - now;
        if left > Duration::from_secs(120) {
            let last_minute = Time::from_seconds(monday.as_secs() - 60).unwrap();
            let text = String::from(TextTime(last_minute));
            return text[.."2026-12-27T23:59".len()].to_owned();
        }
        sleep(left).await;
    }
}

/// A task for the class of the child and a message to the child, both of this week. The teacher has the normal app.
async fn writes(teacher: &mut Person, now: &str) -> (String, String) {
    let deadline = end_of_the_week().await;
    let (task, message) = (
        format!("Draw a snowflake {now}"),
        format!("Bring warm gloves {now}"),
    );
    let home = teacher.opens_the_app().await;
    is_the_normal_app(&home);
    let form = teacher.follows(&home, "New assignment").await;
    let typed = [
        ("class", "7a"),
        ("title", &*task),
        ("instructions", "With six arms."),
        ("deadline", &*deadline),
    ];
    let all = teacher.presses(&form, "Set assignment", &typed).await;
    assert_eq!(all.heading(), "Assignments", "{}", all.text());
    let form = teacher.follows(&home, "Messages").await;
    let typed = [("to", CHILD), ("about_pupil", CHILD), ("text", &*message)];
    let all = teacher.presses(&form, "Send message", &typed).await;
    assert!(all.texts("li p").contains(&message), "{}", all.text());
    (task, message)
}

/// The page of the wish shows what the teacher writes at this moment, `now`, and nothing of an earlier week.
async fn has_the_wish(who: &mut Person, home: &Page, teacher: &mut Person, now: &str) {
    assert!(home.heading().starts_with("Hello, "), "{}", home.text());
    let (task, message) = writes(teacher, now).await;
    let week = who.follows(home, LINK).await;
    assert_eq!((week.status, week.heading().as_str()), (200, LINK));
    assert_eq!(week.texts("h2"), HEADINGS);
    let of_this_week = [(task, OLD_TASK), (message, OLD_MESSAGE)];
    let elsewhere = ["Assignments", "Messages"];
    for ((title, (new, old)), menu) in HEADINGS.iter().zip(of_this_week).zip(elsewhere) {
        let there = week.section(title);
        assert!(there.contains(&new), "{new:?} is missing: {there}");
        assert!(!there.contains(old), "{old:?} is of another week: {there}");
        // They can see it, so the page of the wish has left it out.
        let all = who.follows(home, menu).await;
        assert!(all.text().contains(old), "{old:?} is gone: {}", all.text());
    }
}

/// What the stand-in of `claude` was asked, one line for each question.
fn asked(server: &Server) -> Vec<String> {
    let Way::Claude { config, .. } = &server.real().ai.as_ref().unwrap().way else {
        panic!("the profile has another way to an AI")
    };
    let said = fs::read_to_string(config.join("asked")).unwrap_or_default();
    said.lines().map(str::to_owned).collect()
}

/// What each question to the AI has cost, in the ledger of its adapter.
fn costs(server: &Server) -> Vec<u64> {
    let file = server
        .real()
        .ai
        .as_ref()
        .unwrap()
        .folder
        .join("spent.jsonl");
    let lines = fs::read_to_string(file).unwrap();
    let lines = lines.lines().map(serde_json::from_str::<serde_json::Value>);
    lines
        .filter_map(|line| line.unwrap()["cost"].as_u64())
        .collect()
}

fn stored(file: &str) -> serde_json::Value {
    serde_json::from_slice(&fs::read(file).unwrap()).unwrap()
}

fn stored_prices() -> Vec<u64> {
    let (okay, built, decided) = (stored(OKAY), stored(STORED), stored(DECIDED));
    let mut sentences = okay["answers"].as_array().unwrap().iter();
    let okay = sentences.find(|one| one["words"] == WISH).unwrap();
    // The list prices in micro-dollars for a token.
    let tokens = |what: &str| okay["tries"][0][what].as_u64().unwrap();
    let okay = 4 * tokens("input_tokens") + 20 * tokens("output_tokens");
    let others = [&built["questions"], &decided["question"]]
        .into_iter()
        .flat_map(|questions| questions.as_array().unwrap())
        .map(|one| one["list_price_micro_dollars"].as_u64().unwrap());
    [okay].into_iter().chain(others).collect()
}

/// What the AI said that it decided about this very code.
fn stored_cards() -> Vec<String> {
    let decided = stored(DECIDED);
    let cards = decided["cards"].as_array().unwrap().iter();
    cards
        .map(|card| card["says"].as_str().unwrap().to_owned())
        .collect()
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

/// Until nobody works on it any more. The others stay on the normal app all the time.
async fn sends_the_wish(author: &mut Person, words: &str, others: &mut [Person]) -> Page {
    let ours = author.opens_ours().await;
    // The bar calls it that for whoever has no wish yet.
    let wishes = author.follows(&ours, "Make a wish").await;
    assert_eq!(wishes.heading(), "Make a wish");
    let mut page = author
        .presses(&wishes, "Send my wish", &[("words", words)])
        .await;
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
    let mut teacher = Person::signs_in(TEACHER, open.address).await;
    let mut others = Vec::new();
    for id in OTHERS {
        others.push(Person::signs_in(id, open.address).await);
    }
    for who in others.iter_mut().chain([&mut author]) {
        is_the_normal_app(&who.opens_the_app().await);
    }
    assert_eq!(not_on_the_main_app(&server), "");
    let before = everything(&server);

    let page = sends_the_wish(&mut author, WISH, &mut others).await;
    assert_eq!(page.heading(), READY, "{}", page.text());
    let questions = ["wish-okay-1", "wish-check-2", "wish-code-3", "wish-cards-1"];
    assert_eq!(asked(&server), questions);
    assert_eq!(costs(&server), stored_prices());
    // Our check runner has played the steps of each one on this version, or it would not be there.
    let decided = page.texts("li > p > bdi");
    assert_eq!(decided, stored_cards(), "{}", page.text());
    // The owner's real checks have passed on it. Otherwise the page says so, also if nobody could run them.
    assert!(
        !page.text().contains("At the next update"),
        "{}",
        page.text()
    );

    let trial = author.follows(&page, "Try it").await;
    assert_eq!(trial.heading(), "You are trying a new version");
    let inside = author.looks_into(&trial).await;
    has_the_wish(&mut author, &inside, &mut teacher, "in the trial").await;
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
    let done = author.presses(&question, "Keep it", &[]).await;
    assert_eq!(done.heading(), "This is your app now", "{}", done.text());

    let ours = author.follows(&done, "Open my app").await;
    assert_eq!(ours.texts(".whose"), [format!("Your version: {WISH}")]);
    let inside = author.looks_into(&ours).await;
    has_the_wish(&mut author, &inside, &mut teacher, "after the yes").await;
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
    has_the_wish(&mut author, &inside, &mut teacher, "at the end").await;
}

/// The stored code, but its page has another link. Only the wish's own test can notice that.
async fn fails_its_own_test(server: Arc<Server>, open: Arc<Open>) {
    let mut author = Person::signs_in(AUTHOR, open.address).await;
    is_the_normal_app(&author.opens_the_app().await);
    let page = sends_the_wish(&mut author, WISH, &mut []).await;
    let all = asked(&server);
    let text = page.text();
    assert_eq!(
        page.heading(),
        "We didn't build this wish",
        "{text} {all:?}"
    );
    // The AI hears what its page did, and there is no stored answer to that.
    assert_eq!(all[..3], ["wish-okay-1", "wish-check-2", "wish-code-3"]);
    let again = "REFUSED wish-code-3: only the first try has an answer.";
    assert_eq!(all.len(), 5, "{all:?}");
    assert!(all[3..].iter().all(|one| one.starts_with(again)), "{all:?}");
    let happened = all[3].split_once("WHAT HAPPENED: ").unwrap().1;
    assert!(happened.contains("\"reason\":"), "{happened}");
    let wish = the_wish(&open).await;
    assert_eq!((wish.state, &wish.build), (WishState::NotBuilt, &None));
    assert_eq!(not_on_the_main_app(&server), "");
    is_the_normal_app(&author.opens_the_app().await);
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
    on_the_stage(from_the_sentence_to_the_yes).await;
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs the images of whole-wish.sh"]
async fn a_change_that_fails_the_wishs_own_test_is_never_ready_to_try() {
    on_the_stage(fails_its_own_test).await;
}

/// `whole-wish.sh package`: the same `control` with an app that isn't the class app (spec 10).
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs the images of whole-wish.sh"]
async fn the_second_app_runs_from_its_package_through_the_live_wiring() {
    on_the_stage(second_app::people_work_in_their_teams).await;
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs the images of whole-wish.sh"]
async fn a_sentence_becomes_an_app_of_ones_own_in_the_second_app() {
    on_the_stage(second_app::from_the_sentence_to_the_yes).await;
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs the images of whole-wish.sh"]
async fn a_change_of_the_second_app_that_fails_its_own_test_is_never_ready_to_try() {
    on_the_stage(second_app::fails_its_own_test).await;
}

/// `whole-wish.sh package-update`.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs the images of whole-wish.sh"]
async fn an_update_of_the_second_app_carries_a_wish_over_and_builds_another_one_again() {
    on_the_stage(second_update::builds_a_wish_again).await;
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs the images of whole-wish.sh"]
async fn an_update_of_the_second_app_keeps_an_old_version_that_nobody_could_build_again() {
    on_the_stage(second_update::keeps_an_old_version).await;
}

/// `whole-wish.sh many`.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs the images of whole-wish.sh"]
async fn sixty_people_in_many_versions_save_at_once() {
    on_the_stage(many_people::save_at_once).await;
}

async fn on_the_stage<F>(path: impl FnOnce(Arc<Server>, Arc<Open>) -> F)
where
    F: Future<Output = ()> + Send + 'static,
{
    let _ = log(LevelFilter::INFO, std::io::stderr).try_init();
    let server = Arc::new(Server::new().await);
    let database = server.makes_the_database().await.unwrap();
    let open = Arc::new(server.opens().await);
    // In a task of its own, so that a failure can still be explained.
    let went = tokio::spawn(path(server.clone(), open.clone())).await;
    let open = Arc::try_unwrap(open).ok().unwrap();
    open.stops().await;
    if let Err(failed) = went {
        for line in asked(&server) {
            println!("the stored answers were asked: {line}");
        }
        server.says_why(&database).await;
        std::panic::resume_unwind(failed.into_panic());
    }
    server.virtax.docker.stood_still();
}
