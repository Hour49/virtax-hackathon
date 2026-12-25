//! Before the yes, a person reads that their version will probably not come along at the next update (spec 04, "What
//! the owner's checks say about it"). Here the program finds it out by itself.

use crate::reader::read;
use crate::stage::{BEN, play};
use crate::town::{NOTES, Town, is, link_of, with_check};
use serde_json::json;
use std::sync::Arc;
use yours_core::serves::AppVersion;

#[test]
fn a_person_reads_it_before_the_yes_and_can_say_yes_all_the_same() {
    play(async {
        // The wish puts this link on the first page, and the owner wants no such text there.
        let link = link_of(NOTES);
        let absent = json!({ "target": { "page": true }, "text": link });
        let steps = json!([{ "open": "/" }, { "expect_absent": absent }]);
        let releases = Arc::new(with_check(&steps));
        let town = Town::with(|ports| ports.releases = releases).await;
        let mut ben = town.signs_in(BEN).await;
        let page = ben.opens("/").await;
        ben.sends(&page, NOTES).await;
        town.builds().await;

        // The words themselves are in `words.rs`.
        for path in ["/", "/trial/yes"] {
            let text = read(&ben.opens(path).await.html);
            let has = |what: &str| text.lines().any(|line| line.contains(what));
            assert!(has("## At the next update"), "{path}:\n{text}");
            assert!(
                has(&format!("As a pupil, it finds \"{link}\"")),
                "{path}:\n{text}"
            );
        }

        let question = ben.opens("/trial/yes").await;
        is(&ben.presses(&question, "/trial/yes").await, "their own app");
        let wish = town.made().await.pop().unwrap().id;
        assert_eq!(town.row(BEN).await.version(), &AppVersion::Wish(wish));
    });
}

#[test]
fn a_version_that_passes_them_all_hears_nothing_of_it() {
    play(async {
        // The owner's check of the town looks for "Home", and this wish leaves it there.
        let town = Town::new().await;
        let mut ben = town.signs_in(BEN).await;
        let page = ben.opens("/").await;
        ben.sends(&page, NOTES).await;
        town.builds().await;

        for (path, heading) in [
            ("/", "Your wish is ready to try"),
            ("/trial/yes", "Keep this version?"),
        ] {
            let text = read(&ben.opens(path).await.html);
            assert!(text.contains(heading), "{path}:\n{text}");
            assert!(!text.contains("At the next update"), "{path}:\n{text}");
        }
    });
}
