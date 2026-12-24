//! Nobody else can press a button of ours (X9): no page of another address, no app in a frame, and nobody
//! with the field of another session or of another button. `evidence/attacks/offline/pages.rs` plays it once
//! more with real sockets.

use crate::elsewhere::FROM_ELSEWHERE;
use crate::stage::{BEN, play};
use crate::town::{CLOCK, Person, STEPS, Town, fields, is};
use control::frame::FORM_ID;
use control::manage::wishes::words::WORDS;

type Fields = Vec<(String, String)>;

/// Ben said yes to `STEPS` and uses it.
pub async fn kept() -> (Town, Person) {
    let town = Town::new().await;
    let mut ben = town.signs_in(BEN).await;
    let page = ben.opens("/").await;
    ben.sends(&page, STEPS).await;
    town.builds().await;
    let yes = ben.opens("/trial/yes").await;
    is(&ben.presses(&yes, "/trial/yes").await, "their own app");
    (town, ben)
}

/// And now they try `CLOCK` on top of it.
async fn tries_another() -> (Town, Person) {
    let (town, mut ben) = kept().await;
    let page = ben.opens("/").await;
    ben.sends(&page, CLOCK).await;
    town.builds().await;
    is(&ben.opens("/").await, "ready");
    (town, ben)
}

/// The buttons that change something: what they are, where they go, and what the browser sends.
async fn buttons(ben: &mut Person, tries: bool) -> Vec<(&'static str, &'static str, Fields)> {
    let first = ben.opens("/").await;
    if !tries {
        let main = fields(&first, "/use", Some("main"));
        return vec![("use", "/use", main)];
    }
    let yes = ben.opens("/trial/yes").await;
    let no = ben.opens("/trial/no").await;
    let ends = ben.chooses(&first, "main").await;
    is(&ends, "another app ends the wish");
    vec![
        ("yes", "/trial/yes", fields(&yes, "/trial/yes", None)),
        ("no", "/trial/no", fields(&no, "/trial/no", None)),
        ("use and end", "/use", fields(&ends, "/use", None)),
    ]
}

async fn stand(tries: bool) -> (Town, Person) {
    if tries {
        tries_another().await
    } else {
        kept().await
    }
}

/// The field is right, as if somebody had read it.
#[test]
fn no_other_page_can_press_them() {
    play(async {
        for tries in [false, true] {
            let (town, mut ben) = stand(tries).await;
            let before = town.rows().await;
            for (button, action, fields) in buttons(&mut ben, tries).await {
                for (way, change) in FROM_ELSEWHERE {
                    let mut request = ben.form(action, &fields);
                    change(&mut request);
                    let page = ben.browser.send(request).await;
                    assert_eq!(page.status, 403, "{button}, {way}");
                    assert_eq!(town.rows().await, before, "{button}, {way}");
                }
            }
        }
    });
}

/// The origin is right, as if a page of ours could be made to send something.
#[test]
fn nobody_can_press_them_without_the_field_of_this_session_and_this_button() {
    play(async {
        for tries in [false, true] {
            let (town, mut ben) = stand(tries).await;
            let mut again = town.signs_in(BEN).await;
            let before = town.rows().await;
            let ours = buttons(&mut ben, tries).await;
            let elsewhere = buttons(&mut again, tries).await;
            let deed = |fields: &Fields| fields.iter().find(|(name, _)| name == FORM_ID).cloned();
            for (number, (button, action, fields)) in ours.iter().enumerate() {
                let right = deed(fields).unwrap();
                let mut others: Vec<_> = ours.iter().map(|(_, _, fields)| fields).collect();
                others.remove(number);
                others.push(&elsewhere[number].2);
                let mut wrong: Vec<Fields> =
                    vec![vec![], vec![(FORM_ID.to_owned(), String::new())]];
                for other in others {
                    let other = deed(other).unwrap();
                    wrong.push(vec![other.clone()]);
                    wrong.push(vec![other, right.clone()]);
                }
                for deeds in wrong {
                    let mut sent = fields.clone();
                    sent.retain(|(name, _)| name != FORM_ID);
                    sent.splice(0..0, deeds.clone());
                    let page = ben.browser.send(ben.form(action, &sent)).await;
                    assert_eq!(page.status, 403, "{button}: {deeds:?}");
                    assert_eq!(town.rows().await, before, "{button}: {deeds:?}");
                }
            }
        }
    });
}

/// Or the two tests above would pass for another reason.
#[test]
fn each_of_them_works_when_they_press_it_themselves() {
    play(async {
        for (tries, number) in [(false, 0), (true, 0), (true, 1), (true, 2)] {
            let (town, mut ben) = stand(tries).await;
            let before = town.rows().await;
            let (button, action, fields) = buttons(&mut ben, tries).await.remove(number);
            let page = ben.browser.send(ben.form(action, &fields)).await;
            assert_eq!(page.status, 200, "{button}");
            assert_ne!(town.rows().await, before, "{button}");
        }
    });
}

/// A wish costs money, and its words go to an AI in their name.
#[test]
fn nobody_else_can_send_a_wish() {
    play(async {
        let town = Town::new().await;
        let mut ben = town.signs_in(BEN).await;
        let page = ben.opens("/").await;
        for (way, change) in FROM_ELSEWHERE {
            let mut request = ben.wish(&page, STEPS);
            change(&mut request);
            assert_eq!(ben.browser.send(request).await.status, 403, "{way}");
        }
        let mut other = town.signs_in("teacher-1").await;
        let theirs = other.opens("/").await;
        // The whole form of somebody else, and only their field.
        let mut mixed = fields(&page, "/wish", None);
        for (field, of_theirs) in mixed.iter_mut().zip(fields(&theirs, "/wish", None)) {
            if field.0 == FORM_ID {
                *field = of_theirs;
            } else if field.0 == WORDS {
                STEPS.clone_into(&mut field.1);
            }
        }
        for request in [ben.wish(&theirs, STEPS), ben.form("/wish", &mixed)] {
            let page = ben.browser.send(request).await;
            is(&page, "a form from another session");
        }
        assert_eq!(town.made().await, []);
    });
}
