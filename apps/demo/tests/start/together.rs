//! Two people use the same version at the same moment. One container makes both pages, and it has one line for all its questions.

use crate::app::Who;
use crate::browser::Browser;
use crate::docker::StandIn;
use crate::has_asked;
use crate::program::{alive, settings};
use crate::wish::ready;
use demo::cast::{ANA, IONA, TOMA};

/// The line asks for the person whose page is open, so Iona's page has to wait for Toma's. With both open, hers would end first and
/// take the line with it, and his app would get nothing more in the middle of his page.
#[tokio::test]
async fn two_people_on_the_normal_app_both_get_all_their_data() {
    let (mut demo, public, shared) = ready(StandIn::default(), settings(alive())).await;
    let toma = Browser::sign_in(public, TOMA).await;
    let iona = Browser::sign_in(public, IONA).await;
    let ana = Browser::sign_in(public, ANA).await;
    let frame = toma.opens().await;
    shared.asked.lock().unwrap().clear();
    let his = toma.in_frame(&frame, "/slow");
    let hers = async {
        has_asked(&shared).await;
        iona.app_page("/").await
    };
    let goes_on = async {
        has_asked(&shared).await;
        // Ana has a version of her own. If Iona's page did not wait, it would be there long before the last one of these.
        for _ in 0..10 {
            ana.app_page("/").await;
        }
        shared.slow.notify_one();
    };
    let (his, hers, ()) = tokio::join!(his, hers, goes_on);
    assert!(his.contains("Hello, Toma Brin"), "{his}");
    assert!(hers.contains("Hello, Iona Mără"), "{hers}");
    // At the end of all this, his app has asked a second time.
    let mut refused = shared.asked.lock().unwrap().clone();
    refused.retain(|one| one.who == Who::Itself && one.status != Some(200));
    assert_eq!(refused, [], "an app asked for its own page");
    demo.stops().await.unwrap();
}
