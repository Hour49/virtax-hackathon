//! For somebody else, a wish is not there: not on a page, and not for a form that they made up themselves.

use crate::browser::{MANAGE, all};
use crate::stage::{BEN, play};
use crate::town::{CLOCK, Person, STEPS, Town, is};
use control::frame::FORM_ID;
use control::manage::wishes::words::VERSION;
use http::Request;

const DEEDS: [(&str, &str); 3] = [("/trial/yes", "yes"), ("/trial/no", "no"), ("/use", "use")];

/// Ben tries `STEPS`, and a teacher comes to our pages. The text is the ID of Ben's wish.
async fn a_teacher_comes() -> (Town, Person, Person, String) {
    let town = Town::new().await;
    let mut ben = town.signs_in(BEN).await;
    let page = ben.opens("/").await;
    ben.sends(&page, STEPS).await;
    town.builds().await;
    let wish = town.made().await[0].id.to_string();
    let teacher = town.signs_in("teacher-1").await;
    (town, ben, teacher, wish)
}

#[test]
fn their_wishes_are_not_there() {
    play(async {
        let (_town, _ben, mut teacher, wish) = a_teacher_comes().await;
        let mut shown = Vec::new();
        for path in ["/", "/?app", &format!("/?again={wish}"), "/?again=nobodys"] {
            let page = teacher.opens(path).await;
            is(&page, "no wish, a teacher");
            assert!(!page.html.contains(STEPS), "{path}");
            assert!(!page.html.contains(&wish), "{path}");
            shown.push(page.text());
        }
        // Whoever asks for it learns nothing, not even that there is one.
        shown.dedup();
        assert_eq!(shown.len(), 1, "{shown:#?}");
        for question in ["/trial/yes", "/trial/no"] {
            is(&teacher.opens(question).await, "no wish, a teacher");
        }
    });
}

/// The form for this deed, as somebody makes it up. Its field follows from their own session.
async fn made_up(
    town: &Town,
    who: &Person,
    (action, deed): (&str, &str),
    id: &str,
) -> Request<Vec<u8>> {
    let session = who.browser.session(MANAGE).await.unwrap();
    let frame = &town.ours.frame;
    let field = frame.deed_field(&session, &format!("{deed} {id}"));
    let form = all(&field, "input", "value").remove(0);
    let fields = [(FORM_ID, form.as_str()), (VERSION, id)];
    who.browser.post(MANAGE, action, &fields)
}

/// The answer is the same as for a wish that is nobody's, also while they have an open wish of their own.
#[test]
fn a_form_that_they_made_up_finds_nothing() {
    play(async {
        let (town, mut ben, mut teacher, wish) = a_teacher_comes().await;
        for has_open_wish in [false, true] {
            if has_open_wish {
                let page = teacher.opens("/").await;
                teacher.sends(&page, CLOCK).await;
            }
            let before = town.rows().await;
            for deed in DEEDS {
                let mut answers = Vec::new();
                for id in [wish.as_str(), "nobodys"] {
                    let request = made_up(&town, &teacher, deed, id).await;
                    let page = teacher.browser.send(request).await;
                    assert!(has_open_wish || page.status == 404, "{deed:?} {id}");
                    answers.push((page.status, page.text()));
                }
                assert_eq!(answers[0], answers[1], "{deed:?}");
                assert_eq!(town.rows().await, before, "{deed:?}");
            }
        }
        // The same form works for the one whose wish it is.
        let request = made_up(&town, &ben, DEEDS[0], &wish).await;
        is(&ben.browser.send(request).await, "their own app");
    });
}
