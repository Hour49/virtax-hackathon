//! The same update from the owner's side: they begin it on their page, and watch it on the map. Everything
//! between the browser and the run is the real program. What each page shows has tests of its own in
//! `manage_updates/` and `manage_map/`.

use crate::owner::to_read;
use crate::shell::status;
use crate::town::{ANA, BEN, NOT_REACHED, OWNER, Town, VISITOR, ZOE, between};
use std::collections::BTreeSet;
use std::time::Duration;
use tokio::time::sleep;
use yours_core::ports::ledger::Ledger;
use yours_core::ports::live::{AccessChange, LiveStore};
use yours_core::serves::World;
use yours_core::sharing::{NamedWish, Open, OwnersNo, SharedWish};
use yours_testkit::build::{person, school_time, version, wish};

const MAP: &str = "/map";
const TREE: &str = "/map/tree";
const UPDATES: &str = "/updates";
const BEGIN: &str = "/updates/begin";
const FINE: &str = "/updates/fine";
const NOT_FINE: &str = "/updates/not-fine";
/// Only an update that waits for the owner has this button.
const GO_ON: &str = "action=\"/updates/go-on\"";
/// One button for all wishes that nobody has seen with live data.
const HAVE_READ: &str = "/updates/have-read";
/// The tree of the new release.
const NEXT: &str = "data-map=\"next\"";
const IS_LIVE: &str = "The new release is live";

async fn page(town: &Town, path: &str) -> String {
    let page = town.manage(OWNER, path).await;
    assert_eq!(status(&page), "200", "{path}: {page}");
    page
}

/// The field that the form of this button has on the owner's page.
fn field_of(page: &str, action: &str) -> String {
    let form = between(page, &format!("action=\"{action}\">"), "</form>");
    between(form, "value=\"", "\"").to_owned()
}

/// An answer without the two things that are new in each: the number of its style, and the date.
fn same_each_time(answer: &str) -> String {
    let nonce = between(answer, "'nonce-", "'");
    let lines = answer.lines().filter(|line| !line.starts_with("date: "));
    lines.collect::<Vec<_>>().join("\n").replace(nonce, "")
}

#[tokio::test(start_paused = true)]
async fn the_owner_gets_both_pages_and_the_way_to_them() {
    let town = Town::with_the_owners_pages().await;
    let first = page(&town, "/").await;
    for path in [MAP, UPDATES] {
        assert!(first.contains(&format!("<a href=\"{path}\">")), "{first}");
    }
    let map = page(&town, MAP).await;
    assert!(map.contains("release-1") && !map.contains(NEXT), "{map}");
    assert!(map.contains(&format!("<a href=\"{TREE}\">")), "{map}");
    assert!(page(&town, TREE).await.contains("release-1"));
    let updates = page(&town, UPDATES).await;
    assert!(updates.contains("No update is going on"), "{updates}");
}

/// Nobody can tell from an answer that there is such a page, and nothing begins.
#[tokio::test(start_paused = true)]
async fn for_a_pupil_there_are_no_such_pages() {
    let town = Town::with_the_owners_pages().await;
    let first = town.manage(ANA, "/").await;
    assert_eq!(status(&first), "200", "{first}");
    let nothing = same_each_time(&town.manage(ANA, "/no-such-page").await);
    assert_eq!(status(&nothing), "404", "{nothing}");
    for path in [MAP, TREE, UPDATES] {
        assert!(!first.contains(path), "{first}");
        let answer = town.manage(ANA, path).await;
        assert_eq!(same_each_time(&answer), nothing, "{path}");
    }
    let field = field_of(&page(&town, UPDATES).await, BEGIN);
    let body = format!("_form_id={field}&release=release-2");
    let answer = town.sends(ANA, BEGIN, &body).await;
    assert_eq!(same_each_time(&answer), nothing);
    assert_eq!(town.ledger.updates().await, Ok(vec![]));
}

#[tokio::test(start_paused = true)]
async fn an_update_that_the_owner_begins_on_the_page_is_seen_on_the_map_until_it_is_over() {
    let town = Town::with_the_owners_pages().await;
    let field = field_of(&page(&town, UPDATES).await, BEGIN);
    let body = format!("_form_id={field}&release=release-2");
    let begun = town.sends(OWNER, BEGIN, &body).await;
    assert_eq!(status(&begun), "303", "{begun}");

    let mut results = BTreeSet::new();
    let mut looks = 0;
    let end = loop {
        looks += 1;
        assert!(looks < 100_000, "it never ended: {results:?}");
        let map = page(&town, MAP).await;
        if let Some((_, next)) = map.split_once(NEXT) {
            let marks = next.split("data-result=\"").skip(1);
            results.extend(marks.filter_map(|mark| Some(mark.split_once('"')?.0.to_owned())));
        }
        let updates = page(&town, UPDATES).await;
        if updates.contains("No update is going on") {
            break updates;
        }
        sleep(Duration::from_millis(1)).await;
    };
    let over = "The update from release-1 to release-2 is over. The new release is live.";
    assert!(end.contains(over), "{end}");
    // Ana's and Ben's wish came along, and Zoe's did not.
    for result in ["tested", "passed", "failed"] {
        assert!(results.contains(result), "{result}: {results:?}");
    }
    let map = page(&town, MAP).await;
    assert!(
        map.contains("release-2 is live") && !map.contains(NEXT),
        "{map}"
    );
    // The numbers are from the live database. Zoe got the normal app.
    let tree = page(&town, TREE).await;
    assert_eq!(tree.matches("1 person uses it.").count(), 2, "{tree}");
    assert_eq!(tree.matches("Nobody uses it now.").count(), 1, "{tree}");
    assert!(!tree.contains("We don't know how many"), "{tree}");
    for name in [ANA, BEN, ZOE, VISITOR] {
        assert!(town.sees(name).await.contains("new app"), "{name}");
    }
}

/// `VISITOR` has joined Ana's wish, and the owner has taken it back.
async fn a_joined_wish_is_taken_back(town: &Town) {
    let row = town
        .ledger
        .version(&version("steps"))
        .await
        .unwrap()
        .unwrap();
    let no = OwnersNo {
        by: person(OWNER),
        at: school_time(),
    };
    let shared = SharedWish {
        family: row.family.clone(),
        wishes: vec![NamedWish {
            version: row.id.clone(),
            family: row.family.clone(),
            build: row.build.unwrap().hash,
            author: row.author,
        }],
        joined: [person(VISITOR)].into(),
        factory: None,
        open: Some(Open {
            offered: Some(school_time()),
            approved: None,
            taken_back: Some(no),
        }),
    };
    town.ledger.add_shared_wish(&shared).await.unwrap();
    let (visitor, uses) = (person(VISITOR), AccessChange::MoveTo(wish("steps")));
    let moved = town
        .live
        .change_access(&World::Live, &visitor, &uses, school_time());
    moved.await.unwrap();
}

/// The owner begins the update on their page and waits. Gives how each wish came through it, as the tree says it.
async fn ways_through_an_update(town: &Town) -> Vec<String> {
    let field = field_of(&page(town, UPDATES).await, BEGIN);
    let body = format!("_form_id={field}&release=release-2");
    assert_eq!(status(&town.sends(OWNER, BEGIN, &body).await), "303");
    for _ in 0..100_000 {
        if page(town, UPDATES).await.contains(IS_LIVE) {
            let tree = page(town, TREE).await;
            let ways = tree.split("data-way=\"").skip(1);
            return ways.map(|way| between(way, "", "\"").to_owned()).collect();
        }
        sleep(Duration::from_millis(1)).await;
    }
    panic!("it never ended");
}

/// Somebody whose change was taken back has no part in the update. **Red if they count:** the tree says that Ana's change stayed
/// behind, because nobody looked for the records of the other person. And that one hears of a version that could not come along.
#[tokio::test(start_paused = true)]
async fn whoever_lost_a_change_by_the_owners_no_is_no_part_of_its_story() {
    let as_always = Town::with_the_owners_pages().await;
    let expected = ways_through_an_update(&as_always).await;
    assert!(!expected.is_empty());

    let town = Town::with_the_owners_pages().await;
    a_joined_wish_is_taken_back(&town).await;
    let before = town.page(VISITOR).await;
    assert!(!before.contains("the wish steps works"), "{before}");
    assert_eq!(ways_through_an_update(&town).await, expected);

    let around = town.frame_of(VISITOR).await;
    assert!(!around.contains(crate::LEFT_BEHIND), "{around}");
    assert!(!around.contains(crate::CAME_ALONG), "{around}");
    assert!(town.frame_of(ANA).await.contains(crate::CAME_ALONG));
    assert!(town.sees(ANA).await.contains("the wish steps works"));
}

fn look(wish: &str) -> String {
    format!("/updates/look?version={wish}")
}

/// Presses a button on the page of this question, as it was when it was opened.
async fn answers(town: &Town, page: &str, button: &str, wish: &str) -> String {
    let body = format!("_form_id={}&version={wish}", field_of(page, button));
    town.sends(OWNER, button, &body).await
}

/// The owner has the page of both questions open, each in a tab.
async fn asked_twice() -> (Town, [String; 2]) {
    let town = Town::where_new_pages_look_different().await;
    let field = field_of(&page(&town, UPDATES).await, BEGIN);
    let body = format!("_form_id={field}&release=release-2");
    assert_eq!(status(&town.sends(OWNER, BEGIN, &body).await), "303");
    works_until(&town, |updates| updates.contains(GO_ON)).await;
    let updates = page(&town, UPDATES).await;
    for wish in ["steps", "notes"] {
        assert!(updates.contains(&look(wish)), "{wish}: {updates}");
    }
    let tabs = [
        page(&town, &look("steps")).await,
        page(&town, &look("notes")).await,
    ];
    (town, tabs)
}

/// How often the page of the update was opened until then.
async fn works_until(town: &Town, is_so: impl Fn(&str) -> bool) -> usize {
    for looks in 0..100_000 {
        if is_so(&page(town, UPDATES).await) {
            return looks;
        }
        sleep(Duration::from_millis(1)).await;
    }
    panic!("it never came")
}

/// Presses "It is fine" on this page until the yes is taken. While a piece of work runs, it can be put
/// off: the owner is told so, and the same button works a moment later.
async fn says_yes(town: &Town, page: &str, wish: &str) {
    let mut said = Vec::new();
    while said.last().is_none_or(|last| last != "303") {
        let answer = answers(town, page, FINE, wish).await;
        said.push(status(&answer).to_owned());
        assert!(
            ["303", "409"].contains(&status(&answer)),
            "{said:?}: {answer}"
        );
        assert!(said.len() < 1_000, "it is put off for ever");
        sleep(Duration::from_millis(1)).await;
    }
}

/// Run 9 on virtax, 24 December 2026: after the first yes, the page of the second question was a 404.
#[tokio::test(start_paused = true)]
async fn after_one_answer_the_page_of_the_other_question_is_still_there() {
    let (town, [steps, _]) = asked_twice().await;
    assert_eq!(status(&answers(&town, &steps, FINE, "steps").await), "303");
    let updates = page(&town, UPDATES).await;
    assert!(!updates.contains(GO_ON), "the run has looked again already");
    let other = page(&town, &look("notes")).await;
    says_yes(&town, &other, "notes").await;
    works_until(&town, |updates| updates.contains("The new release is live")).await;
    for name in [ANA, BEN] {
        assert!(town.sees(name).await.contains("the wish"), "{name}");
    }
}

/// It never was a wrong form.
#[tokio::test(start_paused = true)]
async fn after_one_answer_the_other_open_page_can_still_be_answered() {
    let (town, [steps, notes]) = asked_twice().await;
    assert_eq!(status(&answers(&town, &steps, FINE, "steps").await), "303");
    let updates = page(&town, UPDATES).await;
    assert!(!updates.contains(GO_ON), "the run has looked again already");
    says_yes(&town, &notes, "notes").await;
}

/// A new try takes minutes, and the owner can look at the other question meanwhile.
#[tokio::test(start_paused = true)]
async fn while_a_wish_is_built_again_the_page_of_the_other_question_is_there() {
    let (town, [steps, _]) = asked_twice().await;
    let answer = answers(&town, &steps, NOT_FINE, "steps").await;
    assert_eq!(status(&answer), "303", "{answer}");
    let mut meanwhile = 0;
    loop {
        // `page` wants a 200.
        let other = page(&town, &look("notes")).await;
        assert!(other.contains(&format!("action=\"{FINE}\">")), "{other}");
        if page(&town, UPDATES).await.contains(GO_ON) {
            break;
        }
        meanwhile += 1;
        assert!(meanwhile < 100_000, "it never asked again");
        sleep(Duration::from_millis(1)).await;
    }
    assert!(meanwhile > 0, "nobody looked while it was built");
}

/// Every test of these wishes has passed. The owner reads once, on the page of the update, which wishes nobody has seen
/// with live data and where each of them ended. Before that, nobody gets them.
#[tokio::test(start_paused = true)]
async fn a_wish_that_nobody_saw_with_live_data_goes_live_only_after_the_owner_has_read_it() {
    let town = Town::where_the_live_school_lacks_a_task().await;
    let field = field_of(&page(&town, UPDATES).await, BEGIN);
    let body = format!("_form_id={field}&release=release-2");
    assert_eq!(status(&town.sends(OWNER, BEGIN, &body).await), "303");
    let stops = |updates: &str| updates.contains(GO_ON) || updates.contains(IS_LIVE);
    works_until(&town, stops).await;
    let updates = page(&town, UPDATES).await;
    assert!(!updates.contains(IS_LIVE), "nobody has read it: {updates}");

    let button = format!("action=\"{HAVE_READ}\"");
    assert_eq!(updates.matches(&button).count(), 1, "{updates}");
    // Before the button, or somebody presses it without having seen the list.
    let (list, _) = updates.split_once(&button).unwrap();
    assert_eq!(list.matches(NOT_REACHED).count(), 2, "{list}");
    // The owner of the live run finds the same on this page, and nothing on one without a list.
    let read = to_read(&updates).unwrap();
    let mut wishes: Vec<_> = read.iter().map(|(wish, _)| wish.as_str()).collect();
    wishes.sort_unstable();
    assert_eq!(wishes, ["notes", "steps"]);
    assert!(read.iter().all(|(_, step)| step == NOT_REACHED), "{read:?}");
    // There are no two pages to compare, and no page looks different.
    assert!(!updates.contains(&look("")), "{updates}");
    assert!(!updates.contains("looks different"), "{updates}");
    for name in [ANA, BEN] {
        assert!(town.sees(name).await.contains("old app"), "{name}");
    }

    has_read(&town, &updates).await;
    works_until(&town, |updates| updates.contains(IS_LIVE)).await;
    // They were asked about no page, so it was no yes to pages that could not be shown.
    let updates = page(&town, UPDATES).await;
    let said = "the owner has read what nobody saw.";
    assert_eq!(updates.matches(said).count(), 2, "{updates}");
    assert!(!updates.contains("The owner said yes"), "{updates}");
    assert_eq!(to_read(&updates), Ok(vec![]));
    for name in [ANA, BEN] {
        assert!(town.sees(name).await.contains("the wish"), "{name}");
    }
}

/// Presses "I have read this" on this page, as `says_yes` does. It sends every field of the form, as a browser does,
/// because the page has to say which list it showed.
async fn has_read(town: &Town, page: &str) {
    let form = between(page, &format!("action=\"{HAVE_READ}\">"), "</form>");
    let fields = form.split("<input ").skip(1).map(|input| {
        let of = |what| in_a_form(between(input, &format!("{what}=\""), "\""));
        format!("{}={}", of("name"), of("value"))
    });
    let body = fields.collect::<Vec<_>>().join("&");
    let mut said = Vec::new();
    while said.last().is_none_or(|last| last != "303") {
        let answer = town.sends(OWNER, HAVE_READ, &body).await;
        said.push(status(&answer).to_owned());
        assert!(["303", "409"].contains(&status(&answer)), "{answer}");
        assert!(said.len() < 1_000, "it is put off for ever");
        sleep(Duration::from_millis(1)).await;
    }
}

fn in_a_form(text: &str) -> String {
    text.bytes().map(|byte| format!("%{byte:02X}")).collect()
}

/// The owner has the page open while Ana's wish is built again. The button counts for the list that they saw, or her
/// wish would go live and nobody has read about it.
#[tokio::test(start_paused = true)]
async fn the_button_of_an_old_page_does_not_count_for_a_wish_that_joined_the_list_later() {
    let town = Town::where_a_wish_joins_the_list_later().await;
    let field = field_of(&page(&town, UPDATES).await, BEGIN);
    let body = format!("_form_id={field}&release=release-2");
    assert_eq!(status(&town.sends(OWNER, BEGIN, &body).await), "303");
    works_until(&town, |updates| updates.contains(GO_ON)).await;
    let old_page = page(&town, UPDATES).await;
    let count = |page: &str| page.matches(NOT_REACHED).count();
    assert_eq!(count(&old_page), 1, "only Ben's: {old_page}");

    let question = page(&town, &look("steps")).await;
    let answer = answers(&town, &question, NOT_FINE, "steps").await;
    assert_eq!(status(&answer), "303", "{answer}");
    works_until(&town, |updates| count(updates) == 2).await;

    has_read(&town, &old_page).await;
    works_until(&town, |updates| updates.contains(GO_ON)).await;
    let new_page = page(&town, UPDATES).await;
    assert!(!new_page.contains(IS_LIVE), "{new_page}");
    assert_eq!(count(&new_page), 1, "Ana's is still to be read: {new_page}");
    assert!(town.sees(ANA).await.contains("old app"));

    has_read(&town, &new_page).await;
    works_until(&town, |updates| updates.contains(IS_LIVE)).await;
    for name in [ANA, BEN] {
        assert!(town.sees(name).await.contains("the wish"), "{name}");
    }
}
