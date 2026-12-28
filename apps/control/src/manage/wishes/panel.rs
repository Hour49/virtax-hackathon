//! The answers of the widget on `app` and `try` (spec 12). **The decisions are those of the pages on `manage`:** what may be
//! done, and when, is in `forms` and `stands`. Here is only what another address has to answer.

mod others;

use super::forms::{Decision, Taken, only_seen, plain_lines};
use super::place::Spotted;
use super::stands::Now;
use super::widget::others::Places;
use super::widget::{self, AGAIN, BECAUSE, Keep, LIST, POINT, POINTED, Piece, THEN, Ways};
use super::words::{Around, Shows, WORDS, says};
use super::{Answer, Asks, THE_APP, USE, VIEW, WISH, Wishes, card_at};
use crate::frame::{Frame, Place, Says, TRIAL_NO, TRIAL_YES};
use crate::manage::shared::{EPOCH, STOP, TRY};
use crate::router::{InFrame, PointedAt, Show, field};
use crate::shell::site::{Answered, NoAnswer, Site};
use http::request::Parts as Head;
use http::{Method, Request, Response};
use std::sync::Arc;
use yours_core::ids::VersionId;
use yours_core::secret::Secret;
use yours_core::serves::AppVersion;
use yours_core::version::WishWords;
use yours_wishes::accept::{Problem, Stands};

/// `app.<host>` or `try.<host>`: our page around the app, and the addresses of the widget.
pub struct AroundTheApp {
    pub frame: Arc<Frame>,
    pub wishes: Arc<Wishes>,
    pub place: Place,
}

impl Site for AroundTheApp {
    fn answer<'a>(&'a self, request: Request<Vec<u8>>) -> Answered<'a> {
        Box::pin(async move {
            let at = (request.method(), request.uri().path());
            if !is_of_the_widget(self.place, at) {
                return self.frame.answer(request).await;
            }
            match self.frame.widget_session(&request, self.place).await {
                Ok(session) => {
                    let of_the_frame = if request.method() == Method::GET {
                        request.uri().query().unwrap_or_default().as_bytes()
                    } else {
                        request.body()
                    };
                    let view = field(of_the_frame, VIEW).unwrap_or_default();
                    let asks = Asks {
                        request: &request,
                        session: &session,
                        place: self.place,
                        view: &view,
                        spotted: Spotted::Nothing,
                        can_point: self.place == Place::App && self.frame.has_page(&session, &view),
                    };
                    self.wishes.in_the_panel(asks).await
                }
                Err(answer) => *answer,
            }
        })
    }

    fn in_place_of_an_answer(&self, head: &Head, why: NoAnswer) -> Response<Vec<u8>> {
        self.frame.in_place_of_an_answer(head, why)
    }
}

/// **Each address takes only its own buttons.** Everything else goes on to our page around the app, which has no such address.
fn is_of_the_widget(place: Place, at: (&Method, &str)) -> bool {
    match place {
        Place::App => [
            (&Method::GET, WISH),
            (&Method::POST, WISH),
            (&Method::POST, USE),
            (&Method::POST, TRY),
            (&Method::POST, STOP),
        ]
        .contains(&at),
        Place::Try => [
            (&Method::GET, WISH),
            (&Method::POST, TRIAL_YES),
            (&Method::POST, TRIAL_NO),
        ]
        .contains(&at),
        Place::Manage => false,
    }
}

fn is(version: &AppVersion, wish: &VersionId) -> bool {
    matches!(version, AppVersion::Wish(one) if one == wish)
}

/// **The one rule for "Keep it",** also for the change of somebody else.
fn keep_of(frame: &InFrame, version: &VersionId) -> Keep {
    match is(&frame.displayed, version) {
        true if frame.has_shown => Keep::Now,
        true => Keep::NotYet,
        false => Keep::Never,
    }
}

/// Everything else in the panel ends it. A form that is refused comes again as the note, and then they can still click another place.
fn is_pointing(asks: &Asks<'_>) -> bool {
    let is_form = asks.request.method() == Method::POST;
    is_form || asks.query(POINT).is_some() || asks.query(POINTED).is_some()
}

fn ways_of<'a>(asks: &'a Asks<'_>, manage: &'a str) -> Ways<'a> {
    Ways {
        manage,
        view: asks.view,
        spot: asks.spotted.spot(),
        can_point: asks.can_point,
    }
}

impl Wishes {
    /// Only for what `is_of_the_widget` let through. **The panel is always about the app in the frame beside it.** If that one is
    /// another person's or from before a restart, nothing here is done, also with a right ID.
    async fn in_the_panel(&self, mut asks: Asks<'_>) -> Answer {
        if asks.request.method() == Method::POST && !self.is_from_here(&asks) {
            return *self.parts.frame.wrong_form();
        }
        let Some(frame) = self.beside(&asks) else {
            return self.stale(&asks, false);
        };
        if asks.place == Place::App && !is_pointing(&asks) {
            self.parts.frame.ends_pointing(asks.session, asks.view);
        }
        asks.spotted = self.spotted(&asks).await;
        let asks = &asks;
        match (asks.request.method(), asks.request.uri().path()) {
            (&Method::POST, WISH) => self.wish(asks).await,
            (&Method::POST, USE) => self.use_app(asks).await,
            // For an app package these are not there (spec 13).
            (&Method::POST, TRY | STOP) if !self.parts.frame.is_school() => {
                self.parts.frame.manage_has_no_such_page()
            }
            (&Method::POST, TRY) => self.tries_anothers(asks).await,
            (&Method::POST, STOP) => self.stops_sharing(asks).await,
            // Only the form for the change of somebody else has an epoch in it.
            (&Method::POST, at @ (TRIAL_YES | TRIAL_NO)) if !asks.sent(EPOCH).is_empty() => {
                self.answers_anothers(asks, &frame, at == TRIAL_YES).await
            }
            (&Method::POST, TRIAL_YES) => self.keeps(asks, &frame).await,
            (&Method::POST, TRIAL_NO) => self.says_no(asks, &frame).await,
            _ if asks.place == Place::Try => self.trial_now(asks, &frame, None).await,
            _ if asks.query(LIST).is_some() => self.list(asks).await,
            _ if asks.query(POINT).is_some() => self.point(asks).await,
            _ if asks.query(POINTED).is_some() => self.pointed(asks).await,
            _ => self.wish_now(asks, None).await,
        }
    }

    /// What stands in the frame, if it is one that this address shows, for this session.
    fn beside(&self, asks: &Asks<'_>) -> Option<InFrame> {
        let frame = self.parts.frame.in_frame(asks.session, asks.view)?;
        let is_on_try = frame.show == Show::Trial;
        (is_on_try == (asks.place == Place::Try)).then_some(frame)
    }

    /// `is_another_tried`: then `try` has something else to show, and the script opens it.
    fn stale(&self, asks: &Asks<'_>, is_another_tried: bool) -> Answer {
        let (mut typed, mut says) = (String::new(), Says::Fine);
        if asks.request.method() == Method::POST {
            says = Says::NotPossible;
            typed = field(asks.request.body(), WORDS).unwrap_or_else(|| asks.sent(BECAUSE));
        }
        let piece = widget::stale(&typed).says(says);
        // To open the page anew would take their words away.
        let piece = if is_another_tried && typed.is_empty() {
            piece.opens_try()
        } else {
            piece
        };
        self.parts.frame.widget_answer(piece.says, piece.markup())
    }

    fn piece(
        &self,
        asks: &Asks<'_>,
        number: &str,
        piece: impl FnOnce(&Around<'_>) -> Piece,
    ) -> Answer {
        let piece = self.around(Some(asks), number, None, piece);
        self.parts.frame.widget_answer(piece.says, piece.markup())
    }

    /// What `made` shows on `manage`, for the panel on `app`.
    pub(super) fn made_on_app(&self, shows: &Shows<'_>, asks: &Asks<'_>, number: &str) -> Answer {
        let manage = self.parts.frame.manage_address();
        let ways = ways_of(asks, &manage);
        let places = Places::default();
        self.piece(asks, number, |around| {
            widget::on_app(shows, ways, &places, around)
        })
    }

    /// After a form on `app` that worked. `to` is where `manage` goes on.
    pub(super) async fn goes_on(&self, asks: &Asks<'_>, to: &str) -> Answer {
        if asks.place == Place::Manage {
            return self.parts.frame.manage_goes_to(to);
        }
        self.parts.frame.ends_pointing(asks.session, asks.view);
        if to != THE_APP {
            return self.wish_now(asks, None).await;
        }
        let page = match self.facts(asks.person()).await {
            Ok(facts) => facts.page_of_the_app(),
            Err(unclear) => return self.parts.frame.manage_failed(&unclear),
        };
        let shows = Shows::OnlyTheApp { page: &page };
        let manage = self.parts.frame.manage_address();
        let ways = ways_of(asks, &manage);
        // The app in the frame is the one of before.
        self.piece(asks, &self.number(), |around| {
            widget::on_app(&shows, ways, &Places::default(), around).goes()
        })
    }

    /// "Choose from a list". Without one, the field is still there, and they can write what they mean.
    async fn list(&self, asks: &Asks<'_>) -> Answer {
        if let Some(answer) = self.needs_no_place(asks).await {
            return answer;
        }
        match self.places(asks).await {
            Ok(spots) => self.piece(asks, "", |_| widget::list(&spots, asks.view)),
            Err(why) => {
                self.wish_now(asks, Some((Says::Fine, widget::no_list(why))))
                    .await
            }
        }
    }

    /// A wish that is open needs no place any more, and then nobody has to wait for the page. And while they try the change of somebody
    /// else, there is no form.
    async fn needs_no_place(&self, asks: &Asks<'_>) -> Option<Answer> {
        match self.anothers(asks).await {
            Ok(Some(trying)) => return Some(self.is_ready(asks, &trying)),
            Ok(None) => {}
            Err(unclear) => return Some(self.cant_show(asks, unclear)),
        }
        match self.stands(asks.person()).await {
            Ok(page) if page.now.is_open() => Some(self.wish_now(asks, None).await),
            Ok(_) => None,
            Err(unclear) => Some(self.cant_show(asks, unclear)),
        }
    }

    /// "Show us the place": our script opens the second frame with the code in this answer.
    async fn point(&self, asks: &Asks<'_>) -> Answer {
        if let Some(answer) = self.needs_no_place(asks).await {
            return answer;
        }
        match self.points(asks).await {
            Ok(code) => self.points_now(asks, Some(code)),
            Err(why) => {
                self.wish_now(asks, Some((Says::Fine, widget::no_list(why))))
                    .await
            }
        }
    }

    /// The second frame has loaded something. If a place was clicked, `spotted` has found it, and the note is there.
    async fn pointed(&self, asks: &Asks<'_>) -> Answer {
        let frame = &self.parts.frame;
        match frame.pointed(asks.session, asks.view) {
            Some(PointedAt::Nothing) => match self.needs_no_place(asks).await {
                Some(answer) => answer,
                None => self.points_now(asks, None),
            },
            Some(PointedAt::Place { .. }) | None => self.wish_now(asks, None).await,
        }
    }

    fn points_now(&self, asks: &Asks<'_>, code: Option<Secret<String>>) -> Answer {
        let manage = self.parts.frame.manage_address();
        self.piece(asks, "", |_| widget::point(code, ways_of(asks, &manage)))
    }

    /// `GET /wish` on `app`. `why`: what they asked for did not work.
    async fn wish_now(&self, asks: &Asks<'_>, why: Option<(Says, &str)>) -> Answer {
        match self.anothers(asks).await {
            Ok(Some(trying)) => return self.is_ready(asks, &trying),
            Ok(None) => {}
            Err(unclear) => return self.cant_show(asks, unclear),
        }
        let facts = match self.facts(asks.person()).await {
            Ok(facts) => facts,
            Err(unclear) => return self.cant_show(asks, unclear),
        };
        let page = match self.page(&facts).await {
            Ok(page) => self.with_an_earlier_one(&facts, page, asks).await,
            Err(unclear) => Err(unclear),
        };
        let page = match page {
            Ok(page) => page,
            Err(unclear) => return self.cant_show(asks, unclear),
        };
        let for_others = match self.for_others(asks, &page).await {
            Ok(for_others) => for_others,
            Err(unclear) => return self.cant_show(asks, unclear),
        };
        let is_kept = asks.query("kept").is_some() && matches!(page.now, Now::Own { .. });
        let (frame, person) = (&self.parts.frame, asks.person());
        let wish = facts.wish().map(|wish| &wish.id);
        let headers = asks.request.headers();
        let was_read = wish.is_some_and(|wish| frame.was_read(headers, person, wish));
        let shows = Shows::First {
            page: &page,
            still: false,
            problem: None,
        };
        let manage = frame.manage_address();
        let ways = ways_of(asks, &manage);
        let mut answer = self.piece(asks, &self.number(), |around| {
            if is_kept {
                return widget::kept();
            }
            let places = self.beside_the_form(&for_others, ways, around);
            let piece = widget::on_app(&shows, ways, &places, around).unless_read(was_read);
            match why {
                Some(why) => piece.because(why),
                None => piece,
            }
        });
        if let (Some(wish), Some(_)) = (wish, asks.query("read")) {
            frame.remember_read(&mut answer, person, wish);
        }
        answer
    }

    /// `GET /wish` on `try`. `why`: their yes did not work.
    async fn trial_now(&self, asks: &Asks<'_>, frame: &InFrame, why: Option<&Problem>) -> Answer {
        match self.anothers(asks).await {
            Ok(Some(it)) => return self.trial_of_anothers(asks, frame, &it, None),
            Ok(None) => {}
            Err(unclear) => return self.cant_show(asks, unclear),
        }
        let page = match self.stands(asks.person()).await {
            Ok(page) => page,
            Err(unclear) => return self.cant_show(asks, unclear),
        };
        let manage = self.parts.frame.manage_address();
        let ways = ways_of(asks, &manage);
        let Now::Ready { words, trying, .. } = &page.now else {
            return self.piece(asks, "", widget::nothing_to_try);
        };
        if !is(&frame.version, &trying.wish) {
            return self.stale(asks, true);
        }
        if asks.query("no").is_none() {
            let look = self.parts.frame.where_to_look(&trying.wish).await;
            let can_keep = keep_of(frame, &trying.wish);
            return self.piece(asks, "", |around| {
                let piece = widget::trying(words, trying, &look, can_keep, ways, around);
                match why {
                    Some(why) => piece.because((says(Some(why)), &why.to_string())),
                    None => piece,
                }
            });
        }
        self.piece(asks, "", |around| {
            let card = asks
                .card()
                .and_then(|number| card_at(&trying.cards, number));
            let typed = card.map_or("", |card| card.as_str());
            widget::no_because(&trying.wish, typed, None, ways, around)
        })
    }

    /// "Keep it", at once. The first answer counts. **Nobody keeps what doesn't stand beside the button.**
    async fn keeps(&self, asks: &Asks<'_>, frame: &InFrame) -> Answer {
        let wish = match self.is_decided_about(asks, Decision::Yes) {
            Ok(wish) => wish,
            Err(answer) => return answer,
        };
        if keep_of(frame, &wish) != Keep::Now {
            return self.stale(asks, self.is_another_tried(asks, frame).await);
        }
        // The frame can still have a page of it from before.
        match self.parts.ledger.version(&wish).await {
            Ok(Some(row)) if row.cannot_start => return self.stale(asks, false),
            Ok(_) => {}
            Err(error) => return self.parts.frame.manage_failed(&error),
        }
        match self.parts.trials.yes(asks.person(), &wish).await {
            Ok(Stands::Accepted) => self.piece(asks, "", |_| widget::kept().goes()),
            Err(Problem::NoSuchWish) => self.parts.frame.manage_has_no_such_page(),
            Err(why @ (Problem::Updating | Problem::TooManyRecords | Problem::Later { .. })) => {
                tracing::warn!(%wish, "a yes in the widget did not work");
                self.trial_now(asks, frame, Some(&why)).await
            }
            // It had ended before.
            Ok(Stands::Ended | Stands::Trying(_))
            | Err(Problem::Changed | Problem::Owner { .. } | Problem::OtherTrial) => {
                self.trial_now(asks, frame, None).await
            }
        }
    }

    /// Two tabs, and in the other one they have decided about this one already.
    async fn is_another_tried(&self, asks: &Asks<'_>, frame: &InFrame) -> bool {
        let page = self.stands(asks.person()).await;
        page.is_ok_and(|page| {
            matches!(&page.now, Now::Ready { trying, .. } if !is(&frame.version, &trying.wish))
        })
    }

    /// "Just remove it", and "Send, and build it again".
    async fn says_no(&self, asks: &Asks<'_>, frame: &InFrame) -> Answer {
        let wish = match self.is_decided_about(asks, Decision::No) {
            Ok(wish) => wish,
            Err(answer) => return answer,
        };
        // The version can be one that can't start, and then the frame has the normal app. They can say no to it all the same.
        let is_another_tried = self.is_another_tried(asks, frame).await;
        if is_another_tried || !is(&frame.version, &wish) {
            return self.stale(asks, is_another_tried);
        }
        if asks.sent(THEN) == AGAIN {
            return self.asks_again(asks, &wish).await;
        }
        match self.parts.trials.no(asks.person(), &wish).await {
            Ok(Stands::Ended) => self.piece(asks, "", |_| widget::removed().goes()),
            Err(Problem::NoSuchWish) => self.parts.frame.manage_has_no_such_page(),
            Err(why @ (Problem::Updating | Problem::TooManyRecords | Problem::Later { .. })) => {
                self.no_again(
                    asks,
                    &wish,
                    &asks.sent(BECAUSE),
                    (Says::Failed, &why.to_string()),
                )
            }
            Ok(Stands::Accepted | Stands::Trying(_))
            | Err(Problem::Changed | Problem::Owner { .. } | Problem::OtherTrial) => {
                self.trial_now(asks, frame, None).await
            }
        }
    }

    /// The question comes once more, with what they typed.
    fn no_again(
        &self,
        asks: &Asks<'_>,
        wish: &VersionId,
        typed: &str,
        why: (Says, &str),
    ) -> Answer {
        let manage = self.parts.frame.manage_address();
        self.piece(asks, "", |around| {
            widget::no_because(wish, typed, Some(why), ways_of(asks, &manage), around)
        })
    }

    /// The trial ends and a new wish begins, from the old words and what the person says about them. **Everything about the
    /// new one is looked at before the old one ends.** What still goes wrong after that gives the whole text back.
    ///
    /// The number of the new wish follows from the old one. So the same text counts once, also if we stopped in between.
    async fn asks_again(&self, asks: &Asks<'_>, wish: &VersionId) -> Answer {
        // Only the form that comes after a trial has the whole text in it.
        let sent_whole = field(asks.request.body(), WORDS);
        let is_whole = sent_whole.is_some();
        let sent = sent_whole.unwrap_or_else(|| asks.sent(BECAUSE));
        let typed = &only_seen(&sent);
        let refused = |says, why: &str| match is_whole {
            true => self.piece(asks, "", |around| {
                widget::whole(wish, typed, (says, why), around)
            }),
            false => self.no_again(asks, wish, typed, (says, why)),
        };
        let facts = match self.facts(asks.person()).await {
            Ok(facts) => facts,
            Err(unclear) => {
                tracing::error!(%unclear, "a no in the widget can't be looked at");
                return refused(
                    Says::Failed,
                    "Something went wrong on our side. Please send it again.",
                );
            }
        };
        let Some(old) = facts.mine().find(|one| one.id == *wish) else {
            return self.parts.frame.manage_has_no_such_page();
        };
        if *typed != sent {
            return refused(Says::NotUnderstood, widget::UNSEEN);
        }
        if typed.trim().is_empty() {
            return refused(Says::NotUnderstood, widget::SAY_WHAT);
        }
        let typed_lines = plain_lines(typed);
        let text = match is_whole {
            true => typed_lines,
            false => widget::not_like_this(old.words.as_str(), &typed_lines),
        };
        let Ok(words) = WishWords::new(text) else {
            return refused(Says::NotUnderstood, widget::TOO_LONG);
        };
        if !self.parts.has_ai {
            return refused(Says::NotPossible, widget::NO_AI);
        }
        if let Some(why) = facts.not_here() {
            return refused(Says::NotPossible, widget::not_here_says(why));
        }
        match self.parts.trials.no(asks.person(), wish).await {
            // Also if it had ended before anybody could try it.
            Ok(Stands::Ended)
            | Err(Problem::Changed | Problem::Owner { .. } | Problem::OtherTrial) => {
                self.sends_again(asks, wish, words).await
            }
            Ok(Stands::Accepted | Stands::Trying(_)) => {
                refused(Says::NotPossible, widget::YES_BEFORE)
            }
            Err(Problem::NoSuchWish) => self.parts.frame.manage_has_no_such_page(),
            Err(why @ (Problem::Updating | Problem::TooManyRecords | Problem::Later { .. })) => {
                refused(Says::Failed, &why.to_string())
            }
        }
    }

    async fn sends_again(&self, asks: &Asks<'_>, wish: &VersionId, words: WishWords) -> Answer {
        let why = match self
            .take(asks.person(), &format!("no {wish}"), words.clone())
            .await
        {
            Ok(Taken::Yes) => {
                self.parts.wishing.wake();
                return self.piece(asks, "", |_| widget::sent_again(&words).goes());
            }
            Ok(Taken::OneIsOpen) => (Says::NotPossible, widget::ONE_AT_A_TIME),
            Ok(Taken::NotHere(why)) => (Says::NotPossible, widget::not_here_says(why)),
            Ok(Taken::NoAi) => (Says::NotPossible, widget::NO_AI),
            Err(unclear) => {
                tracing::error!(%unclear, "nobody knows if a wish was written down");
                (Says::Failed, widget::NO_ANSWER)
            }
        };
        self.piece(asks, "", |around| {
            widget::whole(wish, words.as_str(), why, around)
        })
    }
}
