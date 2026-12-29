//! Stands before `POST /wish` on `manage`, and on `app`, where the panel beside the app sends it (spec 09, "Any other wish"). A
//! wish that this demo can play goes on to `control`. Any other one comes back to whoever typed it, with the reason and with the
//! one that they can send. Nothing is written down, and nobody pretends to work on it.

use crate::recorded::{
    MOST_WISHES, NO_ROOM, NOT_THE_NORMAL_APP, OTHER_WORDS, Recorded, WITH_A_PLACE,
};
use control::frame::{Frame, ManagePage, Place, Says, escape};
use control::manage::wishes::place::{PAGE, PLACE};
use control::shell::site::{Answered, NoAnswer, Site};
use http::request::Parts;
use http::{Method, Request, Response};
use std::fmt::Display;
use std::sync::Arc;
use yours_core::access::Role;
use yours_core::ids::PersonId;
use yours_core::ports::ledger::Ledger;
use yours_core::ports::live::{LiveStore, Session};
use yours_core::serves::{AppVersion, World};
use yours_core::version::{VersionRecord, WishState};

type Answer = Response<Vec<u8>>;

pub struct Door {
    /// `manage` or `app`, as `control` has it.
    pub behind: Arc<dyn Site>,
    pub place: Place,
    pub frame: Arc<Frame>,
    pub live: Arc<dyn LiveStore>,
    pub ledger: Arc<dyn Ledger>,
    pub recorded: Vec<Recorded>,
    /// So many rows were in the ledger before anybody could make a wish.
    pub before: usize,
}

/// What somebody reads in place of an answer of `control`.
struct Back {
    why: &'static str,
    /// The words that they could send.
    can_send: Option<String>,
}

impl Door {
    async fn wish(&self, request: Request<Vec<u8>>) -> Answer {
        // Whoever isn't signed in, and every form that isn't ours, gets the answer of `control`.
        if !self.frame.is_from(&request, self.place) {
            return self.behind.answer(request).await;
        }
        let (Ok(session), Some(typed)) = (
            self.frame.widget_session(&request, self.place).await,
            field(request.body(), "words"),
        ) else {
            return self.behind.answer(request).await;
        };
        if typed.trim().is_empty() {
            return self.behind.answer(request).await;
        }
        let has_place = [PLACE, PAGE]
            .iter()
            .any(|name| field(request.body(), name).is_some_and(|value| !value.is_empty()));
        match self.back(&session.person, typed.trim(), has_place).await {
            Ok(None) => self.behind.answer(request).await,
            Ok(Some(back)) if self.place == Place::App => {
                let view = field(request.body(), "view").unwrap_or_default();
                self.piece(&view, &typed, &back)
            }
            Ok(Some(back)) => self.page(&session, &typed, &back),
            Err(why) => self.frame.manage_failed(&why),
        }
    }

    /// `None`: this wish can be played. `Err`: a store did not answer. `has_place`: they have shown a place in the app, and `control`
    /// writes a line about it in front of the words. So it isn't the recorded wish any more.
    async fn back(
        &self,
        person: &PersonId,
        typed: &str,
        has_place: bool,
    ) -> Result<Option<Back>, String> {
        let access = self.live.access(&World::Live, person).await;
        let access = access.map_err(text)?.ok_or(NOBODY)?;
        let role = self.live.role(&World::Live, person).await;
        let theirs = self.words_of(role.map_err(text)?.ok_or(NOBODY)?);
        if *access.version() != AppVersion::Main {
            return Ok(Some(Back {
                why: NOT_THE_NORMAL_APP,
                can_send: None,
            }));
        }
        let is_theirs = theirs == Some(typed);
        if has_place || !is_theirs {
            return Ok(Some(Back {
                why: if is_theirs { WITH_A_PLACE } else { OTHER_WORDS },
                can_send: theirs.map(str::to_owned),
            }));
        }
        let rows = self.ledger.versions().await.map_err(text)?;
        // Somebody has pressed the button twice. `control` counts that once.
        let is_again = rows
            .iter()
            .any(|row| row.author == *person && is_open(row) && row.words.as_str().trim() == typed);
        let is_full = rows.len() >= self.before + MOST_WISHES;
        Ok((is_full && !is_again).then_some(Back {
            why: NO_ROOM,
            can_send: None,
        }))
    }

    fn words_of(&self, role: Role) -> Option<&str> {
        let mut recorded = self.recorded.iter();
        let its = recorded.find(|wish| wish.role == role)?;
        Some(its.words.as_str())
    }

    /// In the look of the other pages on `manage`. What they typed is text.
    fn page(&self, session: &Session, typed: &str, back: &Back) -> Answer {
        let body = format!(
            "{}<main><h1>{TITLE}</h1><p>{}</p>{}\
             <div class=\"act\"><a class=\"button main\" href=\"/\">Back to the form</a></div></main>",
            self.frame.manage_bar(session, "/wish"),
            back.why,
            back.below(typed),
        );
        self.frame.manage_page(&ManagePage {
            says: Says::NotPossible,
            title: TITLE,
            body,
            again_after: None,
        })
    }

    /// What the panel shows in place of its form. Its script takes the whole `section`, and opens the link in the panel. `view` is
    /// the frame beside it, and stands in their form.
    fn piece(&self, view: &str, typed: &str, back: &Back) -> Answer {
        let piece = format!(
            "<section class=\"wish\" data-state=\"write\" data-button=\"Make a wish\">\
             <h2 id=\"wish-title\" tabindex=\"-1\">{TITLE}</h2><p class=\"problem\">{}</p>{}\
             <div class=\"act\"><a class=\"inline\" href=\"/wish?view={}\">Back to the form</a></div></section>",
            back.why,
            back.below(typed),
            escape(view),
        );
        self.frame.widget_answer(Says::NotPossible, piece)
    }
}

impl Back {
    /// The words that they can send, and those that they typed. Markup.
    fn below(&self, typed: &str) -> String {
        let can_send = self.can_send.as_deref().map(|words| {
            format!(
                "<p>This is the one that you can send, word for word, with the full stop at the end:</p>\
                 <blockquote class=\"said\" dir=\"auto\">{}</blockquote>",
                escape(words)
            )
        });
        format!(
            "{}<p>You can copy what you typed from here:</p>\
             <textarea readonly rows=\"3\" dir=\"auto\" aria-label=\"What you typed\">\n{}</textarea>",
            can_send.unwrap_or_default(),
            escape(typed),
        )
    }
}

const TITLE: &str = "Your wish was not sent";
const NOBODY: &str = "the school does not know this person";

fn text(why: impl Display) -> String {
    why.to_string()
}

/// Somebody still works on it, or it is being tried.
fn is_open(row: &VersionRecord) -> bool {
    match row.state {
        WishState::Asked
        | WishState::Sorted
        | WishState::Building
        | WishState::Checking
        | WishState::Trying => true,
        WishState::NotBuilt | WishState::Accepted | WishState::Live | WishState::Refused => false,
    }
}

impl Site for Door {
    fn answer<'a>(&'a self, request: Request<Vec<u8>>) -> Answered<'a> {
        if (request.method(), request.uri().path()) == (&Method::POST, "/wish") {
            Box::pin(self.wish(request))
        } else {
            self.behind.answer(request)
        }
    }

    fn before_the_body(&self, head: &Parts) -> Option<Answer> {
        self.behind.before_the_body(head)
    }

    fn in_place_of_an_answer(&self, head: &Parts, why: NoAnswer) -> Answer {
        self.behind.in_place_of_an_answer(head, why)
    }
}

/// The value of a field of a form, as a browser sends it. `None`: it is not there once.
fn field(body: &[u8], name: &str) -> Option<String> {
    let mut values = body.split(|byte| *byte == b'&').filter_map(|pair| {
        let mut parts = pair.splitn(2, |byte| *byte == b'=');
        let is_it = decoded(parts.next()?) == name;
        is_it.then(|| decoded(parts.next().unwrap_or_default()))
    });
    let value = values.next()?;
    values.next().is_none().then_some(value)
}

/// `+` is a space, and `%` stands before two digits.
fn decoded(value: &[u8]) -> String {
    let mut bytes = Vec::new();
    let mut rest = value;
    while let [first, after @ ..] = rest {
        let digits = after.get(..2);
        let digits = digits.filter(|two| two.iter().all(u8::is_ascii_hexdigit));
        let digits = digits.and_then(|two| std::str::from_utf8(two).ok());
        let byte = digits.and_then(|digits| u8::from_str_radix(digits, 16).ok());
        rest = after;
        match (*first, byte) {
            (b'%', Some(byte)) => {
                bytes.push(byte);
                rest = after.get(2..).unwrap_or_default();
            }
            (b'+', _) => bytes.push(b' '),
            (other, _) => bytes.push(other),
        }
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_field_is_read_as_a_browser_sends_it() {
        let body = b"number=1&words=Give+me%0D%0Aa+%22parrot%22+%C8%99i+100%25&other=%zz%4";
        assert_eq!(
            field(body, "words").as_deref(),
            Some("Give me\r\na \"parrot\" și 100%")
        );
        assert_eq!(field(body, "other").as_deref(), Some("%zz%4"));
        // Rust would take "+5" for a number.
        assert_eq!(field(b"sign=%+5", "sign").as_deref(), Some("% 5"));
        assert_eq!(field(body, "nothing"), None);
        assert_eq!(
            field(b"words=a&words=b", "words"),
            None,
            "no form of ours is like that"
        );
    }
}
