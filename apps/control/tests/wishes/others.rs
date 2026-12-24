//! For somebody else, a wish is not there: not on a page, and not for a form that they made up themselves.

use crate::browser::{MANAGE, all};
use crate::stage::{BEN, play};
use crate::town::{STEPS, Town, is};
use control::frame::FORM_ID;
use control::manage::wishes::words::VERSION;

const DEEDS: [(&str, &str); 3] = [("/trial/yes", "yes"), ("/trial/no", "no"), ("/use", "use")];

#[test]
fn their_wishes_are_not_there() {
    play(async {
        let town = Town::new().await;
        let mut ben = town.signs_in(BEN).await;
        let page = ben.opens("/").await;
        ben.sends(&page, STEPS).await;
        town.builds().await;
        let wish = town.made().await[0].id.to_string();
        let before = town.rows().await;

        let mut teacher = town.signs_in("teacher-1").await;
        let mut shown = Vec::new();
        for path in ["/", "/?app", &format!("/?again={wish}"), "/?again=nobodys"] {
            let page = teacher.opens(path).await;
            is(&page, "no wish, a teacher");
            let text = page.text();
            assert!(
                !page.html.contains(STEPS) && !page.html.contains(&wish),
                "{path}"
            );
            shown.push(text);
        }
        // Whoever asks for it learns nothing, not even that there is one.
        shown.dedup();
        assert_eq!(shown.len(), 1, "{shown:#?}");
        for question in ["/trial/yes", "/trial/no"] {
            is(&teacher.opens(question).await, "no wish, a teacher");
        }

        // The field follows from their own session, so they can make one for every deed.
        let session = teacher.browser.session(MANAGE).await.unwrap();
        for (action, deed) in DEEDS {
            let mut answers = Vec::new();
            for id in [wish.as_str(), "nobodys"] {
                let field = town
                    .ours
                    .frame
                    .deed_field(&session, &format!("{deed} {id}"));
                let form = all(&field, "input", "value").remove(0);
                let fields = [(FORM_ID, form.as_str()), (VERSION, id)];
                let request = teacher.browser.post(MANAGE, action, &fields);
                let page = teacher.browser.send(request).await;
                assert_eq!(page.status, 404, "{deed} {id}");
                answers.push(page.text());
            }
            assert_eq!(answers[0], answers[1], "{deed}");
            assert_eq!(town.rows().await, before, "{deed}");
        }

        // The same form works for the one whose wish it is.
        let session = ben.browser.session(MANAGE).await.unwrap();
        let field = town.ours.frame.deed_field(&session, &format!("yes {wish}"));
        let form = all(&field, "input", "value").remove(0);
        let fields = [(FORM_ID, form.as_str()), (VERSION, wish.as_str())];
        let request = ben.browser.post(MANAGE, "/trial/yes", &fields);
        is(&ben.browser.send(request).await, "their own app");
    });
}
