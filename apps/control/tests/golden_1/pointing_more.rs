//! What the tests of vx-widget in `pointing` leave open (spec 12, part 2b).

use crate::app::SECRET;
use crate::browser::Page;
use crate::place::{panel, town};
use crate::town::Person;
use crate::widget::said;
use crate::{BEN, ZOE};

/// They point in one more tab. Gives our page there and the address of its second frame, with the copy open in it.
async fn points(who: &mut Person) -> (Page, String) {
    let (ours, inside) = who.opens_the_app().await;
    let write = panel(who, &inside, "").await;
    let point = who.browser.follows(&write, "Show us the place").await;
    let code = said(&point, "data-code").unwrap();
    let second = ours.html.split_once("data-point=\"");
    let second = second.and_then(|(_, rest)| rest.split('"').next());
    let second = second.unwrap().to_owned();
    let enter = format!("{second}/_enter?code={code}");
    let copy = who.browser.opens(&enter).await;
    assert!(copy.text().contains(SECRET[0]), "{}", copy.text());
    (ours, second)
}

async fn is_open(who: &mut Person, second: &str) -> bool {
    let page = who.browser.opens(&format!("{second}/")).await;
    assert_eq!(page.status == 200, page.text().contains(SECRET[0]));
    page.status == 200
}

/// Red when it is off: whoever has 32 pages open has 32 copies in our memory.
#[tokio::test(start_paused = true)]
async fn one_person_has_one_copy() {
    let town = town().await;
    let (mut ben, mut zoe) = (town.signs_in(BEN).await, town.signs_in(ZOE).await);
    let (_, zoes) = points(&mut zoe).await;
    let (_, first) = points(&mut ben).await;
    assert!(is_open(&mut ben, &first).await);
    let (_, second) = points(&mut ben).await;
    assert!(!is_open(&mut ben, &first).await);
    assert!(is_open(&mut ben, &second).await);
    // Those of other people stay.
    assert!(is_open(&mut zoe, &zoes).await);
}

/// The copy has a page of theirs in it, and its cookie is one of its own. Red when it is off: the next one at this browser reads it.
#[tokio::test(start_paused = true)]
async fn a_sign_out_closes_the_copy() {
    let town = town().await;
    let mut ben = town.signs_in(BEN).await;
    let (ours, second) = points(&mut ben).await;
    ben.browser.presses(&ours, "Sign out", &[]).await;
    for path in ["/", "/place/0"] {
        let page = ben.browser.opens(&format!("{second}{path}")).await;
        assert!(page.status >= 400, "{path}: {}", page.status);
        assert!(!page.text().contains(SECRET[0]), "{path}: {}", page.text());
    }
}
