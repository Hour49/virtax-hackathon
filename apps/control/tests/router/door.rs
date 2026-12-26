//! What everybody hears who has no key to an address, or one that doesn't fit.

use crate::stage::{ANA, BEN, Stage, enter, play};
use control::router::{OurPage, Show};
use http::HeaderMap;

/// Some of these pages are open, and others never were. Nobody may learn from the answer which.
#[test]
fn the_door_says_the_same_to_everybody_and_for_every_address() {
    play(async {
        let mut stage = Stage::new().await;
        let view = stage.view(ANA, Show::Current).await.unwrap();
        let tab = stage.enter(view.clone()).await;
        let ben = stage.opens(BEN, Show::Current).await;
        let changed = |change: &dyn Fn(&mut HeaderMap)| {
            let mut request = tab.page("/steps");
            change(request.headers_mut());
            request
        };
        let requests = [
            // Ana has it open, and these are not hers.
            changed(&|headers| drop(headers.remove("cookie"))),
            changed(&|headers| drop(headers.insert("cookie", ben.cookie.parse().unwrap()))),
            // Its code has let her in already.
            enter(&view),
            // There never was one.
            changed(&|headers| drop(headers.insert("host", "0123.yours.test".parse().unwrap()))),
        ];
        let mut answers = vec![];
        for request in requests {
            answers.push(stage.ask(request).await);
        }
        // It was open until our program started again.
        stage.restart().await;
        answers.push(stage.ask(tab.page("/steps")).await);
        for answer in &answers {
            assert_eq!(stage.ours(answer), OurPage::NotOpen);
            assert_eq!(answer.status(), answers[0].status());
            assert_eq!(answer.headers(), answers[0].headers());
        }
        assert!(stage.watch.leases().is_empty());
    });
}
