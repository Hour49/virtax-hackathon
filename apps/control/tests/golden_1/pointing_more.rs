//! What the tests of vx-widget in `pointing` leave open (spec 12, part 2b).

use crate::BEN;
use crate::app::SECRET;
use crate::place::{panel, town};
use crate::widget::said;

/// The copy has a page of theirs in it, and its cookie is one of its own. Red when it is off: the next one at this browser reads it.
#[tokio::test(start_paused = true)]
async fn a_sign_out_closes_the_copy() {
    let town = town().await;
    let mut ben = town.signs_in(BEN).await;
    let (ours, inside) = ben.opens_the_app().await;
    let write = panel(&mut ben, &inside, "").await;
    let point = ben.browser.follows(&write, "Show us the place").await;
    let code = said(&point, "data-code").unwrap();
    let second = ours
        .html
        .split_once("data-point=\"")
        .and_then(|(_, rest)| rest.split('"').next())
        .unwrap();
    let enter = format!("{second}/_enter?code={code}");
    let copy = ben.browser.opens(&enter).await;
    assert!(copy.text().contains(SECRET[0]), "{}", copy.text());

    ben.browser.presses(&ours, "Sign out", &[]).await;
    for path in ["/", "/place/0"] {
        let page = ben.browser.opens(&format!("{second}{path}")).await;
        assert!(page.status >= 400, "{path}: {}", page.status);
        assert!(!page.text().contains(SECRET[0]), "{path}: {}", page.text());
    }
}
