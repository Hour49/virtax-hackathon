//! The pages on which a person makes a wish, tries it, decides, and goes back.
//!
//! `stands` turns what the stores say into what a page shows, `words` turns that into markup, and `places`
//! says what the test of a wish can't tell. The three ask nobody and wait for nothing. `Wishes` answers the
//! addresses: here is all that only shows something, and `forms` has the buttons that change something, one at a
//! time for each person (`locks`). `panel` has the same for the widget on `app` and `try`, in the words of `widget`.
//! `work` goes on with the wishes: no page request ever does.

mod forms;
mod joined;
mod locks;
pub mod no_ai;
pub mod panel;
pub mod place;
pub mod places;
pub mod stands;
mod widget;
pub mod words;
pub mod work;

use crate::frame::{Frame, Place, TRIAL_NO, TRIAL_YES};
use crate::router::field;
use forms::Decision;
use http::{Method, Request, Response};
use locks::Locks;
use place::{KnownNames, Spotted};
use stands::{Answers, Built, Facts, Now, Page, Unclear};
use std::sync::Arc;
use words::parts::hidden;
use words::{Around, CARD, Shows};
use work::Wishing;
use yours_core::access::Role;
use yours_core::ids::{FormId, PersonId, VersionId};
use yours_core::ports::ledger::{Ledger, LedgerError};
use yours_core::ports::live::{LiveStore, Session};
use yours_core::ports::system::{Clock, Ids};
use yours_core::serves::World;
use yours_core::version::{VersionRecord, WishState};
use yours_sharing::openings::Openings;
use yours_wishes::accept::{Problem, Trials};
use yours_wishes::build::{Builder, Card, Doing, End, Look, NotYet};

/// On `manage.<host>`, only as `POST`, like the two answers to a trial.
const WISH: &str = "/wish";
const USE: &str = "/use";
/// In each question and form of the widget: `Asks::view`.
const VIEW: &str = "view";
/// About the app that they use, whatever became of their latest wish.
const THE_APP: &str = "/?app";

/// All that these pages work with.
pub struct Parts {
    pub frame: Arc<Frame>,
    pub live: Arc<dyn LiveStore>,
    pub ledger: Arc<dyn Ledger>,
    pub clock: Arc<dyn Clock>,
    pub ids: Arc<dyn Ids>,
    /// Only `take`, `look` and `waiting`. Everything else of it works on a wish.
    pub builder: Arc<Builder>,
    pub trials: Arc<Trials>,
    /// Which changes of others somebody has joined, tries or could try (spec 13).
    pub openings: Arc<Openings>,
    /// It hears about each new wish, and knows which ones wait.
    pub wishing: Arc<Wishing>,
    /// For "Show us the place".
    pub names: Arc<dyn KnownNames>,
    /// Without an AI nobody can make a wish. All the rest works.
    pub has_ai: bool,
    /// `Ai::note`, where the program is put together.
    pub note: Option<String>,
}

/// `/`, `/wish`, `/trial/yes`, `/trial/no` and `/use` on `manage.<host>`. Any other address there is a 404. The
/// addresses of forms lead to `/` for whoever opens them.
pub struct Wishes {
    parts: Parts,
    /// Whoever sends a wish holds theirs from the look at their open one until the new one is written down, and
    /// whoever goes to another app from the look at what ends until they are there.
    locks: Locks,
    /// Whoever points at a place holds theirs until their page is read, also if they have gone by then.
    readings: Locks,
}

type Answer = Response<Vec<u8>>;

/// A request of somebody who is signed in.
struct Asks<'a> {
    request: &'a Request<Vec<u8>>,
    session: &'a Session,
    /// The address that it came to.
    place: Place,
    /// The first label of the address in the frame beside the panel. Empty on `manage`, which has no frame.
    view: &'a str,
    /// The place in the app that the wish is about.
    spotted: Spotted,
    /// The page in the frame can be asked for again, so somebody can show us a place on it.
    can_point: bool,
}

impl Asks<'_> {
    fn person(&self) -> &PersonId {
        &self.session.person
    }

    /// What is in this field of the form. Empty if it is missing or there twice: no form of ours is like that.
    fn sent(&self, name: &str) -> String {
        field(self.request.body(), name).unwrap_or_default()
    }

    fn query(&self, name: &str) -> Option<String> {
        let query = self.request.uri().query().unwrap_or_default();
        field(query.as_bytes(), name)
    }

    /// The number of a card in the address, from 1. Whether there is such a card, only the wish knows.
    fn card(&self) -> Option<u8> {
        self.query(CARD)?.parse().ok()
    }
}

impl Wishes {
    pub fn new(parts: Parts) -> Self {
        Self {
            parts,
            locks: Locks::default(),
            readings: Locks::default(),
        }
    }

    /// `session` is what `Frame::session` said. Its `Err` is the answer to give, except to somebody who sent a
    /// wish from our own page: they get their words back.
    pub async fn answer(
        &self,
        request: &Request<Vec<u8>>,
        session: Result<Session, Box<Answer>>,
    ) -> Answer {
        let at = (request.method(), request.uri().path());
        let session = match session {
            Ok(session) => session,
            Err(answer) if at == (&Method::POST, WISH) => return self.gives_back(request, *answer),
            Err(answer) => return *answer,
        };
        let asks = &Asks {
            request,
            session: &session,
            place: Place::Manage,
            view: "",
            spotted: Spotted::Nothing,
            can_point: false,
        };
        match at {
            (&Method::GET, "/") => self.first(asks).await,
            (&Method::GET, TRIAL_YES) => self.asks_once_more(asks, Decision::Yes).await,
            (&Method::GET, TRIAL_NO) => self.asks_once_more(asks, Decision::No).await,
            (&Method::POST, WISH) => self.wish(asks).await,
            (&Method::POST, TRIAL_YES) => self.decide(asks, Decision::Yes).await,
            (&Method::POST, TRIAL_NO) => self.decide(asks, Decision::No).await,
            (&Method::POST, USE) => self.use_app(asks).await,
            // "The app is starting" loads itself again, also in place of the answer to a form.
            (&Method::GET, WISH | USE) => self.parts.frame.manage_goes_to("/"),
            _ => self.parts.frame.manage_has_no_such_page(),
        }
    }

    /// `/`. While a wish is open, the page is about that one, whatever the address asks for: nobody can make
    /// another one then.
    async fn first(&self, asks: &Asks<'_>) -> Answer {
        let facts = match self.facts(asks.person()).await {
            Ok(facts) => facts,
            Err(unclear) => return self.cant_show(asks, unclear),
        };
        let the_app = match self.with_joined(&facts, facts.page_of_the_app()).await {
            Ok(the_app) => the_app,
            Err(unclear) => return self.cant_show(asks, unclear),
        };
        let page = match (self.page(&facts).await, asks.query("app")) {
            (Ok(page), Some(_)) if !page.now.is_open() => Ok(the_app),
            // A move leads here, so they have to see which app they use now. But one of their wishes can be open.
            (Err(unclear), Some(_)) if the_app.now != Now::NoWish => {
                tracing::warn!(%unclear, "a page is only about the app");
                return self.shows(asks, &Shows::OnlyTheApp { page: &the_app });
            }
            (page, _) => page,
        };
        let page = match page {
            Ok(page) => self.with_an_earlier_one(&facts, page, asks).await,
            unclear => unclear,
        };
        let page = match page {
            Ok(page) => page,
            Err(unclear) => return self.cant_show(asks, unclear),
        };
        // Only the example needs it. A page without one is worth more than an error.
        let role = if page.now == Now::NoWish {
            self.role(asks.person()).await.ok()
        } else {
            None
        };
        let shows = Shows::First {
            page: &page,
            still: asks.query("still").is_some(),
            problem: None,
        };
        self.made(&shows, Some(asks), &self.number(), role)
    }

    /// `?again=<wish>`: the words of that wish of theirs are in the form.
    async fn with_an_earlier_one(
        &self,
        facts: &Facts,
        page: Page,
        asks: &Asks<'_>,
    ) -> Result<Page, Unclear> {
        let Some(wish) = asks.query("again") else {
            return Ok(page);
        };
        let page = facts.again(page, &wish);
        self.not_like_this(page, &wish, asks.card()).await
    }

    /// `/?again=<wish>&card=<number>`: the card goes below the words in the form. Its sentence comes from the ledger, and
    /// only for a wish that `Facts::again` found among theirs.
    async fn not_like_this(
        &self,
        mut page: Page,
        wish: &str,
        number: Option<u8>,
    ) -> Result<Page, Unclear> {
        if let (Now::Again { card, .. }, Some(number)) = (&mut page.now, number) {
            let wish = VersionId::new(wish).map_err(|_| Unclear("an address"))?;
            *card = match self.parts.builder.look(&wish).await {
                Ok(Look::Ended(End::Checked(checked))) => {
                    card_at(&checked.cards.shown, number).cloned()
                }
                // It came to nothing, or an update made this version.
                Ok(Look::Working { .. } | Look::Ended(End::No(_))) | Err(NotYet::NoSuchWish) => {
                    None
                }
                // A form without the sentence would look as if we had forgotten their "no".
                Err(NotYet::Later { .. } | NotYet::Running | NotYet::Ledger(_)) => {
                    return Err(Unclear("the builder"));
                }
            };
        }
        Ok(page)
    }

    /// "Keep this version?" and "Remove this version?" It changes nothing.
    async fn asks_once_more(&self, asks: &Asks<'_>, decision: Decision) -> Answer {
        match self.stands(asks.person()).await {
            Ok(page) => self.question(asks, decision, &page, asks.card(), None),
            Err(unclear) => self.cant_show(asks, unclear),
        }
    }

    /// `card`: the number of the one that they want to be different. `problem`: the answer before this one did not
    /// work. Without a trial there is nothing to decide, and `/` says how things stand.
    fn question(
        &self,
        asks: &Asks<'_>,
        decision: Decision,
        page: &Page,
        card: Option<u8>,
        problem: Option<&Problem>,
    ) -> Answer {
        let Now::Ready {
            words,
            trying,
            unsure,
        } = &page.now
        else {
            return self.parts.frame.manage_goes_to("/");
        };
        let shows = match decision {
            Decision::Yes => Shows::Yes {
                words,
                trying,
                unsure,
                problem,
            },
            Decision::No => Shows::No {
                wish: &trying.wish,
                words,
                card: card.and_then(|number| Some((number, card_at(&trying.cards, number)?))),
                problem,
            },
        };
        self.shows(asks, &shows)
    }

    async fn stands(&self, person: &PersonId) -> Result<Page, Unclear> {
        let facts = self.facts(person).await?;
        self.page(&facts).await
    }

    /// Whatever is read later is newer, and the person's own row counts most. What fails in an update loses its
    /// build before that update is cleared up, so the updates come before the versions.
    async fn facts(&self, person: &PersonId) -> Result<Facts, Unclear> {
        let parts = &self.parts;
        let open = parts.builder.waiting().await.map_err(no_ledger)?;
        let updates = parts.ledger.updates().await.map_err(no_ledger)?;
        let mut versions = parts.ledger.versions().await.map_err(no_ledger)?;
        // `Builder::take` was cut off after the row. That is no wish, and nobody works on it. A real one leaves
        // `Asked` before its operation is done.
        versions.retain(|version| version.state != WishState::Asked || open.contains(&version.id));
        let access = parts.live.access(&World::Live, person).await;
        let access = access.map_err(|_| Unclear(LIVE))?;
        Ok(Facts {
            person: person.clone(),
            access: access.ok_or(Unclear(LIVE))?,
            versions,
            updates,
        })
    }

    async fn page(&self, facts: &Facts) -> Result<Page, Unclear> {
        let page = self.page_of_their_own(facts).await?;
        self.with_joined(facts, page).await
    }

    async fn page_of_their_own(&self, facts: &Facts) -> Result<Page, Unclear> {
        let Some(wish) = facts.wish() else {
            return Ok(facts.page_of_the_app());
        };
        let page = self.page_about(facts, wish).await?;
        // For up to a minute, its row still calls a trial open that is over. By now there can be a newer wish.
        let is_newer = |latest: &&VersionRecord| !page.now.is_open() && latest.id != wish.id;
        match facts.latest().filter(is_newer) {
            Some(latest) => self.page_about(facts, latest).await,
            None => Ok(page),
        }
    }

    async fn page_about(&self, facts: &Facts, wish: &VersionRecord) -> Result<Page, Unclear> {
        let by_the_rows = facts.page_about(wish, None);
        if by_the_rows.is_ok() {
            return by_the_rows;
        }
        let parts = &self.parts;
        // A trial begins when the builder is done. In the other order, the two answers may not fit together.
        let tried = parts.trials.look(&facts.person, &wish.id).await;
        let look = parts.builder.look(&wish.id).await;
        let asks_if_okay = match &look {
            Ok(Look::Working { asks_if_okay, .. }) => *asks_if_okay,
            Ok(Look::Ended(End::Checked(checked))) => checked.asks_if_okay,
            Ok(Look::Ended(End::No(_))) | Err(_) => false,
        };
        let built = Built::from(look);
        let nobody_has_begun = Doing::Nothing;
        let is_in_line = matches!(built, Built::Working { doing, .. } if doing == nobody_has_begun);
        let before = if is_in_line {
            let mut open = parts.builder.waiting().await.map_err(no_ledger)?;
            // Whoever had trouble comes after this one.
            open.retain(|other| !parts.wishing.waits(other));
            facts.before(wish, &open)
        } else {
            0
        };
        let answers = Answers {
            built,
            tried,
            waits: parts.wishing.waits(&wish.id),
            before,
            asks_if_okay,
        };
        facts.page_about(wish, Some(&answers))
    }

    /// From our own database. Whoever has none that we can read has no role: a guess would build the wish for
    /// somebody else.
    async fn role(&self, person: &PersonId) -> Result<Role, Unclear> {
        let role = self.parts.live.role(&World::Live, person).await;
        role.map_err(|_| Unclear(LIVE))?.ok_or(Unclear(LIVE))
    }

    /// Nobody wanted to change anything, so the page may look again by itself.
    fn cant_show(&self, asks: &Asks<'_>, unclear: Unclear) -> Answer {
        if asks.place != Place::Manage {
            // Without a piece in the answer, the panel stays as it is.
            return self.parts.frame.manage_failed(&unclear);
        }
        tracing::error!(%unclear, "a page about wishes can't be shown");
        self.shows(asks, &Shows::CantShow)
    }

    fn shows(&self, asks: &Asks<'_>, shows: &Shows<'_>) -> Answer {
        self.made(shows, Some(asks), &self.number(), None)
    }

    /// `asks`: `None` for somebody of whom we don't know who they are. `number` is for the form for a wish.
    fn made(
        &self,
        shows: &Shows<'_>,
        asks: Option<&Asks<'_>>,
        number: &str,
        role: Option<Role>,
    ) -> Answer {
        if let Some(asks) = asks.filter(|asks| asks.place != Place::Manage) {
            return self.made_on_app(shows, asks, number);
        }
        self.around(asks, number, role, |around| {
            let mut page = words::page(shows, around);
            if let Some(asks) = asks {
                page.body += &self.to_others(asks);
            }
            self.parts.frame.manage_page(&page)
        })
    }

    /// What the words need besides, for this address.
    fn around<T>(
        &self,
        asks: Option<&Asks<'_>>,
        number: &str,
        role: Option<Role>,
        then: impl FnOnce(&Around<'_>) -> T,
    ) -> T {
        let Parts {
            frame,
            clock,
            has_ai,
            note,
            ..
        } = &self.parts;
        let bar = asks.map(|asks| frame.manage_bar(asks.session, asks.request.uri().path()));
        let field = |deed: &str| {
            let field = asks.map(|asks| frame.deed_field_at(asks.place, asks.session, deed));
            let view = asks.map_or("", |asks| asks.view);
            let view = (!view.is_empty()).then(|| hidden(VIEW, view));
            field.unwrap_or_default() + &view.unwrap_or_default()
        };
        let around = Around {
            bar: &bar.unwrap_or_default(),
            app: &frame.app_address(),
            trial: &frame.try_address(),
            role,
            now: clock.now(),
            has_ai: *has_ai,
            note: note.as_deref(),
            number,
            field: &field,
        };
        then(&around)
    }

    /// Each form for a wish has one of its own, so the same form counts once.
    fn number(&self) -> String {
        FormId::random(self.parts.ids.as_ref()).to_string()
    }
}

/// The cards count from 1, as the page has them. A number without a card counts as none.
fn card_at(cards: &[Card], number: u8) -> Option<&Card> {
    cards.get(usize::from(number).checked_sub(1)?)
}

const LIVE: &str = "the live database";

/// The log gets no more than who was silent: a reason can repeat a row.
fn no_ledger(_: LedgerError) -> Unclear {
    Unclear("the ledger")
}
