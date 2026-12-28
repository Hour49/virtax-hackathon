//! The buttons of these pages that change something. **Nothing changes before `Frame::is_deed` has said that it is
//! our own button, pressed in this session, for exactly this deed.**

use super::place::Spotted;
use super::stands::{Facts, NotHere, Now, Unclear};
use super::words::{CARD, NUMBER, NotSent, Shows, VERSION, WORDS};
use super::{Answer, Asks, THE_APP, Wishes};
use crate::router::field;
use http::{Request, StatusCode};
use std::fmt;
use yours_core::ids::{FamilyId, Hash, PersonId, VersionId};
use yours_core::serves::AppVersion;
use yours_core::text::turns_the_text;
use yours_core::version::{VersionRecord, WishWords};
use yours_wishes::accept::{Problem, Stands};
use yours_wishes::build::NewWish;

/// What a button does, and to what. The page puts it into the form, and whoever answers the form asks for the same
/// one. So a button on an old page can't act on something newer.
#[derive(Debug, Clone, Copy)]
pub enum Deed<'a> {
    Wish {
        number: &'a str,
    },
    Decide(Decision, &'a VersionId),
    /// `ends`: what they know that it ends with this.
    Use {
        to: &'a AppVersion,
        ends: Option<Ends<'a>>,
    },
}

/// An open wish that ends if its author goes to another app.
#[derive(Debug, Clone, Copy)]
pub struct Ends<'a> {
    pub wish: &'a VersionId,
    /// They try it, so what they saved there goes away, too.
    pub is_tried: bool,
}

/// About the version that they try.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decision {
    Yes,
    No,
}

impl fmt::Display for Deed<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Wish { number } => write!(f, "wish {number}"),
            Self::Decide(Decision::Yes, wish) => write!(f, "yes {wish}"),
            Self::Decide(Decision::No, wish) => write!(f, "no {wish}"),
            Self::Use { to, ends: None } => write!(f, "use {to}"),
            Self::Use {
                to,
                ends: Some(Ends { wish, is_tried }),
            } => {
                let what = if *is_tried { "the trial of " } else { "" };
                write!(f, "use {to} and end {what}{wish}")
            }
        }
    }
}

/// The marks that turn the text, and the tag characters, which can spell a whole sentence. Not all that is never seen:
/// an emoji can need a joiner or a variation selector.
fn is_unseen(letter: char) -> bool {
    turns_the_text(letter) || matches!(letter, '\u{e0000}'..='\u{e007f}')
}

/// An AI judges a wish by its words. So they have to be what the person sees, also in the form that comes again.
/// **Whoever sends words to the AI refuses them if this is another text.**
pub(super) fn only_seen(sent: &str) -> String {
    sent.replace(is_unseen, "")
}

/// What became of a wish that somebody sent.
pub(super) enum Taken {
    /// It is written down, now or before.
    Yes,
    /// They have an open one.
    OneIsOpen,
    /// Nobody can add to the app that they use.
    NotHere(NotHere),
    /// There is no AI.
    NoAi,
}

impl Wishes {
    /// From our own page on the address that got it. That alone allows no change.
    pub(super) fn is_from_here(&self, asks: &Asks<'_>) -> bool {
        self.parts.frame.is_from(asks.request, asks.place)
    }

    /// `Err` is the 403.
    fn is_deed(&self, asks: &Asks<'_>, deed: &Deed<'_>) -> Result<(), Box<Answer>> {
        let (frame, deed) = (&self.parts.frame, deed.to_string());
        frame.is_deed_at(asks.place, asks.request, asks.session, &deed)
    }

    /// A wish that nobody can take, because nobody says that they are signed in. `answer` is what the frame says
    /// to that. Only a page of ours may put words into a page of ours.
    pub(super) fn gives_back(&self, request: &Request<Vec<u8>>, answer: Answer) -> Answer {
        if !self.parts.frame.is_from_manage(request) {
            return answer;
        }
        let typed = &field(request.body(), WORDS).unwrap_or_default();
        let shows = match answer.status() {
            // They are not signed in. The frame sends them on their way to `app`, or says that the form did not work.
            StatusCode::SEE_OTHER | StatusCode::FORBIDDEN => Shows::SignedOut { typed },
            StatusCode::BAD_GATEWAY => Shows::NoAnswer { typed },
            _ => return answer,
        };
        self.made(&shows, None, "", None)
    }

    /// "Send my wish". Whatever goes wrong, what they typed is on the next page.
    pub(super) async fn wish(&self, asks: &Asks<'_>) -> Answer {
        let (number, sent) = (asks.sent(NUMBER), asks.sent(WORDS));
        let typed = &only_seen(&sent);
        let is_deed = match self.is_deed(asks, &Deed::Wish { number: &number }) {
            // Only a page of ours may put words into a page of ours.
            Err(refused) if !self.is_from_here(asks) => return *refused,
            is_deed => is_deed.is_ok(),
        };
        let no_ai = || self.shows(asks, &Shows::NoAi { typed });
        let not_sent = |why| {
            if self.parts.has_ai {
                self.shows(asks, &Shows::NotSent { typed, why })
            } else {
                // The form would come again, and nobody can send one.
                no_ai()
            }
        };
        if !is_deed {
            return not_sent(NotSent::TooOld);
        }
        if *typed != sent {
            return not_sent(NotSent::Unseen);
        }
        let words = plain_lines(typed);
        if words.trim().is_empty() {
            return not_sent(NotSent::Empty);
        }
        let words = match &asks.spotted {
            // Stored answers of the AI are for the words to the letter.
            Spotted::Nothing => words,
            Spotted::At(spot) => format!("{}\n{words}", spot.line()),
            Spotted::Unknown => return not_sent(NotSent::NoSuchPlace),
        };
        let Ok(words) = WishWords::new(words) else {
            return not_sent(NotSent::TooLong);
        };
        match self.take(asks.person(), &number, words).await {
            Ok(Taken::Yes) => {
                // Also if it was there before: the request that brought it can have ended too early for this.
                self.parts.wishing.wake();
                self.goes_on(asks, "/").await
            }
            Ok(Taken::OneIsOpen) => self.shows(asks, &Shows::OneAtATime { typed }),
            Ok(Taken::NotHere(why)) => self.shows(asks, &Shows::NotHere { typed, why }),
            Ok(Taken::NoAi) => no_ai(),
            Err(unclear) => {
                tracing::error!(%unclear, "nobody knows if a wish was written down");
                let why = NotSent::NoAnswer;
                // With the same number, so that it counts once if it did arrive.
                self.made(&Shows::NotSent { typed, why }, Some(asks), &number, None)
            }
        }
    }

    /// Behind a lock, or two tabs could both find that no wish is open. It works on nothing: `Wishing` does.
    pub(super) async fn take(
        &self,
        person: &PersonId,
        number: &str,
        words: WishWords,
    ) -> Result<Taken, Unclear> {
        let version = version(person, number, &words)?;
        let _one_at_a_time = self.locks.of(person).await;
        let facts = self.facts(person).await?;
        if facts.mine().any(|wish| wish.id == version) {
            return Ok(Taken::Yes);
        }
        if !self.parts.has_ai {
            return Ok(Taken::NoAi);
        }
        // Before the question if one is open: waiting for that one would not help them.
        if let Some(why) = facts.not_here() {
            return Ok(Taken::NotHere(why));
        }
        if self.page(&facts).await?.now.is_open() {
            return Ok(Taken::OneIsOpen);
        }
        let wish = NewWish {
            family: FamilyId::new(version.as_str()).map_err(|_| Unclear("a hash"))?,
            version,
            author: person.clone(),
            role: self.role(person).await?,
            words,
            // **Never a version that they only try.** The trials take a wish that is built on one as a yes to it.
            parent: facts.access.version().clone(),
            at: self.parts.clock.now(),
        };
        let taken = self.parts.builder.take(wish).await;
        taken.map_err(|_| Unclear("the ledger"))?;
        Ok(Taken::Yes)
    }

    /// The wish that this button is about, if it is our own. `Err` is the answer to give: nothing was changed.
    pub(super) fn is_decided_about(
        &self,
        asks: &Asks<'_>,
        decision: Decision,
    ) -> Result<VersionId, Answer> {
        let Ok(wish) = VersionId::new(asks.sent(VERSION)) else {
            return Err(self.parts.frame.manage_has_no_such_page());
        };
        match self.is_deed(asks, &Deed::Decide(decision, &wish)) {
            Ok(()) => Ok(wish),
            Err(refused) => Err(*refused),
        }
    }

    /// "Keep it" and "Remove it", for exactly the wish that the page showed. If that one was decided before, the
    /// first answer counts, and `/` shows what is true. After a "no" to a card comes the form for a wish.
    pub(super) async fn decide(&self, asks: &Asks<'_>, decision: Decision) -> Answer {
        let frame = &self.parts.frame;
        let wish = match self.is_decided_about(asks, decision) {
            Ok(wish) => wish,
            Err(answer) => return answer,
        };
        let trials = &self.parts.trials;
        let said = match decision {
            Decision::Yes => trials.yes(asks.person(), &wish).await,
            Decision::No => trials.no(asks.person(), &wish).await,
        };
        let card = match decision {
            Decision::Yes => None,
            Decision::No => asks.sent(CARD).parse::<u8>().ok(),
        };
        // After a yes in another tab there is nothing to write again.
        if let (Ok(Stands::Ended), Some(number)) = (&said, card) {
            return frame.manage_goes_to(&format!("/?again={wish}&{CARD}={number}"));
        }
        let problem = match said {
            // With one of these it ended before anybody could try it, and `/` says so.
            Ok(_) | Err(Problem::Changed | Problem::Owner { .. } | Problem::OtherTrial) => {
                return frame.manage_goes_to("/");
            }
            Err(Problem::NoSuchWish) => return frame.manage_has_no_such_page(),
            Err(
                problem @ (Problem::Updating | Problem::TooManyRecords | Problem::Later { .. }),
            ) => problem,
        };
        if let Problem::Later { kind, .. } = &problem {
            tracing::warn!(%wish, kind, "our own side is in trouble, so somebody has to answer again");
        }
        match self.stands(asks.person()).await {
            // The question stays, with what went wrong above it.
            Ok(page) if is_trying(&page.now, &wish) => {
                self.question(asks, decision, &page, card, Some(&problem))
            }
            Ok(_) => frame.manage_goes_to("/"),
            Err(unclear) => frame.manage_failed(&unclear),
        }
    }

    /// "Use this": the normal app, or another one that they said yes to. An open wish is made for the app of now, so
    /// it would end. They have to know that before.
    pub(super) async fn use_app(&self, asks: &Asks<'_>) -> Answer {
        let frame = &self.parts.frame;
        let Ok(to) = AppVersion::try_from(asks.sent(VERSION)) else {
            return frame.manage_has_no_such_page();
        };
        let knows = |ends: Option<Ends<'_>>| self.is_deed(asks, &Deed::Use { to: &to, ends });
        // This comes before the lock. A foreign page could press all day, and their own buttons would have to wait.
        if let (false, Err(refused)) = (self.is_from_here(asks), knows(None)) {
            return *refused;
        }
        // Or a wish from another tab could be made for the app that they are leaving.
        let _one_at_a_time = self.locks.of(asks.person()).await;
        let facts = match self.facts(asks.person()).await {
            Ok(facts) => facts,
            Err(unclear) => return frame.manage_failed(&unclear),
        };
        // They can have read about a wish that has ended since, and now another one is open.
        let has_read = facts.mine().any(|wish| {
            let wish = &wish.id;
            let mut either = [false, true].into_iter();
            either.any(|is_tried| knows(Some(Ends { wish, is_tried })).is_ok())
        });
        if let (Err(refused), false) = (knows(None), has_read) {
            return *refused;
        }
        // Going there once more would end what they try.
        if to == *facts.access.version() {
            return self.goes_on(asks, THE_APP).await;
        }
        let Some(open) = self.open_wish(&facts).await else {
            return self.go_to(asks, &to).await;
        };
        let (wish, is_tried) = (&open.id, facts.is_tried(open));
        if knows(Some(Ends { wish, is_tried })).is_ok() {
            return self.go_to(asks, &to).await;
        }
        let shows = Shows::EndsTheWish {
            wish,
            is_tried,
            words: &open.words,
            to: &to,
        };
        self.shows(asks, &shows)
    }

    /// The wish that ends if they go to another app now. If its row calls it open and nobody can say how it stands,
    /// it counts, too: so no wish ends by accident, and trouble with one doesn't close the way back.
    pub(super) async fn open_wish<'a>(&self, facts: &'a Facts) -> Option<&'a VersionRecord> {
        let open = facts.open()?;
        let page = self.page(facts).await;
        let has_ended = page.is_ok_and(|page| !page.now.is_open());
        (!has_ended).then_some(open)
    }

    async fn go_to(&self, asks: &Asks<'_>, to: &AppVersion) -> Answer {
        let (frame, person) = (&self.parts.frame, asks.person());
        let problem = match self.parts.trials.go_to(person, to).await {
            // An update has left it behind, and the page about the app says so.
            Ok(()) | Err(Problem::Changed) => return self.goes_on(asks, THE_APP).await,
            Err(Problem::NoSuchWish) => return frame.manage_has_no_such_page(),
            Err(problem) => problem,
        };
        if let Problem::Later { kind, .. } = &problem {
            tracing::warn!(app = %to, kind, "our own side is in trouble, so somebody has to choose again");
        }
        match self.facts(person).await {
            // Only the answer got lost.
            Ok(facts) if facts.access.version() == to => self.goes_on(asks, THE_APP).await,
            Ok(facts) => {
                let shows = Shows::First {
                    page: &facts.page_of_the_app(),
                    still: false,
                    problem: Some(&problem),
                };
                self.shows(asks, &shows)
            }
            Err(unclear) => frame.manage_failed(&unclear),
        }
    }
}

/// A browser counts a line break once and sends it as two characters.
pub(super) fn plain_lines(typed: &str) -> String {
    typed.replace("\r\n", "\n").replace('\r', "\n")
}

fn is_trying(now: &Now, wish: &VersionId) -> bool {
    matches!(now, Now::Ready { trying, .. } if trying.wish == *wish)
}

/// The same form with the same words is the same wish, however often it comes. An edited one is another wish.
/// Nobody else can make the same one, because the person is in it.
fn version(person: &PersonId, number: &str, words: &WishWords) -> Result<VersionId, Unclear> {
    let hash = Hash::of(format!("wish {person} {number} {}", words.as_str()).as_bytes());
    // As long as every other ID of a version.
    let start: String = hash.as_str().chars().take(32).collect();
    VersionId::new(start).map_err(|_| Unclear("a hash"))
}

#[cfg(test)]
mod tests {
    use super::version;
    use yours_core::text::Text;
    use yours_testkit::build::person;

    #[test]
    fn only_the_same_form_of_the_same_person_is_the_same_wish() {
        let wish = |name, number, words: &str| {
            let words = Text::new(words).unwrap();
            version(&person(name), number, &words).unwrap()
        };
        let one = wish("pupil-1", "0123", "Tick off steps.");
        assert_eq!(one, wish("pupil-1", "0123", "Tick off steps."));
        for other in [
            wish("pupil-2", "0123", "Tick off steps."),
            wish("pupil-1", "0124", "Tick off steps."),
            wish("pupil-1", "0123", "Tick off steps"),
        ] {
            assert_ne!(one, other);
        }
        assert_eq!(one.as_str().len(), 32, "as long as every other ID");
    }
}
