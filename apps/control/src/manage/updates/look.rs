//! The owner looks at the two pages of a question side by side, and answers (spec 03, "Two pages side by side").

use super::have_read;
use super::shown::{Address, SANDBOX, Side, Which};
use super::words::{self, PROVES_NOTHING, Refusal, doubt_about, open_questions, wish};
use super::{
    FINE, FINE_UNSEEN, IN_PIECES, LOOK, NO_PAGE, NOT_FINE, NOT_SHOWN, OR_IN_PIECES, Rows, UPDATES,
    UpdatePages, VERSION, Versions, WHAT_ELSE, YES_UNSEEN,
};
use crate::frame::{ManagePage, Says, escape};
use crate::router::field;
use http::{Request, Response};
use yours_core::ids::VersionId;
use yours_core::ports::kept_pages::Differs;
use yours_core::ports::live::Session;
use yours_core::version::UpdateRecord;
use yours_updates::plan::{Doubt, MOST_TRIES};
use yours_updates::run::{NotDone, OwnerSays, Question};

const STYLE: &str = include_str!("look.css");

/// Where the owner sees the pages of this version.
pub(super) fn link(version: &VersionId) -> String {
    escape(&format!("{LOOK}?{VERSION}={version}"))
}

/// An answer about this version is wanted, also while something else runs.
struct Asked<'a> {
    update: &'a UpdateRecord,
    question: Question,
}

impl Asked<'_> {
    /// It names the build, so an answer counts only for what was shown.
    fn deed(&self, button: &str) -> String {
        let Question { version, build, .. } = &self.question;
        format!("{button} {} {version} {}", self.update.id, build.0)
    }
}

impl UpdatePages {
    /// `None`: nothing is asked about it.
    async fn asked<'a>(
        &self,
        rows: &'a Rows,
        version: Option<&str>,
    ) -> Result<Option<Asked<'a>>, NotDone> {
        let Some((update, version)) = rows.open().zip(version) else {
            return Ok(None);
        };
        let standing = self.outside.work.standing();
        let results = self.outside.results.results(update).await;
        // The run knows a question that it waits for, also without the results.
        let stands = results.as_deref().unwrap_or(&[]);
        let open = open_questions(update, &standing, stands).into_iter();
        // What the owner only reads has no pages, and stands on the page of the update.
        let open = open.filter(|one| one.doubt(update) != Doubt::NobodySaw);
        let mut questions = open.map(|one| one.question);
        let question = questions.find(|one| one.version.as_str() == version);
        match (question, results) {
            (Some(question), results) => {
                if let Err(error) = results {
                    tracing::warn!(%error, "the results of an update can't be read");
                }
                Ok(Some(Asked { update, question }))
            }
            (None, Ok(_)) => Ok(None),
            (None, Err(error)) => Err(error),
        }
    }

    /// In place of a page that can be there: nobody knows now whether something is asked.
    pub(super) fn not_read(
        &self,
        session: &Session,
        version: Option<&str>,
        error: &NotDone,
        text: &str,
    ) -> Response<Vec<u8>> {
        tracing::error!(%error, "the results of an update can't be read");
        let version = version.and_then(|version| VersionId::new(version).ok());
        let link = version.map_or_else(String::new, |version| {
            let link = link(&version);
            format!("<p><a href=\"{link}\">Open the question again</a></p>")
        });
        let main = format!("<p>{text}</p>{link}");
        self.says(session, Says::Failed, "One moment", &main, None)
    }

    pub(super) async fn look(
        &self,
        request: &Request<Vec<u8>>,
        session: &Session,
        rows: &Rows,
    ) -> Response<Vec<u8>> {
        let frame = &self.outside.frame;
        let query = request.uri().query().unwrap_or_default();
        let version = field(query.as_bytes(), VERSION);
        let asked = match self.asked(rows, version.as_deref()).await {
            Ok(Some(asked)) => asked,
            Ok(None) => return frame.manage_has_no_such_page(),
            Err(error) => {
                let text = "We can't read this question now. Please try again in a moment.";
                return self.not_read(session, version.as_deref(), &error, text);
            }
        };
        let differs = self.differs(&asked).await;
        let versions = self.outside.ledger.versions().await;
        let versions = versions
            .map_err(|error| tracing::warn!(%error, "the words of a wish can't be read"))
            .map(|rows| Versions {
                stands: vec![],
                rows,
            });
        let words = wish(&asked.question.version, versions.as_ref().ok());
        let doubt = doubt_about(asked.update, &asked.question.version);
        let (shown, frames) = match doubt {
            Doubt::Check | Doubt::NobodySaw => (format!("<p>{NO_PAGE}</p>"), vec![]),
            Doubt::Page | Doubt::CheckAndPage => self.pairs(&asked, &differs),
        };
        let Texts {
            title,
            why,
            yes,
            no,
        } = texts(doubt, differs.in_pieces);
        let answers = [the_yes(doubt, &differs, yes), (NOT_FINE, no)].map(|(action, text)| {
            let id = frame.deed_field(session, &asked.deed(action));
            let version = escape(asked.question.version.as_str());
            format!(
                "<form method=\"post\" action=\"{action}\">{id}<input type=\"hidden\" name=\"{VERSION}\" \
                 value=\"{version}\"><button>{text}</button></form>"
            )
        });
        let body = format!(
            "{}<main><p><a href=\"{UPDATES}\">Back to the update</a></p><h1>{title}</h1>\
             <blockquote class=\"said wish\" dir=\"auto\">{words}</blockquote>\
             <p>{why}</p>{}{shown}{}\
             <div class=\"act\">{}</div><p>{}</p></main>",
            frame.manage_bar(session, LOOK),
            have_read::step_of(asked.update, &asked.question.version),
            left_out(&differs.left_out),
            answers.concat(),
            after_a_no(&asked, doubt)
        );
        let page = ManagePage {
            says: Says::Fine,
            title,
            body,
            // It would throw away the place that somebody has scrolled to.
            again_after: None,
        };
        frame.manage_page_around(&page, STYLE, &frames)
    }

    /// Without a pair if there is nothing for this build, or if it can't be read. Nobody knows then if a list is read in
    /// pieces, so it counts as if one were. The owner can answer all the same: the update must not wait for something
    /// that nobody has any more.
    async fn differs(&self, asked: &Asked<'_>) -> Differs {
        let Question { version, build, .. } = &asked.question;
        let kept = self.outside.kept.kept(&asked.update.id, version).await;
        let kept = kept.unwrap_or_else(|error| {
            tracing::error!(%error, "the kept pages can't be read");
            None
        });
        let kept = kept.filter(|kept| kept.build == *build);
        let unknown = || Differs {
            in_pieces: true,
            ..Differs::default()
        };
        kept.map_or_else(unknown, |kept| kept.differs)
    }

    /// The markup, and the addresses that its frames show.
    fn pairs(&self, asked: &Asked<'_>, differs: &Differs) -> (String, Vec<String>) {
        if differs.pairs.is_empty() {
            let why = "They are too large, or they are not there any more, or we can't read them now. You can \
                       still answer.";
            return (
                format!("<p class=\"problem\">{NOT_SHOWN} {why}</p>"),
                vec![],
            );
        }
        let mut shown =
            "<p class=\"quiet\">You see the pages without the app's pictures, and without what a \
                         script would do. Nothing in them can be used. If a frame stays empty, load \
                         this page again.</p>"
                .to_owned();
        let mut frames = Vec::new();
        for (number, pair) in differs.pairs.iter().enumerate() {
            let place = escape(&pair.place);
            let [old, new] = [
                (Side::Old, "Now", "what people use"),
                (Side::New, "After the update", "what they would get"),
            ]
            .map(|(side, name, what)| {
                let Address { origin, enter } = self.outside.shown.address(Which {
                    update: asked.update.id.clone(),
                    version: asked.question.version.clone(),
                    build: asked.question.build.clone(),
                    pair: number,
                    side,
                });
                let address = escape(&format!("{origin}{}", enter.expose()));
                frames.push(origin);
                format!(
                    "<figure><figcaption><strong>{name}</strong>, {what}</figcaption><iframe \
                     title=\"{name}: {place}\" sandbox=\"{SANDBOX}\" src=\"{address}\"></iframe></figure>"
                )
            });
            let says = pair.in_pieces.then(|| format!("<p>{IN_PIECES}</p>"));
            let says = says.unwrap_or_default();
            shown += &format!(
                "<section><h2>{place}</h2>{says}<div class=\"pair\">{old}{new}</div></section>"
            );
        }
        (shown, frames)
    }

    pub(super) async fn answers(
        &self,
        request: &Request<Vec<u8>>,
        session: &Session,
        rows: &Rows,
        button: &str,
    ) -> Response<Vec<u8>> {
        let frame = &self.outside.frame;
        let version = field(request.body(), VERSION);
        let asked = match self.asked(rows, version.as_deref()).await {
            Ok(asked) => asked,
            // Before the form is looked at: it names the build, and we don't know that now.
            Err(error) => {
                let text = "We can't read this question now, so nothing was changed. Please answer again in a \
                            moment.";
                return self.not_read(session, version.as_deref(), &error, text);
            }
        };
        let deed = asked.as_ref().map(|asked| asked.deed(button));
        // Without a question, nobody has a form for it.
        let deed = deed.unwrap_or_else(|| format!("{button} nothing"));
        if let Err(answer) = frame.is_deed(request, session, &deed) {
            return *answer;
        }
        let Some(Asked { question, .. }) = asked else {
            return frame.manage_has_no_such_page();
        };
        let answer = OwnerSays {
            version: question.version,
            build: question.build,
            by: session.person.clone(),
            is_fine: button != NOT_FINE,
            also_unseen: button == FINE_UNSEEN,
        };
        let done = self.outside.work.owner_says(&answer).await;
        self.done(session, done.err().map(|error| words::not_answered(&error)))
    }

    /// What the owner gets after a button.
    pub(super) fn done(&self, session: &Session, refused: Option<Refusal>) -> Response<Vec<u8>> {
        let frame = &self.outside.frame;
        match refused {
            None => frame.manage_goes_to(UPDATES),
            Some(Refusal::Unknown(error)) => frame.manage_failed(&error),
            Some(Refusal::Says(says, why)) => {
                let main = format!("<p>{}</p>", escape(&why));
                self.says(session, says, "That was not done", &main, None)
            }
            Some(Refusal::MaybeDone) => {
                let main = format!("<p>{}</p>", words::PROGRAM_ENDS);
                self.says(session, Says::NotNow, "One moment", &main, None)
            }
        }
    }
}

/// The button for a yes, and its text. If the question is about a page that the owner can't see here, it is another
/// one. Without a pair they see none.
fn the_yes(doubt: Doubt, differs: &Differs, text: &'static str) -> (&'static str, &'static str) {
    let is_unseen = match doubt {
        Doubt::Check | Doubt::NobodySaw => false,
        Doubt::Page | Doubt::CheckAndPage => {
            differs.pairs.is_empty() || !differs.left_out.is_empty()
        }
    };
    if is_unseen {
        (FINE_UNSEEN, YES_UNSEEN)
    } else {
        (FINE, text)
    }
}

/// A yes is about these too.
fn left_out(places: &[String]) -> String {
    if places.is_empty() {
        return String::new();
    }
    let places = places
        .iter()
        .map(|place| format!("<li>{}</li>", escape(place)));
    format!(
        "<h2>{WHAT_ELSE}</h2><p>There was no room for these pages, so you can't see them here. Your \
         answer counts for them too:</p><ul>{}</ul>",
        places.collect::<String>()
    )
}

/// What the page says around the question.
struct Texts {
    title: &'static str,
    why: String,
    yes: &'static str,
    no: &'static str,
}

/// If a list is read in pieces, nobody finds out whether a page looks different too. So then it names both.
fn texts(doubt: Doubt, in_pieces: bool) -> Texts {
    let or_reads = if in_pieces { OR_IN_PIECES } else { "" };
    let why = match doubt {
        // `asked` leaves the second one out.
        Doubt::Page | Doubt::NobodySaw => {
            return Texts {
                title: "Is the new page fine?",
                why: format!(
                    "This wish works with the new release, but it looks different there{or_reads}."
                ),
                yes: "It is fine",
                no: "Not like this",
            };
        }
        Doubt::Check => PROVES_NOTHING.to_owned(),
        Doubt::CheckAndPage => {
            format!("{PROVES_NOTHING} And a page of it looks different now{or_reads}.")
        }
    };
    Texts {
        title: "Does this wish come along?",
        why,
        yes: "Take it along",
        no: "Leave it behind",
    }
}

fn after_a_no(asked: &Asked<'_>, doubt: Doubt) -> String {
    if matches!(doubt, Doubt::Check | Doubt::CheckAndPage) {
        return "If you leave it behind, we don't build it again: its check would say the same. Its people keep \
                the old version if it is safe with the new data. Otherwise they get the normal app. The wish is \
                kept."
            .to_owned();
    }
    let row = asked.update.versions.get(&asked.question.version);
    match row.and_then(|row| row.tries.as_ref()) {
        None => "If you don't want it like this, we build it again if a try is left.".to_owned(),
        Some(tries) if tries.number < MOST_TRIES => format!(
            "If you don't want it like this, we build it again. This was try {} of {MOST_TRIES}.",
            tries.number
        ),
        Some(_) => "This was the last try. If you don't want it like this, its people keep the old version if it \
                    is safe with the new data. Otherwise they get the normal app."
            .to_owned(),
    }
}
