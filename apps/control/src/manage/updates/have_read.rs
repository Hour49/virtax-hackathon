//! What nobody saw with live data (spec 05): every test of these wishes has passed, but the live school does not have what
//! their checks need. The owner reads one list on the page of the update, and one button is for all of it.

use super::words::{self, Button, Open, Versions, open_questions, wish};
use super::{HAVE_READ, Rows, UpdatePages};
use crate::frame::escape;
use crate::updates::Standing;
use http::{Request, Response};
use yours_core::ids::VersionId;
use yours_core::ports::live::Session;
use yours_core::version::UpdateRecord;
use yours_updates::plan::{Doubt, nobody_saw};
use yours_updates::run::{OwnerSays, Stands};

fn unread(update: &UpdateRecord, standing: &Standing, stands: &[Stands]) -> Vec<Open> {
    let mut open = open_questions(update, standing, stands);
    open.retain(|one| one.doubt(update) == Doubt::NobodySaw);
    open
}

/// It names every build of the list. If another wish has joined it, the form of the old list does nothing.
fn deed(update: Option<&UpdateRecord>, unread: &[Open]) -> String {
    let update = update.map_or("none", |one| one.id.as_str());
    let its = |one: &Open| format!(" {} {}", one.question.version, one.question.build.0);
    let mut all: Vec<_> = unread.iter().map(its).collect();
    all.sort_unstable();
    format!("{HAVE_READ} {update}{}", all.concat())
}

/// As a paragraph. Empty if a world with live data has done the whole check.
pub(super) fn step_of(update: &UpdateRecord, version: &VersionId) -> String {
    let row = update.versions.get(version);
    row.and_then(nobody_saw).map_or_else(String::new, |step| {
        let step = escape(step);
        format!("<p>With live data, nobody could do its own check from here on: {step}</p>")
    })
}

impl UpdatePages {
    /// Empty if there is nothing to read.
    pub(super) fn to_read(
        &self,
        session: &Session,
        update: &UpdateRecord,
        standing: &Standing,
        versions: Option<&Versions>,
    ) -> String {
        let unread = unread(
            update,
            standing,
            versions.map_or(&[], |all| all.stands.as_slice()),
        );
        if unread.is_empty() {
            return String::new();
        }
        let wishes = unread.iter().map(|one| {
            let id = &one.question.version;
            let (wish, step) = (wish(id, versions), step_of(update, id));
            format!("<li>{wish}{step}<p>{}</p></li>", one.without_an_answer())
        });
        let button = Button {
            action: HAVE_READ,
            text: "I have read this",
            field: self
                .outside
                .frame
                .deed_field(session, &deed(Some(update), &unread)),
        };
        format!(
            "<h2>Nobody has seen these with live data</h2><p>These wishes have passed every test. But their own checks \
             need something that is not in your school, such as a task. So nobody has seen with your data what comes \
             after that, and their people get them only after you have read this:</p><ul>{}</ul>{}",
            wishes.collect::<String>(),
            button.form("")
        )
    }

    /// The owner has read the list that was shown.
    pub(super) async fn have_read(
        &self,
        request: &Request<Vec<u8>>,
        session: &Session,
        rows: &Rows,
    ) -> Response<Vec<u8>> {
        let update = rows.open();
        let unread = match update {
            None => vec![],
            Some(update) => {
                let standing = self.outside.work.standing();
                match self.outside.results.results(update).await {
                    Ok(stands) => unread(update, &standing, &stands),
                    // Before the form is looked at: it names the list, and we don't know that now.
                    Err(error) => {
                        let text = "We can't read this list now, so nothing was changed. Please try again in a moment.";
                        return self.not_read(session, None, &error, text);
                    }
                }
            }
        };
        let frame = &self.outside.frame;
        if let Err(answer) = frame.is_deed(request, session, &deed(update, &unread)) {
            return *answer;
        }
        for (number, Open { question, .. }) in unread.into_iter().enumerate() {
            let answer = OwnerSays {
                version: question.version,
                build: question.build,
                by: session.person.clone(),
                is_fine: true,
            };
            if let Err(error) = self.outside.work.owner_says(&answer).await {
                if number == 0 {
                    return self.done(session, Some(words::not_answered(&error)));
                }
                // Those before it are stored, so "nothing was changed" would be wrong. The page has the rest of the list.
                tracing::warn!(%error, version = %answer.version, "not all of a list could be stored as read");
                break;
            }
        }
        self.done(session, None)
    }
}
