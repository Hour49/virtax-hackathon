//! What nobody saw with live data (spec 05): every test of these wishes has passed, but the live school does not have what
//! their checks need. The owner reads one list on the page of the update, and one button is for all of it.

use super::words::{self, Button, Open, Versions, open_questions, wish};
use super::{HAVE_READ, Rows, UpdatePages};
use crate::frame::escape;
use crate::router::field;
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

/// The field with the builds that were on the list. Another wish can have joined it since the page was shown.
const LIST: &str = "list";

/// Another try has another build. An ID has no space in it.
fn name_of(one: &Open) -> String {
    format!("{}:{}", one.question.version, one.question.build.0)
}

/// The form ID is only good for this list, so nobody can add a build to it.
fn deed(update: Option<&UpdateRecord>, list: &str) -> String {
    let update = update.map_or("none", |one| one.id.as_str());
    format!("{HAVE_READ} {update} {list}")
}

/// As a paragraph. Empty if a world with live data has done the whole check.
pub(super) fn step_of(update: &UpdateRecord, version: &VersionId) -> String {
    let row = update.versions.get(version);
    row.and_then(nobody_saw).map_or_else(String::new, |step| {
        let step = escape(step);
        format!("<p>With live data, nobody could do its own check from here on: {step}</p>")
    })
}

fn why(is_school: bool) -> String {
    let place = if is_school { "school" } else { "app" };
    format!(
        "These wishes have passed every test. But their own checks need something that is not in your {place}, such as a \
         task. So nobody has seen with your data what comes after that, and their people get them only after you have \
         read this:"
    )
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
            // The live owner compares these IDs with those that the button counts for.
            format!(
                "<li data-wish=\"{}\">{wish}{step}<p>{}</p></li>",
                escape(id.as_str()),
                one.without_an_answer()
            )
        });
        let list: Vec<_> = unread.iter().map(name_of).collect();
        let list = list.join(" ");
        let frame = &self.outside.frame;
        let button = Button {
            action: HAVE_READ,
            text: "I have read this",
            field: frame.deed_field(session, &deed(Some(update), &list)),
        };
        let shown = format!(
            "<input type=\"hidden\" name=\"{LIST}\" value=\"{}\">",
            escape(&list)
        );
        format!(
            "<h2>Nobody has seen these with live data</h2><p>{}</p><ul>{}</ul>{}",
            why(frame.is_school()),
            wishes.collect::<String>(),
            button.form(&shown)
        )
    }

    /// The owner has read the list that was shown. What has joined it since still waits.
    pub(super) async fn have_read(
        &self,
        request: &Request<Vec<u8>>,
        session: &Session,
        rows: &Rows,
    ) -> Response<Vec<u8>> {
        let (frame, update) = (&self.outside.frame, rows.open());
        let list = field(request.body(), LIST).unwrap_or_default();
        if let Err(answer) = frame.is_deed(request, session, &deed(update, &list)) {
            return *answer;
        }
        let unread = match update {
            None => vec![],
            Some(update) => {
                let standing = self.outside.work.standing();
                match self.outside.results.results(update).await {
                    Ok(stands) => unread(update, &standing, &stands),
                    Err(error) => {
                        let text = "We can't read this list now, so nothing was changed. Please try again in a moment.";
                        return self.not_read(session, None, &error, text);
                    }
                }
            }
        };
        let was_shown = |one: &Open| list.split(' ').any(|its| its == name_of(one));
        let read = unread.into_iter().filter(was_shown);
        for (number, Open { question, .. }) in read.enumerate() {
            let answer = OwnerSays {
                version: question.version,
                build: question.build,
                by: session.person.clone(),
                is_fine: true,
                // They were asked about no page, so about none that could not be shown.
                also_unseen: false,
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

#[cfg(test)]
mod tests {
    use super::why;

    #[test]
    fn only_the_owner_of_the_class_app_has_a_school() {
        assert!(why(true).contains("is not in your school, such as"));
        let of_a_package = why(false);
        assert!(of_a_package.contains("is not in your app, such as"));
        assert!(!of_a_package.contains("school"), "{of_a_package}");
    }
}
