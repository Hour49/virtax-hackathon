//! What visitors of a public demo do without meaning any harm. There are no passwords, so everybody can be everybody.

use crate::town::Town;
use crate::{BEN, ZOE, is_the_normal_app};

/// 1. A visitor is Ben, and has the app open in a tab.
/// 2. In a second tab of the same browser they sign out and choose Zoe, to see what somebody else sees. A browser has one
///    session, so Ben's is over.
/// 3. They go back to the first tab and click. They did open that page here, and nobody attacks anything.
#[tokio::test(start_paused = true)]
async fn whoever_chose_another_person_in_a_second_tab_hears_that_in_the_first() {
    let town = Town::new().await;
    let mut visitor = town.signs_in(BEN).await;
    let (second_tab, _) = visitor.opens_the_app().await;
    let sign_in = visitor.browser.presses(&second_tab, "Sign out", &[]).await;
    let second_tab = visitor.browser.presses(&sign_in, ZOE, &[]).await;
    is_the_normal_app(&visitor.browser.looks_into(&second_tab).await);

    let first_tab = format!("http://{}/", visitor.inside.host);
    let page = visitor.browser.opens(&first_tab).await;
    let said = page.text();
    assert!(
        !said.contains("did not come from a page that you opened here"),
        "{said}"
    );
}
