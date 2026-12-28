//! Golden path 2 on the team app: its owner begins release 2, whose contract calls the `assignee` of a task `owner`.
//! One wish still works there and comes along. Another one reads the old name. With the stored answer of the AI to that it
//! is built again. Without one its person stays on the old version, which goes on in contract 1 on the new tables.
//! `whole-wish.sh package-update` starts both.

use crate::person::{Page, Person};
use crate::second_app::{
    AUTHOR, ELSEWHERE, OTHERS, PAGE, WISH, adds_for_emeka, has_on_their_page, is_fine, waits_for,
};
use crate::stage::{Open, Server};
use crate::{READY, asked, not_on_the_main_app, sends_the_wish};
use control::updates::Standing;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::time::sleep;
use yours_core::ids::VersionId;
use yours_testkit::build::release;
use yours_updates::run::How;

/// The wish `busy-people` of `evidence/team-app-wishes`, by an admin of the same team.
const COUNTS: &str = "On the People page, show me next to each person how many open tasks they have and how many of \
                      those are late, like \"3 open, 1 late\". Whoever has the most open tasks comes first, and people \
                      with the same number go by name.";
const ADMIN: &str = "gustav-brandt-olsen";
/// Only release 2 has this page.
const NEW_PAGE: &str = "This week";
const LONGEST: Duration = Duration::from_secs(900);
/// One person may make 50 tasks a day, and some come before and after.
const MOST_SAVES: usize = 40;

/// What becomes of `COUNTS`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ends {
    BuiltAgain,
    OnTheOldVersion,
}

/// All tasks as contract 1 calls their fields. `whose`: the name of the column now.
fn tasks(server: &Server, whose: &str) -> String {
    server.sql(&format!(
        "SELECT string_agg(concat_ws('|', id, team, project, title, details, state, priority, coalesce(\"{whose}\", '-'), \
         coalesce(due, '-'), created_by, created_at), E'\\n' ORDER BY id) FROM app.tasks"
    ))
}

async fn makes_it_theirs(person: &mut Person, words: &str) {
    is_fine(&person.opens_the_app().await);
    let page = sends_the_wish(person, words, &mut []).await;
    assert_eq!(page.heading(), READY, "{}", page.text());
    let trial = person.follows(&page, "Try it").await;
    let question = person.follows(&trial, "Yes, keep it").await;
    let done = person.presses(&question, "Keep it", &[]).await;
    assert_eq!(done.heading(), "This is your app now", "{}", done.text());
}

/// The version that each of the two has, by the words of the wish.
async fn version_of(open: &Open, person: &str) -> VersionId {
    let rows = open.ledger.versions().await.unwrap();
    let mut theirs = rows.into_iter().filter(|row| row.author.as_str() == person);
    theirs.next().unwrap().id
}

/// "3 open, 1 late" beside this name on the page People.
async fn count_of(admin: &mut Person, app: &Page, name: &str) -> u32 {
    let page = admin.follows(app, "People").await;
    is_fine(&page);
    let text = page.text();
    let after = text.split_once(name).unwrap_or_else(|| panic!("{text}")).1;
    let open = after
        .split_once(" open, ")
        .unwrap_or_else(|| panic!("{text}"))
        .0;
    open.rsplit(' ').next().unwrap().parse().unwrap()
}

/// Until the update is over. Emeka adds a task now and then, and each one that the app took has to be there at the end.
async fn goes_on(open: &Open, emeka: &mut Person) -> Vec<String> {
    let (since, mut last, mut saved) = (Instant::now(), None, Vec::new());
    loop {
        let standing = open.update.as_ref().unwrap().standing();
        if last.as_ref() != Some(&standing) {
            println!("{:>6} ms  {standing:?}", since.elapsed().as_millis());
        }
        match &standing {
            Standing::Over { how, .. } => {
                assert_eq!(*how, How::Switched);
                return saved;
            }
            Standing::WaitsForOwner { questions } => panic!("nobody has to look: {questions:?}"),
            Standing::Nothing | Standing::Works | Standing::TriesAgain { .. } => {}
        }
        assert!(since.elapsed() < LONGEST, "not over in time: {standing:?}");
        last = Some(standing);
        if saved.len() < MOST_SAVES {
            let title = format!("Lamp {} of the update", saved.len());
            adds_for_emeka(emeka, &title).await;
            saved.push(title);
        }
        sleep(Duration::from_secs(2)).await;
    }
}

/// Also on the old version, which asks in contract 1, on tables that have contract 2 now.
async fn the_numbers_go_on(
    server: &Server,
    admin: &mut Person,
    other: &mut Person,
    (ends, many): (Ends, u32),
) {
    let theirs = admin.opens_the_app().await;
    let is_new = theirs.has_link(NEW_PAGE);
    assert_eq!(is_new, ends == Ends::BuiltAgain, "{}", theirs.text());
    assert_eq!(count_of(admin, &theirs, "Emeka Strand").await, many);
    // Both contracts are about the same rows: what an old version saves is there for everybody.
    adds_for_emeka(admin, "Take the lamps down").await;
    let whose = server.sql("SELECT owner FROM app.tasks WHERE title = 'Take the lamps down'");
    assert_eq!(whose, ELSEWHERE);
    let home = other.opens_the_app().await;
    let board = other.opens(&home, "/board?project=4").await;
    assert!(board.has_link("Take the lamps down"), "{}", board.text());
    assert_eq!(count_of(admin, &theirs, "Emeka Strand").await, many + 1);
}

/// What the ledger says about each wish, for whoever reads a red run.
async fn says_what_became_of_them(open: &Open) {
    for row in open.ledger.updates().await.unwrap() {
        println!("the update: {:?}, {:?}", row.state, row.why_stopped);
        for (wish, tested) in &row.versions {
            println!("{wish}: {}", serde_json::to_string(tested).unwrap());
        }
    }
}

pub async fn builds_a_wish_again(server: Arc<Server>, open: Arc<Open>) {
    carries_a_wish_over(&server, &open, Ends::BuiltAgain).await;
}

pub async fn keeps_an_old_version(server: Arc<Server>, open: Arc<Open>) {
    carries_a_wish_over(&server, &open, Ends::OnTheOldVersion).await;
}

async fn carries_a_wish_over(server: &Server, open: &Open, ends: Ends) {
    let mut author = Person::signs_in(AUTHOR, open.address).await;
    let mut admin = Person::signs_in(ADMIN, open.address).await;
    let mut emeka = Person::signs_in(ELSEWHERE, open.address).await;
    let mut other = Person::signs_in(OTHERS[1], open.address).await;
    makes_it_theirs(&mut author, WISH).await;
    makes_it_theirs(&mut admin, COUNTS).await;
    let (ticks, counts) = (
        version_of(open, AUTHOR).await,
        version_of(open, ADMIN).await,
    );

    let theirs = author.opens_the_app().await;
    waits_for(&mut author, &theirs, &mut emeka, "Count the lamps").await;
    let theirs = admin.opens_the_app().await;
    let before = count_of(&mut admin, &theirs, "Emeka Strand").await;
    for who in [&mut author, &mut admin, &mut emeka, &mut other] {
        let home = who.opens_the_app().await;
        is_fine(&home);
        assert!(!home.has_link(NEW_PAGE), "{}", home.text());
    }
    let rows = tasks(server, "assignee");

    let update = open.update.as_ref().unwrap();
    update.begin(&release("release-2")).await.unwrap();
    let saved = goes_on(open, &mut emeka).await;
    says_what_became_of_them(open).await;
    println!("{} tasks were added while it ran", saved.len());
    println!("the stored answers were asked: {:?}", asked(server));

    // Every row from before is as it was, and every save of these minutes is there once.
    assert_eq!(server.sql("SELECT release FROM release"), "release-2");
    let now = tasks(server, "owner");
    let new = now
        .strip_prefix(&rows)
        .unwrap_or_else(|| panic!("{rows}\n\nand now\n\n{now}"));
    let titles: Vec<_> = new
        .lines()
        .filter_map(|row| row.split('|').nth(3))
        .collect();
    assert_eq!(titles, saved);

    // Whoever asked for nothing has release 2.
    for who in [&mut emeka, &mut other] {
        let home = who.opens_the_app().await;
        is_fine(&who.follows(&home, NEW_PAGE).await);
        assert!(!home.has_link(PAGE), "{}", home.text());
    }
    // The tick came along, on release 2, with what was ticked before.
    let theirs = author.opens_the_app().await;
    is_fine(&author.follows(&theirs, NEW_PAGE).await);
    has_on_their_page(&mut author, &theirs, "Count the lamps").await;
    waits_for(&mut author, &theirs, &mut emeka, "Hang the lamps").await;
    let added = u32::try_from(saved.len()).unwrap() + 1;
    the_numbers_go_on(server, &mut admin, &mut other, (ends, before + added)).await;

    let versions = not_on_the_main_app(server);
    let mut versions = versions
        .lines()
        .map(|row| row.split(' ').collect::<Vec<_>>());
    let its = versions.next().unwrap();
    assert_eq!((its[0], its[2]), (ADMIN, "-"));
    let is_old = its[1] == counts.as_str();
    assert_eq!(is_old, ends == Ends::OnTheOldVersion, "{its:?}");
    let its = versions.next().unwrap();
    assert!(its[0] == AUTHOR && its[1] != ticks.as_str(), "{its:?}");
    assert_eq!(versions.next(), None);
}
