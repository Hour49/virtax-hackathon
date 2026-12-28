//! `/others` and `/sharing` on `manage`, and the two answers to a trial of somebody else's change (spec 13, "Pages").
//!
//! `Openings` decides everything and writes it down. Here is who asks, whether the button is ours, and what they read.
//! **In the class app only:** for an app package none of these pages is there.

use super::code::whole;
use super::slots::{Line, SEES, others, share};
use super::{
    BUILD, Deed, EPOCH, FAMILY, OPEN, OTHERS, SHARE, SHARING, STOP, TAKE_BACK, TRY, VERSION,
};
use crate::frame::{Frame, ManagePage, Says, TRIAL_NO, TRIAL_YES, escape};
use crate::manage::wishes::Wishes;
use crate::router::field;
use http::{Method, Request, Response};
use std::sync::Arc;
use yours_core::ids::{BuildHash, Epoch, FamilyId, Hash, VersionId};
use yours_core::ports::live::Session;
use yours_sharing::approval::Click;
use yours_sharing::joins::Stands;
use yours_sharing::opening::{NotOffered, NotOpened, Standing};
use yours_sharing::openings::{Entry, Openings, Problem, Trying, build_of};

const STYLE: &str = ".code{max-height:24rem;overflow:auto;padding:.75rem;border:1px solid var(--line);white-space:pre-wrap}";

type Answer = Response<Vec<u8>>;

pub struct SharedPages {
    pub frame: Arc<Frame>,
    pub openings: Arc<Openings>,
    /// Whoever starts a trial takes the same lock as a wish of theirs.
    pub wishes: Arc<Wishes>,
}

/// A request of somebody who is signed in.
struct Asks<'a> {
    request: &'a Request<Vec<u8>>,
    session: &'a Session,
}

impl Asks<'_> {
    fn sent(&self, name: &str) -> String {
        field(self.request.body(), name).unwrap_or_default()
    }

    /// `None`: it is no ID, so there is no such version.
    fn version(&self) -> Option<VersionId> {
        VersionId::new(self.sent(VERSION)).ok()
    }
}

/// What a button did: where the browser goes on, or what to say.
type Done = Result<&'static str, Box<Answer>>;

impl SharedPages {
    /// `None`: it is no page of these. `/trial/yes` and `/trial/no` are only for somebody who tries the change of somebody else.
    pub async fn answer(&self, request: &Request<Vec<u8>>, session: &Session) -> Option<Answer> {
        let asks = &Asks { request, session };
        let path = request.uri().path();
        let is_trial = [TRIAL_YES, TRIAL_NO].contains(&path);
        if !self.frame.is_school()
            || !(is_trial || is_below(path, OTHERS) || is_below(path, SHARING))
        {
            return None;
        }
        let done = match (request.method(), path) {
            (&Method::GET, TRIAL_YES | TRIAL_NO) => return self.question(asks, path).await,
            // Only our own form for this has an epoch in it.
            (&Method::POST, TRIAL_YES | TRIAL_NO) if asks.sent(EPOCH).is_empty() => return None,
            (&Method::POST, TRIAL_YES) => self.says(asks, true).await,
            (&Method::POST, TRIAL_NO) => self.says(asks, false).await,
            (&Method::GET, OTHERS) => return Some(self.others(asks).await),
            (&Method::GET, SHARE) => return Some(self.asks_to_share(asks).await),
            (&Method::POST, TRY) => self.starts(asks).await,
            (&Method::POST, SHARE) => self.shares(asks).await,
            (&Method::POST, STOP) => self.stops(asks).await,
            // For everybody else there is no such page, whatever they send.
            _ if is_below(path, SHARING) && !self.frame.is_owner(&session.person) => {
                return Some(self.frame.manage_has_no_such_page());
            }
            (&Method::GET, SHARING) => return Some(self.of_the_owner(asks).await),
            (&Method::POST, OPEN) => self.opens(asks).await,
            (&Method::POST, TAKE_BACK) => self.takes_back(asks).await,
            _ => return Some(self.frame.manage_has_no_such_page()),
        };
        Some(done.map_or_else(|answer| *answer, |to| self.frame.manage_goes_to(to)))
    }

    fn is_deed(&self, asks: &Asks<'_>, deed: &Deed<'_>) -> Result<(), Box<Answer>> {
        let deed = deed.to_string();
        self.frame.is_deed(asks.request, asks.session, &deed)
    }

    fn nothing(&self) -> Box<Answer> {
        Box::new(self.frame.manage_has_no_such_page())
    }

    async fn starts(&self, asks: &Asks<'_>) -> Done {
        let version = asks.version().ok_or_else(|| self.nothing())?;
        self.is_deed(asks, &Deed::Try(&version))?;
        let person = &asks.session.person;
        let _one_at_a_time = self.wishes.lock(person).await;
        let has_one = self.wishes.has_an_open_wish(person).await;
        if has_one.map_err(|unclear| Box::new(self.frame.manage_failed(&unclear)))? {
            let why = "You have a wish of your own that isn't done yet. Finish it first, then you can try this.";
            return Err(Box::new(self.sorry(asks, Says::NotPossible, why)));
        }
        let started = self.openings.start(person, &version).await;
        started.map_err(|problem| self.refused(asks, &problem))?;
        Ok(OTHERS)
    }

    async fn shares(&self, asks: &Asks<'_>) -> Done {
        let version = asks.version().ok_or_else(|| self.nothing())?;
        self.is_deed(asks, &Deed::Share(&version))?;
        let shared = self.openings.share(&asks.session.person, &version).await;
        shared.map_err(|problem| self.refused(asks, &problem))?;
        Ok(OTHERS)
    }

    async fn stops(&self, asks: &Asks<'_>) -> Done {
        let version = asks.version().ok_or_else(|| self.nothing())?;
        self.is_deed(asks, &Deed::Stop(&version))?;
        let stopped = self.openings.stop(&asks.session.person, &version).await;
        stopped.map_err(|problem| self.refused(asks, &problem))?;
        Ok(OTHERS)
    }

    /// The answer to the trial that the page showed: its epoch is in the deed.
    async fn says(&self, asks: &Asks<'_>, is_yes: bool) -> Done {
        let version = asks.version().ok_or_else(|| self.nothing())?;
        let epoch = asks.sent(EPOCH).parse::<u64>().ok();
        let epoch = epoch.and_then(|number| Epoch::try_from(number).ok());
        let epoch = epoch.ok_or_else(|| self.nothing())?;
        let person = &asks.session.person;
        let said = if is_yes {
            self.is_deed(asks, &Deed::Yes(&version, epoch))?;
            let _one_at_a_time = self.wishes.lock(person).await;
            self.openings.yes(person, &version, epoch).await
        } else {
            self.is_deed(asks, &Deed::No(&version, epoch))?;
            self.openings.no(person, &version, epoch).await
        };
        match said.map_err(|problem| self.refused(asks, &problem))? {
            Stands::Joined => Ok("/?app"),
            Stands::Ended => Ok(OTHERS),
        }
    }

    async fn opens(&self, asks: &Asks<'_>) -> Done {
        let family = FamilyId::new(asks.sent(FAMILY)).map_err(|_| self.nothing())?;
        let build = Hash::new(asks.sent(BUILD)).map_err(|_| self.nothing())?;
        let build = BuildHash(build);
        self.is_deed(asks, &Deed::Open(&family, &build))?;
        let by = asks.session.person.clone();
        let opened = self.openings.open(&Click { by, build }, &family).await;
        opened.map_err(|problem| self.refused(asks, &problem))?;
        Ok(SHARING)
    }

    async fn takes_back(&self, asks: &Asks<'_>) -> Done {
        let family = FamilyId::new(asks.sent(FAMILY)).map_err(|_| self.nothing())?;
        self.is_deed(asks, &Deed::TakeBack(&family))?;
        let person = &asks.session.person;
        let taken = self.openings.take_back(person, &family).await;
        taken.map_err(|problem| self.refused(asks, &problem))?;
        Ok(SHARING)
    }

    /// **Whoever may not know that a version is there reads the same as about one that isn't.**
    fn refused(&self, asks: &Asks<'_>, problem: &Problem) -> Box<Answer> {
        let (says, why) = match problem {
            Problem::NoSuchVersion
            | Problem::NotOffered(NotOffered::NotForThem)
            | Problem::NotOpened(NotOpened::NotAnOwner) => return self.nothing(),
            Problem::Later { why } => {
                tracing::warn!(%why, "a click about sharing did not work");
                (Says::Failed, problem.to_string())
            }
            Problem::NotOffered(NotOffered::Updating) => (Says::NotNow, problem.to_string()),
            Problem::NotOffered(NotOffered::SaidYes) => (
                Says::NotPossible,
                "You said yes to this change before. You find it under \"Which app do you use?\"."
                    .to_owned(),
            ),
            Problem::NotOffered(NotOffered::NotOpen) => (
                Says::NotPossible,
                "This change is not open to others any more.".to_owned(),
            ),
            Problem::NotOffered(NotOffered::Full) => (
                Says::NotPossible,
                "As many people as can use this change use it already.".to_owned(),
            ),
            Problem::NotOpened(NotOpened::OwnWish) => (
                Says::NotPossible,
                "You wished for this or used it, so somebody else has to look at it.".to_owned(),
            ),
            Problem::NotOpened(NotOpened::OtherBuild | NotOpened::NotWaiting) => (
                Says::NotPossible,
                "This page was too old, so nothing was changed. Look at it again.".to_owned(),
            ),
            Problem::CannotBeOffered
            | Problem::TakenBack
            | Problem::OtherTrial
            | Problem::TooManyRecords => (Says::NotPossible, problem.to_string()),
        };
        Box::new(self.sorry(asks, says, &why))
    }

    fn sorry(&self, asks: &Asks<'_>, says: Says, why: &str) -> Answer {
        let to = if is_below(asks.request.uri().path(), SHARING) {
            SHARING
        } else {
            OTHERS
        };
        let below = format!(
            "<p>{}</p><p><a class=\"button main\" href=\"{to}\">Look again</a></p>",
            escape(why)
        );
        self.page(asks, says, "That did not work", &below)
    }

    fn page(&self, asks: &Asks<'_>, says: Says, title: &str, below: &str) -> Answer {
        let bar = self
            .frame
            .manage_bar(asks.session, asks.request.uri().path());
        let page = ManagePage {
            says,
            title,
            body: format!("{bar}<main><h1>{}</h1>{below}</main>", escape(title)),
            again_after: None,
        };
        self.frame.manage_page_with(&page, STYLE)
    }

    /// What they try, what is open to them, and how their own change stands.
    async fn others(&self, asks: &Asks<'_>) -> Answer {
        match self.all_of_it(asks).await {
            Ok(below) => self.page(asks, Says::Fine, "Changes of others", &below),
            Err(answer) => *answer,
        }
    }

    async fn all_of_it(&self, asks: &Asks<'_>) -> Result<String, Box<Answer>> {
        let person = &asks.session.person;
        let refused = |problem: Problem| self.refused(asks, &problem);
        let failed = |unclear| Box::new(self.frame.manage_failed(&unclear));
        let field = |deed: &str| self.frame.deed_field(asks.session, deed);
        let mut below = String::new();
        if let Some(trying) = self.openings.trying(person).await.map_err(refused)? {
            below += &format!(
                "{}<p>You are trying it.</p><div class=\"act\"><a class=\"button main\" href=\"{}\">Try it</a>\
                 <a class=\"button\" href=\"{TRIAL_YES}\">Keep it</a><a class=\"button\" href=\"{TRIAL_NO}\">Remove it</a></div>",
                self.wished_for(&trying),
                escape(&self.frame.try_address())
            );
        } else if self.wishes.has_an_open_wish(person).await.map_err(failed)? {
            below += "<p>While a wish of your own isn't done, you can't try a change of somebody else.</p>";
        } else {
            let offers = self.openings.offers(person).await.map_err(refused)?;
            let lines: Vec<_> = offers
                .iter()
                .map(|offer| Line {
                    version: &offer.version,
                    made_by: self.frame.name_of(&offer.author),
                    words: &offer.words,
                })
                .collect();
            let none = "<p>Right now there is no change of somebody else that you can use.</p>";
            below += &others(&lines, &field).unwrap_or_else(|| none.to_owned());
        }
        let own = self.wishes.own_in_use(person).await.map_err(failed)?;
        if let Some(own) = own {
            let standing = self.openings.standing_of(&own).await.map_err(refused)?;
            if let Some(share) = share(&own.id, standing, &field) {
                below += &format!(
                    "<h2>Your change</h2><p dir=\"auto\">\"{}\"</p>{share}",
                    escape(own.words.as_str())
                );
            }
        }
        Ok(below)
    }

    fn wished_for(&self, trying: &Trying) -> String {
        format!(
            "<p><bdi>{}</bdi> wished for:</p><blockquote class=\"said wish\" tabindex=\"0\" dir=\"auto\" \
             aria-label=\"The wish\">{}</blockquote>",
            escape(self.frame.name_of(&trying.author)),
            escape(trying.words.as_str())
        )
    }

    /// "They will see your name and this sentence."
    async fn asks_to_share(&self, asks: &Asks<'_>) -> Answer {
        let query = asks.request.uri().query().unwrap_or_default();
        let version = field(query.as_bytes(), VERSION);
        let Some(version) = version.and_then(|version| VersionId::new(version).ok()) else {
            return *self.nothing();
        };
        let own = self.openings.own(&asks.session.person, &version).await;
        let own = match own {
            Ok(Some(own)) => own,
            Ok(None) => return *self.nothing(),
            Err(problem) => return *self.refused(asks, &problem),
        };
        let deed = Deed::Share(&version).to_string();
        let below = format!(
            "<p>They will see your name and this sentence:</p><p><bdi>{}</bdi></p>\
             <blockquote class=\"said wish\" tabindex=\"0\" dir=\"auto\" aria-label=\"Your wish\">{}</blockquote>\
             <p>Only people with the same role as you can use it, each in an app of their own. First somebody who runs this \
             app reads what the AI wrote and says yes. You can stop it at any time.</p>\
             <div class=\"act\"><form method=\"post\" action=\"{SHARE}\">{}\
             <input type=\"hidden\" name=\"{VERSION}\" value=\"{}\"><button class=\"main\">Let others use it too</button></form>\
             <a class=\"button\" href=\"{OTHERS}\">Leave it as it is</a></div>",
            escape(self.frame.name_of(&own.author)),
            escape(own.words.as_str()),
            self.frame.deed_field(asks.session, &deed),
            escape(version.as_str())
        );
        self.page(asks, Says::Fine, "Let others use it too?", &below)
    }

    /// "Keep it?" and "Remove it?" for the change of somebody else. `None`: they try none.
    async fn question(&self, asks: &Asks<'_>, path: &str) -> Option<Answer> {
        let trying = match self.openings.trying(&asks.session.person).await {
            Ok(trying) => trying?,
            Err(problem) => return Some(*self.refused(asks, &problem)),
        };
        let (version, epoch) = (&trying.version, trying.epoch);
        let (deed, title, says, button) = if path == TRIAL_YES {
            let says = format!(
                "<p>{SEES} From then on it can save and send in your name.</p><p>You can go back at any time.</p>"
            );
            let button = "<button class=\"main\">Keep it</button>";
            (Deed::Yes(version, epoch), "Keep this change?", says, button)
        } else {
            let says = "<p>What you saved while you tried it goes away too. Your own app stays as it is.</p>";
            let button = "<button>Just remove it</button>";
            (
                Deed::No(version, epoch),
                "Remove this change?",
                says.to_owned(),
                button,
            )
        };
        let below = format!(
            "{}{says}<div class=\"act\"><form method=\"post\" action=\"{path}\">{}\
             <input type=\"hidden\" name=\"{VERSION}\" value=\"{}\">\
             <input type=\"hidden\" name=\"{EPOCH}\" value=\"{}\">{button}</form>\
             <a class=\"button\" href=\"{}\">Try some more</a></div>",
            self.wished_for(&trying),
            self.frame.deed_field(asks.session, &deed.to_string()),
            escape(version.as_str()),
            u64::from(epoch),
            escape(&self.frame.try_address())
        );
        Some(self.page(asks, Says::Fine, title, &below))
    }

    async fn of_the_owner(&self, asks: &Asks<'_>) -> Answer {
        let entries = match self.openings.list(&asks.session.person).await {
            Ok(entries) => entries,
            Err(problem) => return *self.refused(asks, &problem),
        };
        let lines: String = entries
            .iter()
            .map(|entry| self.entry(asks, entry))
            .collect();
        let below = if lines.is_empty() {
            "<p>Nobody has offered a change to others.</p>".to_owned()
        } else {
            lines
        };
        self.page(asks, Says::Fine, "Changes for others", &below)
    }

    /// **The button stands only below the whole code,** and it is for exactly this build.
    fn entry(&self, asks: &Asks<'_>, entry: &Entry) -> String {
        let form = |to: &str, deed: &Deed<'_>, more: &str, button: &str| {
            format!(
                "<form method=\"post\" action=\"{to}\">{}<input type=\"hidden\" name=\"{FAMILY}\" value=\"{}\">{more}{button}</form>",
                self.frame.deed_field(asks.session, &deed.to_string()),
                escape(entry.family.as_str())
            )
        };
        let stands = match entry.standing {
            Standing::NotOffered => "Its author has stopped offering it.",
            Standing::Waiting if entry.version.is_some() => "It waits for somebody to read it.",
            Standing::Waiting => "It has no version for the app of now, so nobody new gets it.",
            Standing::Open => "It is open to others.",
            Standing::TakenBack => "It was taken back.",
        };
        let build = entry
            .version
            .as_ref()
            .and_then(|version| version.build.as_ref());
        let code = build.map(|build| whole(&build.change)).unwrap_or_default();
        let open = build_of(entry).filter(|_| entry.standing == Standing::Waiting);
        let open = open.map(|build| {
            let more = format!(
                "<input type=\"hidden\" name=\"{BUILD}\" value=\"{}\">",
                escape(build.0.as_str())
            );
            let deed = Deed::Open(&entry.family, build);
            form(
                OPEN,
                &deed,
                &more,
                "<button class=\"main\">Open it</button>",
            )
        });
        let back = (entry.standing != Standing::TakenBack).then(|| {
            let deed = Deed::TakeBack(&entry.family);
            form(TAKE_BACK, &deed, "", "<button>Take it back</button>")
        });
        format!(
            "<section><h2>{}</h2><p dir=\"auto\">\"{}\"</p><p>{stands} {}</p>{code}\
             <p>If you take it back, everybody but its author gets the normal app. That is for ever.</p>\
             <div class=\"act\">{}{}</div></section>",
            escape(self.frame.name_of(&entry.author)),
            escape(entry.words.as_str()),
            how_many(entry),
            open.unwrap_or_default(),
            back.unwrap_or_default(),
        )
    }
}

fn how_many(entry: &Entry) -> String {
    let people = |number| match number {
        1 => "1 other person uses".to_owned(),
        more => format!("{more} other people use"),
    };
    let unread = match entry.unread_by {
        0 => String::new(),
        1 => " 1 of them uses a build that you haven't read.".to_owned(),
        more => format!(" {more} of them use a build that you haven't read."),
    };
    format!("{} it.{unread}", people(entry.used_by))
}

/// `/others` and `/others/try`, and not `/otherwise`.
fn is_below(path: &str, page: &str) -> bool {
    path.strip_prefix(page)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
}
