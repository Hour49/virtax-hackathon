//! The same update from the owner's side: they begin it on their page, and watch it on the map. Everything
//! between the browser and the run is the real program. What each page shows has tests of its own in
//! `manage_updates/` and `manage_map/`.

use crate::shell::status;
use crate::town::{ANA, BEN, OWNER, Town, VISITOR, ZOE, between};
use std::collections::BTreeSet;
use std::time::Duration;
use tokio::time::sleep;
use yours_core::ports::ledger::Ledger;

const MAP: &str = "/map";
const TREE: &str = "/map/tree";
const UPDATES: &str = "/updates";
const BEGIN: &str = "/updates/begin";
/// The tree of the new release.
const NEXT: &str = "data-map=\"next\"";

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
