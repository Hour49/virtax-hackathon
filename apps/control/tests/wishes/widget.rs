//! The widget's answers on `app` and `try` (spec 12): what stands in the panel, and who may press what is in it.

use crate::browser::{APP, MANAGE, NASTY, Shown, TRY, assert_harmless, assert_ours, header};
use crate::buttons::kept;
use crate::stage::{BEN, play};
use crate::town::{CLOCK, LINES, Person, SCRIPTS, STEPS, Town, fields, in_view, typed};
use control::frame::FORM_ID;
use control::manage::wishes::words::{NUMBER, WORDS};
use http::{HeaderValue, Request, Response};
use yours_core::serves::AppVersion;
use yours_core::version::WishState;
use yours_testkit::live::{LiveCall, LiveFault};

const WISH: &str = "/wish";
const YES: &str = "/trial/yes";
const NO: &str = "/trial/no";
const USE: &str = "/use";

/// The whole program answers, also on `app` and `try`.
async fn answer(town: &Town, request: Request<Vec<u8>>) -> Response<Vec<u8>> {
    let host = request.headers()["host"].to_str().unwrap().to_owned();
    let site = town.program(|program| match host.as_str() {
        APP => program.sites.app.clone(),
        TRY => program.sites.trial.clone(),
        _ => program.sites.manage.clone(),
    });
    site.answer(request).await
}

/// Our script shows what comes and follows nothing.
async fn sends(town: &Town, request: Request<Vec<u8>>) -> Shown {
    let host = request.headers()["host"].to_str().unwrap().to_owned();
    let path = request.uri().to_string();
    let answer = answer(town, request).await;
    assert_ours(&answer);
    Shown {
        status: answer.status().as_u16(),
        host,
        path,
        policy: header(&answer, "content-security-policy"),
        html: String::from_utf8(answer.into_body()).unwrap(),
    }
}

async fn looks(town: &Town, who: &Person, host: &str, path: &str) -> Shown {
    // Our script asks from a page, and each look here is one in a new tab.
    let view = town.opens_a_tab(who, host).await;
    let path = match view.filter(|_| path.starts_with(WISH)) {
        Some(view) => in_view(path, &view),
        None => path.to_owned(),
    };
    sends(town, who.browser.get(host, &path)).await
}

type Fields = Vec<(String, String)>;

/// What the browser sends for the form of this piece, with these values in it.
fn form(page: &Shown, action: &str, change: &[(&str, &str)]) -> Fields {
    let mut fields = fields(page, action, None);
    for (name, value) in change {
        match fields.iter_mut().find(|(known, _)| known == name) {
            Some(field) => (*value).clone_into(&mut field.1),
            None => fields.push(((*name).to_owned(), (*value).to_owned())),
        }
    }
    fields
}

fn post(who: &Person, host: &str, action: &str, fields: &Fields) -> Request<Vec<u8>> {
    let fields = fields.iter();
    let fields: Vec<_> = fields.map(|(a, b)| (a.as_str(), b.as_str())).collect();
    who.browser.post(host, action, &fields)
}

/// The state, the words on the closed button, and whether the script asks again.
#[track_caller]
fn says(page: &Shown) -> (String, String, bool) {
    let of = |name| page.all("section.wish", name);
    let at = format!("{}{} ({})", page.host, page.path, page.status);
    assert_eq!(of("data-state").len(), 1, "no piece of the widget at {at}");
    let asks_again = !of("data-again")[0].is_empty();
    (
        of("data-state").remove(0),
        of("data-button").remove(0),
        asks_again,
    )
}

#[track_caller]
fn is(page: &Shown, state: &str) {
    assert_eq!(says(page).0, state, "{}", page.text());
}

/// Ben sends this wish in the panel, and it is built.
async fn wishes(town: &Town, ben: &Person, words: &str) {
    let page = looks(town, ben, APP, WISH).await;
    let sent = form(&page, WISH, &[(WORDS, words)]);
    let page = sends(town, post(ben, APP, WISH, &sent)).await;
    is(&page, "line");
    town.builds().await;
}

/// And tries it.
async fn tries(words: &str) -> (Town, Person) {
    let town = Town::new().await;
    let ben = town.signs_in(BEN).await;
    wishes(&town, &ben, words).await;
    (town, ben)
}

#[test]
fn each_state_has_its_words_on_the_button() {
    play(async {
        let town = Town::new().await;
        let ben = town.signs_in(BEN).await;
        let expect = |page: &Shown, state: &str, button: &str, again: bool| {
            let expected = (state.to_owned(), button.to_owned(), again);
            assert_eq!(says(page), expected, "{}", page.text());
        };
        let page = looks(&town, &ben, APP, WISH).await;
        expect(&page, "write", "Make a wish", false);
        let hears = "An AI service on the internet gets your words, exactly as you type them, and builds the change.";
        assert!(page.text().contains(hears), "{}", page.text());

        let sent = form(&page, WISH, &[(WORDS, SCRIPTS)]);
        let page = sends(&town, post(&ben, APP, WISH, &sent)).await;
        expect(&page, "line", "Building", true);
        assert_eq!(town.made().await[0].words.as_str(), SCRIPTS);
        town.builds().await;
        let page = looks(&town, &ben, APP, WISH).await;
        expect(&page, "no", "Make a wish", false);
        // They say it another way, and don't type it twice.
        assert_eq!(typed(&page), SCRIPTS);

        let sent = form(&page, WISH, &[(WORDS, STEPS)]);
        sends(&town, post(&ben, APP, WISH, &sent)).await;
        town.builds().await;
        let page = looks(&town, &ben, APP, WISH).await;
        expect(&page, "ready", "Ready: try it", false);
        assert!(page.all("a", "href").contains(&format!("https://{TRY}/")));
        let page = looks(&town, &ben, TRY, WISH).await;
        expect(&page, "trying", "Keep it?", false);
        let page = sends(&town, post(&ben, TRY, YES, &form(&page, YES, &[]))).await;
        expect(&page, "kept", "Make a wish", false);
        let page = looks(&town, &ben, APP, WISH).await;
        expect(&page, "mine", "Make a wish", false);
        // The script asks often. No machine may wake or stay awake for that.
        assert!(town.stage().watch.leases().is_empty());
    });
}

/// The strip has little room, so it says how much the AI decided, and the sentences come after "More".
#[test]
fn what_the_ai_decided_is_there_before_the_yes() {
    play(async {
        let (town, ben) = tries(LINES).await;
        let page = looks(&town, &ben, TRY, WISH).await;
        is(&page, "trying");
        for decided in crate::town::DECIDED {
            assert!(page.text().contains(decided), "{}", page.text());
        }
        // "Not like this" has the sentence in the field already.
        let links = page.all("a", "href");
        let is_of_the_card =
            |link: &String| link.starts_with("/wish?") && link.ends_with("&no&card=2");
        assert!(links.iter().any(is_of_the_card), "{links:?}");
        let page = looks(&town, &ben, TRY, "/wish?no&card=2").await;
        is(&page, "why");
        assert_eq!(typed(&page), crate::town::DECIDED[1]);
    });
}

#[test]
fn looking_changes_nothing() {
    play(async {
        let (town, ben) = tries(STEPS).await;
        let before = town.rows().await;
        is(&looks(&town, &ben, TRY, WISH).await, "trying");
        for host in [APP, TRY] {
            for path in [WISH, "/wish?no", "/wish?again=steps", YES, NO, USE] {
                looks(&town, &ben, host, path).await;
                assert_eq!(town.rows().await, before, "{host}{path}");
            }
        }
    });
}

/// Before the trial ends, everything about the new wish is looked at.
#[test]
fn a_no_that_cant_become_a_wish_changes_nothing_and_keeps_the_text() {
    play(async {
        let (town, ben) = tries(STEPS).await;
        let before = town.rows().await;
        let page = looks(&town, &ben, TRY, "/wish?no").await;
        is(&page, "why");
        for because in [String::new(), " \n ".to_owned(), "ă".repeat(4096)] {
            let change = [("because", because.as_str()), ("then", "again")];
            let sent = form(&page, NO, &change);
            let answer = sends(&town, post(&ben, TRY, NO, &sent)).await;
            is(&answer, "why");
            assert_eq!(typed(&answer).trim(), because.trim());
            assert_eq!(answer.all(".problem", "class").len(), 1);
            assert_eq!(town.rows().await, before);
        }
    });
}

/// The trial is over, and then our database doesn't say who they are. Nobody has to type anything again.
#[test]
fn a_no_whose_wish_cant_be_written_down_gives_the_whole_text_back() {
    play(async {
        let (town, ben) = tries(STEPS).await;
        let page = looks(&town, &ben, TRY, "/wish?no").await;
        let because = "Bigger, please.";
        let sent = form(&page, NO, &[("because", because), ("then", "again")]);
        let faults = &town.stage().live.faults;
        faults.next(LiveCall::Role, LiveFault::Fails);
        let answer = sends(&town, post(&ben, TRY, NO, &sent)).await;
        assert!(typed(&answer).contains(because), "{}", answer.html);
        assert_eq!(answer.all(".problem", "class").len(), 1);
        let made = town.made().await;
        assert_eq!(made.len(), 1, "{made:?}");
        if made[0].state == WishState::Refused {
            is(&answer, "write");
            let whole = format!("{STEPS}\n\nNot like this: {because}");
            assert_eq!(typed(&answer), whole);
        }
    });
}

/// What somebody types here can carry a second text that they don't see, and an AI reads it. So it comes back without that,
/// nothing has changed, and they can send it as it is then. An emoji needs some characters that nobody sees.
async fn sends_only_what_is_seen(
    town: &Town,
    who: &Person,
    page: &Shown,
    (host, action, name): (&str, &str, &str),
    more: &[(&str, &str)],
) {
    let clean = "Show my \u{1f469}\u{200d}\u{1f467} family \u{2764}\u{fe0f} first.";
    let (before, state) = (town.rows().await, says(page).0);
    let mut last = None;
    // The two ends of the tag characters and one letter of them, and marks that turn the text (spec 11, 9).
    for hidden in [
        '\u{e0000}',
        '\u{e0041}',
        '\u{e007f}',
        '\u{200f}',
        '\u{202e}',
        '\u{2066}',
    ] {
        let typed_in = clean.replace(" family", &format!("{hidden} fam{hidden}ily"));
        let mut change = vec![(name, typed_in.as_str())];
        change.extend(more);
        let sent = form(page, action, &change);
        let back = sends(town, post(who, host, action, &sent)).await;
        assert_eq!(says(&back).0, state, "{hidden:?}: {}", back.text());
        assert_eq!(typed(&back), clean, "{hidden:?}");
        let why = "There were characters in your words that nobody can see. We took them out.";
        assert!(back.text().contains(why), "{hidden:?}: {}", back.text());
        assert_eq!(town.rows().await, before, "{hidden:?}");
        last = Some(back);
    }
    let sent = form(&last.unwrap(), action, more);
    is(&sends(town, post(who, host, action, &sent)).await, "line");
    let made = town.made().await;
    let words = made.last().unwrap().words.as_str();
    assert!(words.ends_with(clean), "{words:?}");
}

#[test]
fn a_wish_in_the_panel_has_only_what_the_person_sees() {
    play(async {
        let town = Town::new().await;
        let ben = town.signs_in(BEN).await;
        let page = looks(&town, &ben, APP, WISH).await;
        sends_only_what_is_seen(&town, &ben, &page, (APP, WISH, WORDS), &[]).await;
    });
}

/// The second way to the AI. Their trial goes on until the text is one that they have seen.
#[test]
fn what_is_wrong_with_it_has_only_what_the_person_sees() {
    play(async {
        let (town, ben) = tries(STEPS).await;
        let page = looks(&town, &ben, TRY, "/wish?no").await;
        let again = [("then", "again")];
        sends_only_what_is_seen(&town, &ben, &page, (TRY, NO, "because"), &again).await;
    });
}

/// The third: the trial has ended, and the whole text stands in the field once more.
#[test]
fn a_whole_text_that_came_back_has_only_what_the_person_sees() {
    play(async {
        let (town, ben) = tries(STEPS).await;
        let page = looks(&town, &ben, TRY, "/wish?no").await;
        let sent = form(&page, NO, &[("because", "Bigger."), ("then", "again")]);
        let faults = &town.stage().live.faults;
        faults.next(LiveCall::Role, LiveFault::Fails);
        let page = sends(&town, post(&ben, TRY, NO, &sent)).await;
        is(&page, "write");
        sends_only_what_is_seen(&town, &ben, &page, (TRY, NO, WORDS), &[]).await;
    });
}

/// Each button that changes something, on the address where it stands.
struct Pressed {
    host: &'static str,
    action: &'static str,
    fields: Fields,
}

async fn on_try(town: &Town, who: &Person) -> Vec<Pressed> {
    let strip = looks(town, who, TRY, WISH).await;
    let why = looks(town, who, TRY, "/wish?no").await;
    let again = [("because", "Bigger."), ("then", "again")];
    let press = |action, fields| Pressed {
        host: TRY,
        action,
        fields,
    };
    vec![
        press(YES, form(&strip, YES, &[])),
        press(NO, form(&why, NO, &[("then", "remove")])),
        press(NO, form(&why, NO, &again)),
    ]
}

async fn on_app(town: &Town, who: &Person) -> Vec<Pressed> {
    let page = looks(town, who, APP, WISH).await;
    let press = |action, fields| Pressed {
        host: APP,
        action,
        fields,
    };
    vec![
        press(WISH, form(&page, WISH, &[(WORDS, CLOCK)])),
        press(USE, fields(&page, USE, Some("main"))),
    ]
}

/// Ben tries a wish, or he has kept one and could make another.
async fn stands() -> [(Town, Person, Vec<Pressed>); 2] {
    let (town, ben) = tries(STEPS).await;
    let pressed = on_try(&town, &ben).await;
    let (other, owner) = kept().await;
    let own = on_app(&other, &owner).await;
    [(town, ben, pressed), (other, owner, own)]
}

/// The ID is right, as if somebody had read it. `Origin` alone makes the difference: without that rule, this is red.
#[test]
fn no_other_page_can_press_them() {
    play(async {
        for (town, ben, all) in stands().await {
            let before = town.rows().await;
            for Pressed {
                host,
                action,
                fields,
            } in &all
            {
                let own = format!("https://{host}");
                let ours = [APP, TRY, MANAGE].map(|one| format!("https://{one}"));
                let mut origins = vec![
                    // The app in the frame.
                    "https://0123.yours.test".to_owned(),
                    "null".to_owned(),
                    format!("http://{host}"),
                    format!("{own}:81"),
                    format!("{own}.evil.test"),
                    String::new(),
                ];
                origins.extend(ours.into_iter().filter(|one| *one != own));
                for origin in origins {
                    let mut request = post(&ben, host, action, fields);
                    let headers = request.headers_mut();
                    if origin.is_empty() {
                        headers.remove("origin");
                    } else {
                        headers.insert("origin", HeaderValue::from_str(&origin).unwrap());
                    }
                    let page = sends(&town, request).await;
                    assert_eq!(page.status, 403, "{host}{action} from {origin:?}");
                    assert_eq!(town.rows().await, before, "{action} from {origin:?}");
                }
            }
        }
    });
}

/// The origin is right, as if a page of ours could be made to send something. Without the ID, this is red.
#[test]
fn nobody_can_press_them_without_the_id_of_this_session_and_this_button() {
    play(async {
        for (town, ben, all) in stands().await {
            let again = town.signs_in(BEN).await;
            let elsewhere = match all[0].host {
                TRY => on_try(&town, &again).await,
                _ => on_app(&town, &again).await,
            };
            let before = town.rows().await;
            let id = |one: &Pressed| {
                let found = one.fields.iter().find(|(name, _)| name == FORM_ID);
                found.unwrap().1.clone()
            };
            for (number, one) in all.iter().enumerate() {
                let mut wrong = vec![None, Some(String::new()), Some(id(&elsewhere[number]))];
                let others = all.iter().filter(|other| other.action != one.action);
                wrong.extend(others.map(|other| Some(id(other))));
                for wrong in wrong {
                    let mut fields = one.fields.clone();
                    fields.retain(|(name, _)| name != FORM_ID);
                    fields.extend(wrong.clone().map(|id| (FORM_ID.to_owned(), id)));
                    let request = post(&ben, one.host, one.action, &fields);
                    let page = sends(&town, request).await;
                    // A wish comes back with its text then, as on `manage`.
                    let refused = if one.action == WISH { 409 } else { 403 };
                    assert_eq!(page.status, refused, "{}: {wrong:?}", one.action);
                    assert_eq!(town.rows().await, before, "{}: {wrong:?}", one.action);
                }
            }
        }
    });
}

/// `app` takes a wish and another app, `try` takes yes and no. The form is right in everything but the address.
#[test]
fn each_address_takes_only_its_own_buttons() {
    play(async {
        for (town, ben, all) in stands().await {
            let before = town.rows().await;
            for one in &all {
                let other = if one.host == APP { TRY } else { APP };
                let request = post(&ben, other, one.action, &one.fields);
                let page = sends(&town, request).await;
                assert_eq!(page.status, 404, "{other}{}", one.action);
                assert_eq!(town.rows().await, before, "{other}{}", one.action);
            }
        }
    });
}

/// Or the three tests above would pass for another reason.
#[test]
fn each_of_them_works_when_they_press_it_themselves() {
    play(async {
        for (at, number) in [(0, 0), (0, 1), (0, 2), (1, 0), (1, 1)] {
            let [one, two] = stands().await;
            let (town, ben, mut all) = if at == 0 { one } else { two };
            let before = town.rows().await;
            let Pressed {
                host,
                action,
                fields,
            } = all.remove(number);
            let page = sends(&town, post(&ben, host, action, &fields)).await;
            assert_eq!(page.status, 200, "{host}{action}: {}", page.text());
            assert_ne!(town.rows().await, before, "{host}{action}");
        }
    });
}

/// The strip was open since yesterday. In another tab they said no, and now they try something else.
#[test]
fn an_old_strip_decides_nothing_newer() {
    play(async {
        let (town, ben) = tries(STEPS).await;
        let old = on_try(&town, &ben).await;
        let no = &old[1];
        sends(&town, post(&ben, no.host, no.action, &no.fields)).await;
        wishes(&town, &ben, CLOCK).await;
        let before = town.rows().await;
        for one in &old {
            sends(&town, post(&ben, one.host, one.action, &one.fields)).await;
            assert_eq!(town.rows().await, before, "{}", one.action);
        }
    });
}

/// The browser lost the answer, and they press "Send" once more.
#[test]
fn the_same_wish_counts_once() {
    play(async {
        let town = Town::new().await;
        let ben = town.signs_in(BEN).await;
        let page = looks(&town, &ben, APP, WISH).await;
        let sent = form(&page, WISH, &[(WORDS, STEPS)]);
        assert!(sent.iter().any(|(name, _)| name == NUMBER));
        for _ in 0..2 {
            is(&sends(&town, post(&ben, APP, WISH, &sent)).await, "line");
        }
        assert_eq!(town.made().await.len(), 1);
    });
}

#[test]
fn nobody_else_reads_it() {
    play(async {
        let (town, ben) = tries(STEPS).await;
        let page = looks(&town, &ben, TRY, WISH).await;
        assert!(page.html.contains(STEPS), "{}", page.html);
        let teacher = town.signs_in("teacher-1").await;
        let wish = town.made().await[0].id.to_string();
        for host in [APP, TRY] {
            for path in [WISH, "/wish?no", &format!("/wish?again={wish}")] {
                let page = looks(&town, &teacher, host, path).await;
                for secret in [STEPS, wish.as_str()] {
                    assert!(!page.html.contains(secret), "{secret} at {host}{path}");
                }
            }
        }
        // And no other address: nothing allows it, also if a page there asks with Ben's cookie.
        for host in [APP, TRY] {
            let mut request = ben.browser.get(host, WISH);
            let app = HeaderValue::from_static("https://0123.yours.test");
            request.headers_mut().insert("origin", app);
            let answer = answer(&town, request).await;
            assert_eq!(answer.status(), 200, "{host}");
            let mut names = answer.headers().keys().map(http::HeaderName::as_str);
            assert!(!names.any(|name| name.starts_with("access-control-")));
        }
    });
}

/// The words of a wish go into a page that has a script now.
#[test]
fn no_words_become_markup_in_the_panel() {
    play(async {
        let town = Town::new().await;
        let ben = town.signs_in(BEN).await;
        let page = looks(&town, &ben, APP, WISH).await;
        let words = format!("</textarea></section>{NASTY}");
        let sent = form(&page, WISH, &[(WORDS, &words)]);
        let in_line = sends(&town, post(&ben, APP, WISH, &sent)).await;
        // With another number it is a second wish, so it is not taken, and the text stands in the field again.
        let more = [(WORDS, words.as_str()), (NUMBER, "another-number")];
        let refused = sends(&town, post(&ben, APP, WISH, &form(&page, WISH, &more))).await;
        for page in [in_line, refused, looks(&town, &ben, APP, WISH).await] {
            says(&page);
            assert_harmless(&page.html);
            assert!(page.text().contains("<script>steal()</script>"));
        }
    });
}

/// It is in the same row that every other way changes, so the app of nobody else moves.
#[test]
fn a_yes_changes_the_row_of_one_person() {
    play(async {
        let (town, ben) = tries(STEPS).await;
        let before = town.rows().await.people;
        let strip = looks(&town, &ben, TRY, WISH).await;
        let sent = form(&strip, YES, &[]);
        is(&sends(&town, post(&ben, TRY, YES, &sent)).await, "kept");
        let wish = town.made().await.remove(0);
        for ((who, row), (_, old)) in town.rows().await.people.iter().zip(&before) {
            if who.as_str() == BEN {
                assert_eq!(*row.version(), AppVersion::Wish(wish.id.clone()));
            } else {
                assert_eq!(row, old, "{who}");
            }
        }
    });
}
