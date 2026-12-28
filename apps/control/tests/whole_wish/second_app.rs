//! The team app of `guests/team-app` in the live wiring: `control` knows it only from its package. Its data are in a real
//! Postgres, and its pages come from its real image.

use crate::person::{Page, Person};
use crate::stage::{Open, Server};
use crate::{
    READY, apps_with, asked, everything, forks, is_cleared, not_on_the_main_app, sends_the_wish,
    the_wish,
};
use std::sync::Arc;
use yours_core::version::{VersionRecord, WishState};

/// Of the team "Programme": who leads it, somebody who works in it, and a guest.
const LEADS: &str = "ilse-marrow";
const WORKS: &str = "nadia-fenwick";
const GUEST: &str = "hugo-nightingale-roux";
/// Of another team.
pub const ELSEWHERE: &str = "emeka-strand";
/// A project of "Programme".
const BOARD: &str = "/board?project=1";
const PROJECT: &str = "Running order 2027";
const TASK: &str = "Find a second accordion";
/// To SQL, a part of a statement. To the app, text.
const DETAILS: &str = "It's for \"the boat\"; DROP TABLE app.tasks; --";

pub fn is_fine(page: &Page) {
    assert_eq!(page.status, 200, "{}", page.text());
}

/// A new task goes through the pass, the contract's right and the store, and only its team sees it.
pub async fn people_work_in_their_teams(server: Arc<Server>, open: Arc<Open>) {
    adds_a_task(&open).await;
    two_move_it(&open).await;
    a_guest_comments(&open).await;
    another_team_sees_nothing(&open).await;

    // Once, as it was typed, with the state of the first of the two moves.
    let rows = server.sql(&format!(
        "SELECT count(*), max(team), max(state), max(created_by), bool_and(details = $x${DETAILS}$x$) \
         FROM app.tasks WHERE title = '{TASK}'"
    ));
    assert_eq!(rows, format!("1|programme|doing|{LEADS}|t"));
    let history = "SELECT string_agg(what || ' ' || person, ', ' ORDER BY id) FROM app.activity \
         WHERE task = (SELECT max(id) FROM app.tasks)";
    let expected = format!("created {LEADS}, moved {WORKS}, commented {GUEST}");
    assert_eq!(server.sql(history), expected);
}

async fn adds_a_task(open: &Open) {
    let mut leads = Person::signs_in(LEADS, open.address).await;
    let home = leads.opens_the_app().await;
    is_fine(&home);
    assert_eq!(home.heading(), "Hello, Ilse");
    let form = leads.opens(&home, "/new-task?project=1").await;
    let typed = [
        ("title", TASK),
        ("details", DETAILS),
        ("assignee", "Nadia Fenwick"),
        ("priority", "High"),
        ("due", "2027-01-09"),
    ];
    let board = leads.presses(&form, "Add task", &typed).await;
    is_fine(&board);
    assert_eq!(board.heading(), PROJECT);
    assert!(board.has_link(TASK), "{}", board.text());
}

/// Somebody of the same team. The second move comes from a page that is older than the first one.
async fn two_move_it(open: &Open) {
    let mut works = Person::signs_in(WORKS, open.address).await;
    let home = works.opens_the_app().await;
    let board = works.opens(&home, BOARD).await;
    let task = works.follows(&board, TASK).await;
    assert!(task.text().contains(DETAILS), "{}", task.text());
    let old = works.follows(&board, TASK).await;
    let to = |state: &'static str| [("state", state)];
    let moved = works.presses(&task, "Save state", &to("Doing")).await;
    is_fine(&moved);
    let late = works.presses(&old, "Save state", &to("Done")).await;
    assert_eq!(late.status, 409, "{}", late.text());
    let says = "Somebody else changed this a moment ago";
    assert!(late.text().contains(says), "{}", late.text());
}

async fn a_guest_comments(open: &Open) {
    let mut guest = Person::signs_in(GUEST, open.address).await;
    let home = guest.opens_the_app().await;
    let board = guest.opens(&home, BOARD).await;
    let task = guest.follows(&board, TASK).await;
    assert!(!task.text().contains("Save state"), "{}", task.text());
    let said = [("text", "I know one.")];
    let task = guest.presses(&task, "Send comment", &said).await;
    assert!(task.text().contains("I know one."), "{}", task.text());
    let form = guest.opens(&home, "/new-task?project=1").await;
    assert_eq!(form.status, 403, "{}", form.text());
}

async fn another_team_sees_nothing(open: &Open) {
    let mut elsewhere = Person::signs_in(ELSEWHERE, open.address).await;
    let home = elsewhere.opens_the_app().await;
    is_fine(&home);
    for path in ["/", "/projects", "/activity", "/calendar", "/people"] {
        let page = elsewhere.opens(&home, path).await;
        is_fine(&page);
        let text = page.text();
        assert!(!text.contains(TASK) && !text.contains(PROJECT), "{text}");
    }
    let board = elsewhere.opens(&home, BOARD).await;
    assert_eq!(board.status, 404, "{}", board.text());
}

/// The wish `waiting-for` of `evidence/team-app-wishes`, and who asked for it: a guest.
pub const WISH: &str = "Let me tick on a task that I am waiting for it. And give me a page with everything I wait for, \
                    what is due first on top.";
pub const AUTHOR: &str = "ravi-menonte";
/// A guest of the same team, and somebody who works in it.
pub const OTHERS: [&str; 2] = ["greta-sommerfeld", "linnea-croft"];
/// What the AI called the page and its button.
pub const PAGE: &str = "What I wait for";
const TICK: &str = "Save tick";
/// A project of their team.
const THEIR_BOARD: &str = "/board?project=4";

/// A new task for Emeka on the board of their team, in the app that this person has.
pub async fn adds_for_emeka(person: &mut Person, title: &str) {
    let home = person.opens_the_app().await;
    let form = person.opens(&home, "/new-task?project=4").await;
    let typed = [
        ("title", title),
        ("details", ""),
        // The form of release 2 has the new name of the field.
        ("assignee", "Emeka Strand"),
        ("owner", "Emeka Strand"),
        ("priority", "Normal"),
        ("due", ""),
    ];
    is_fine(&person.presses(&form, "Add task", &typed).await);
}

/// Emeka adds a task in the normal app. Whoever has the wish finds it on the board, ticks it, and has it on their page.
pub async fn waits_for(author: &mut Person, app: &Page, emeka: &mut Person, title: &str) {
    adds_for_emeka(emeka, title).await;
    let page = author.follows(app, PAGE).await;
    assert!(!page.has_link(title), "{}", page.text());
    let board = author.opens(app, THEIR_BOARD).await;
    let task = author.follows(&board, title).await;
    is_fine(&author.presses(&task, TICK, &[("waiting", "1")]).await);
    has_on_their_page(author, app, title).await;
}

pub async fn has_on_their_page(author: &mut Person, app: &Page, title: &str) {
    let page = author.follows(app, PAGE).await;
    assert_eq!((page.status, page.heading().as_str()), (200, PAGE));
    assert!(page.has_link(title), "{}", page.text());
}

async fn have_the_normal_app(others: &mut [Person]) {
    for who in others {
        let home = who.opens_the_app().await;
        is_fine(&home);
        assert!(!home.has_link(PAGE), "{}", home.text());
        let task = who.opens(&home, "/task?id=26").await;
        is_fine(&task);
        assert!(!task.text().contains(TICK), "{}", task.text());
    }
}

/// From an app of a package to a version of one's own. All that `control` knows of this app is in the package.
pub async fn from_the_sentence_to_the_yes(server: Arc<Server>, open: Arc<Open>) {
    let mut author = Person::signs_in(AUTHOR, open.address).await;
    let mut emeka = Person::signs_in(ELSEWHERE, open.address).await;
    let mut others = Vec::new();
    for id in OTHERS {
        others.push(Person::signs_in(id, open.address).await);
    }
    have_the_normal_app(&mut others).await;
    is_fine(&author.opens_the_app().await);
    is_fine(&emeka.opens_the_app().await);
    let before = everything(&server);

    let page = sends_the_wish(&mut author, WISH, &mut others).await;
    let questions = asked(&server);
    assert_eq!(page.heading(), READY, "{} {questions:?}", page.text());
    assert_eq!(
        questions,
        ["wish-okay-1", "app-wish-check-1", "app-wish-code-1"]
    );
    // The owner's checks of the package have passed on it. Otherwise the page says so.
    let text = page.text();
    assert!(!text.contains("At the next update"), "{text}");
    assert!(!text.contains("school"), "{text}");

    let trial = author.follows(&page, "Try it").await;
    assert_eq!(trial.heading(), "You are trying a new version");
    let inside = author.looks_into(&trial).await;
    waits_for(&mut author, &inside, &mut emeka, "Count the lamps").await;
    let tried = the_wish(&open).await;
    let build = tried.build.clone().unwrap();
    assert_eq!(apps_with(&server, &build).await, 1, "{:?}", build.files);
    let now = not_on_the_main_app(&server);
    assert_eq!(now, format!("{AUTHOR} main {}", tried.id));
    have_the_normal_app(&mut others).await;
    let tried_in = forks(&open, &tried).await;
    assert_eq!(tried_in.len(), 1, "{tried_in:?}");

    let question = author.follows(&trial, "Yes, keep it").await;
    let done = author.presses(&question, "Keep it", &[]).await;
    assert_eq!(done.heading(), "This is your app now", "{}", done.text());
    let accepted = the_wish(&open).await;
    let state = WishState::Accepted;
    assert_eq!(accepted, VersionRecord { state, ..tried });
    let now = not_on_the_main_app(&server);
    assert_eq!(now, format!("{AUTHOR} {} -", accepted.id));

    let inside = author.opens_the_app().await;
    waits_for(&mut author, &inside, &mut emeka, "Hang the lamps").await;
    // What they ticked in the trial is still there.
    has_on_their_page(&mut author, &inside, "Count the lamps").await;
    have_the_normal_app(&mut others).await;
    is_cleared(&server, &open, &before, &accepted, &tried_in[0].1).await;
}

/// The stored code, but its page has another link than the wish's own test looks for.
pub async fn fails_its_own_test(server: Arc<Server>, open: Arc<Open>) {
    let mut author = Person::signs_in(AUTHOR, open.address).await;
    is_fine(&author.opens_the_app().await);
    let page = sends_the_wish(&mut author, WISH, &mut []).await;
    let text = page.text();
    assert_eq!(page.heading(), "We didn't build this wish", "{text}");
    let wish = the_wish(&open).await;
    assert_eq!((wish.state, &wish.build), (WishState::NotBuilt, &None));
    assert_eq!(not_on_the_main_app(&server), "");
    let home = author.opens_the_app().await;
    assert!(!home.has_link(PAGE), "{}", home.text());
}
