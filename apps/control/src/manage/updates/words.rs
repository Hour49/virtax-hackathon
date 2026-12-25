//! What the owner reads. Every text that is not ours goes through `escape`.

use super::look::link;
use super::{RELEASE, SAID_YES_UNSEEN, UPDATES};
use crate::frame::{Says, escape};
use crate::updates::{NotStopped, Standing};
use std::collections::BTreeMap;
use yours_core::formats::journey::JourneyId;
use yours_core::ids::VersionId;
use yours_core::ports::updates::ReleaseError;
use yours_core::ports::versions::LastFailure;
use yours_core::time::Time;
use yours_core::version::{NotSeen, Try, UpdateRecord, UpdateState, VersionRecord, VersionResult};
use yours_updates::plan::{Doubt, MOST_TRIES, Refused, doubt};
use yours_updates::run::{AfterFailure, Asks, NotBegun, NotDone, OldVersionCan, Question, Stands};

pub(super) const PROGRAM_ENDS: &str = "Our program is ending or starting again. We don't know whether the \
     update was stopped, so please look again in a moment.";

/// A form with one button.
pub(super) struct Button {
    pub action: &'static str,
    pub text: &'static str,
    /// The hidden field of the deed, as markup.
    pub field: String,
}

impl Button {
    /// `more` is markup.
    pub fn form(&self, more: &str) -> String {
        let Self {
            action,
            text,
            field,
        } = self;
        format!(
            "<form method=\"post\" action=\"{action}\">{field}{more}<p><button>{text}</button></p></form>"
        )
    }
}

/// How the versions stand, and the rows that have their words.
pub(super) struct Versions {
    pub stands: Vec<Stands>,
    pub rows: Vec<VersionRecord>,
}

pub(super) enum Refusal {
    /// Nothing was changed.
    Says(Says, String),
    /// It can have been done. The reason is for the log.
    Unknown(String),
    /// The program ends while the owner waits for the answer.
    MaybeDone,
}

fn not_possible(why: &str) -> Refusal {
    Refusal::Says(Says::NotPossible, why.to_owned())
}

pub(super) fn no_release_id() -> Refusal {
    let why = "Please type the ID of one release, such as release-2. It has only small letters, digits, - and _.";
    Refusal::Says(Says::NotUnderstood, why.to_owned())
}

const BUSY: &str =
    "A piece of work is running, so nothing was changed. Please try again in a moment.";

pub(super) fn not_begun(error: &NotBegun) -> Refusal {
    match error {
        NotBegun::Busy => not_possible(BUSY),
        NotBegun::OtherUpdate(_) => {
            not_possible("Another update is going on. The next one can begin when it is over.")
        }
        NotBegun::AlreadyLive => not_possible("This release is live already."),
        NotBegun::Follows { previous, live } => not_possible(&format!(
            "This release was made to replace {previous}, but {live} is live now. Its changes to the \
             database fit only {previous}, so no update has begun."
        )),
        NotBegun::FollowsNone { live } => not_possible(&format!(
            "This release is only for a first installation, but {live} is live now, so no update has begun."
        )),
        NotBegun::NoRoom {
            needs_mib,
            there_mib,
        } => not_possible(&format!(
            "An update needs {needs_mib} MiB of memory at the same time, and the server has {there_mib} MiB. \
             So no update has begun."
        )),
        NotBegun::Release(ReleaseError::Missing) => not_possible(
            "There is no release with this ID on our server. Please check the ID and the folder.",
        ),
        // It is about the owner's own files.
        NotBegun::Release(ReleaseError::Damaged { why }) => {
            not_possible(&format!("This release can't be used: {why}"))
        }
        // It comes before anything is written.
        NotBegun::Release(error @ ReleaseError::Failed { .. }) => {
            tracing::error!(%error, "a release can't be read");
            let why = "We can't read the release now, so no update has begun. Please try again in a moment.";
            Refusal::Says(Says::Failed, why.to_owned())
        }
        // The fleet was only asked, before anything is written.
        NotBegun::Fleet(error) => {
            tracing::error!(%error, "nobody knows how much room there is");
            let why = "We can't see now how much memory the server has left, so no update has begun. Please \
                       try again in a moment.";
            Refusal::Says(Says::Failed, why.to_owned())
        }
        NotBegun::Ledger(error) => Refusal::Unknown(error.to_string()),
        NotBegun::Store(error) => Refusal::Unknown(error.to_string()),
    }
}

pub(super) fn not_stopped(error: &NotStopped) -> Refusal {
    match error {
        NotStopped::ProgramEnds => Refusal::MaybeDone,
        NotStopped::NotDone(NotDone::Refused(Refused::WrongState(UpdateState::Stopped))) => {
            not_possible("The update was stopped already.")
        }
        NotStopped::NotDone(NotDone::Refused(_)) => {
            not_possible("It is too late to stop: the switch to the new release has begun.")
        }
        NotStopped::NotDone(error) => not_done(error),
    }
}

pub(super) fn not_gone_on(error: &NotDone) -> Refusal {
    match error {
        NotDone::Refused(Refused::StillTesting(_)) => {
            not_possible("Some versions are still being tested. Please wait until that is over.")
        }
        NotDone::Refused(_) => not_possible("The update does not wait for an answer any more."),
        NotDone::Busy
        | NotDone::NoUpdate
        | NotDone::Versions(_)
        | NotDone::Ledger(_)
        | NotDone::Store(_) => not_done(error),
    }
}

pub(super) fn not_answered(error: &NotDone) -> Refusal {
    match error {
        NotDone::Refused(_) => not_possible(
            "The update does not wait for this answer any more, so nothing was changed.",
        ),
        NotDone::Busy
        | NotDone::NoUpdate
        | NotDone::Versions(_)
        | NotDone::Ledger(_)
        | NotDone::Store(_) => not_done(error),
    }
}

fn not_done(error: &NotDone) -> Refusal {
    match error {
        NotDone::Busy => not_possible(BUSY),
        NotDone::NoUpdate => not_possible("No update is going on any more."),
        NotDone::Refused(_) => not_possible("That is not possible as things are now."),
        NotDone::Versions(error) => Refusal::Unknown(error.to_string()),
        NotDone::Ledger(error) => Refusal::Unknown(error.to_string()),
        NotDone::Store(error) => Refusal::Unknown(error.to_string()),
    }
}

pub(super) fn again() -> String {
    format!("<p><a href=\"{UPDATES}\">Look again</a></p>")
}

/// No update is going on: how the last one ended, and the form for the next one.
pub(super) fn nothing_open(all: &[UpdateRecord], begin: &Button) -> String {
    let last = all.last().map(how_it_ended).unwrap_or_default();
    let release = format!(
        "<p><label for=\"release\">The ID of the new release</label><br>\
         <input id=\"release\" name=\"{RELEASE}\" autocomplete=\"off\" autocapitalize=\"none\" \
         spellcheck=\"false\" required></p>"
    );
    format!(
        "{last}<p>No update is going on. A new release is tested on a copy of the data first. People notice \
         nothing until everything is ready.</p>{}",
        begin.form(&release)
    )
}

/// From the ledger, so it is there after a restart too.
fn how_it_ended(update: &UpdateRecord) -> String {
    let which = format!("The update from {} to {}", update.from, update.to);
    let text = match (update.state, &update.why_stopped) {
        (UpdateState::Done, _) => format!("{which} is over. The new release is live."),
        (UpdateState::Stopped, Some(why)) => {
            format!("{which} was stopped, and nobody was moved. The reason: {why}")
        }
        (UpdateState::Stopped, None) => format!("{which} was stopped, and nobody was moved."),
        (
            UpdateState::Planned
            | UpdateState::Copied
            | UpdateState::Migrated
            | UpdateState::VersionsTested
            | UpdateState::Ready
            | UpdateState::Switching,
            _,
        ) => return String::new(),
    };
    format!("<p>{}</p>", escape(&text))
}

/// An update is going on. The buttons come after it, and then `list`. `versions` is `None` if we can't read
/// them now.
pub(super) fn going_on(
    update: &UpdateRecord,
    standing: &Standing,
    versions: Option<&Versions>,
    now: Time,
) -> String {
    let (from, to) = (escape(update.from.as_str()), escape(update.to.as_str()));
    let mut text = format!(
        "<p>From <strong>{from}</strong> to <strong>{to}</strong></p><p>{}</p>",
        how_far(update.state)
    );
    if let (UpdateState::Stopped, Some(why)) = (update.state, &update.why_stopped) {
        text += &format!("<p>The reason: {}</p>", escape(why));
    }
    match standing {
        Standing::TriesAgain { why, at } => {
            text += &format!(
                "<p>It has to wait: {}<br>It tries again {}.</p>",
                escape(why),
                in_seconds(at.since(now))
            );
        }
        Standing::WaitsForOwner { .. }
        | Standing::Nothing
        | Standing::Works
        | Standing::Over { .. } => {}
    }
    let mut open = open_questions(update, standing, versions.map_or(&[], |all| &all.stands));
    // They have a list of their own.
    open.retain(|one| one.doubt(update) != Doubt::NobodySaw);
    if !open.is_empty() {
        text += &waits(update, &open, versions);
    }
    text
}

/// What the owner is asked now.
pub(super) struct Open {
    pub question: Question,
    /// `None`: we can't read it now.
    old_version: Option<OldVersionCan>,
}

impl Open {
    pub fn doubt(&self, update: &UpdateRecord) -> Doubt {
        doubt_about(update, &self.question.version)
    }

    pub fn without_an_answer(&self) -> &'static str {
        without_an_answer(self.old_version)
    }
}

/// Also while something runs. If `stands` can't be read, only those that the run waits for are known.
pub(super) fn open_questions(
    update: &UpdateRecord,
    standing: &Standing,
    stands: &[Stands],
) -> Vec<Open> {
    if update.state != UpdateState::Migrated {
        return vec![];
    }
    let asks = stands.iter().filter_map(|one| one.asks.clone());
    let mut open: Vec<_> = asks
        .map(
            |Asks {
                 question,
                 old_version,
             }| Open {
                question,
                old_version: Some(old_version),
            },
        )
        .collect();
    if let Standing::WaitsForOwner { questions } = standing {
        for question in questions {
            if open.iter().all(|one| one.question != *question) {
                open.push(Open {
                    question: question.clone(),
                    old_version: None,
                });
            }
        }
    }
    open
}

fn how_far(state: UpdateState) -> &'static str {
    match state {
        UpdateState::Planned => {
            "Step 1 of 5: we copy the data. For a few seconds, whoever saves something waits."
        }
        UpdateState::Copied => "Step 2 of 5: we test the new app on the copy.",
        UpdateState::Migrated => {
            "Step 3 of 5: we build each version again for the new app and test it."
        }
        UpdateState::VersionsTested => {
            "Step 4 of 5: the tests are over. We get the new machines ready."
        }
        UpdateState::Ready => "Step 5 of 5: everything is ready, and the switch comes next.",
        UpdateState::Switching => {
            "Step 5 of 5: everybody moves to the new release now. It can't be stopped any more."
        }
        UpdateState::Done => "The new release is live. We are clearing up after the tests.",
        UpdateState::Stopped => {
            "The update was stopped, and nobody was moved. We are clearing up after the tests."
        }
    }
}

fn in_seconds(seconds: u64) -> String {
    match seconds {
        0 => "now".to_owned(),
        1 => "in 1 second".to_owned(),
        seconds => format!("in {seconds} seconds"),
    }
}

/// Spec 03: the owner reads it wherever a wish waits because its check proves nothing.
pub(super) const PROVES_NOTHING: &str = "Without this wish, its check does not fail in the way that it should. \
     Perhaps the new app does this by itself now, or the check does not see the difference.";
const PAGE_DIFFERS: &str = "It works with the new release, but a page looks different.";

/// What the owner has to decide about this version. A question without a reason is about a page.
pub(super) fn doubt_about(update: &UpdateRecord, version: &VersionId) -> Doubt {
    let row = update.versions.get(version);
    row.and_then(doubt).unwrap_or(Doubt::Page)
}

fn waits(update: &UpdateRecord, open: &[Open], versions: Option<&Versions>) -> String {
    let wishes = open.iter().map(|one| {
        let id = &one.question.version;
        let (wish, link) = (wish(id, versions), link(id));
        let old_version = one.without_an_answer();
        let (why, answer) = match one.doubt(update) {
            // `going_on` leaves the second one out.
            Doubt::Page | Doubt::NobodySaw => {
                (PAGE_DIFFERS.to_owned(), "Compare the two pages and answer")
            }
            Doubt::Check => (PROVES_NOTHING.to_owned(), "Read more and answer"),
            Doubt::CheckAndPage => (
                format!("{PROVES_NOTHING} And a page looks different."),
                "Compare the two pages and answer",
            ),
        };
        format!("<li>{wish}<br>{why}<br>{old_version}<br><a href=\"{link}\">{answer}</a></li>")
    });
    format!(
        "<h2>It waits for you</h2><p>Only you can decide about these wishes:</p><ul>{}</ul>",
        wishes.collect::<String>()
    )
}

/// Never a guess.
fn without_an_answer(old_version: Option<OldVersionCan>) -> &'static str {
    match old_version {
        Some(OldVersionCan::StillChecking) => {
            "We are still checking whether the old version can stay."
        }
        Some(OldVersionCan::Stay) => "Without an answer, its people keep the old version.",
        Some(OldVersionCan::NotStay) => "Without an answer, its people get the normal app.",
        None => {
            "Without an answer, its people keep the old version if it is safe with the new data. Otherwise they \
             get the normal app."
        }
    }
}

/// In the wish's own words. Its ID if we can't find them.
pub(super) fn wish(id: &VersionId, versions: Option<&Versions>) -> String {
    let mut rows = versions.into_iter().flat_map(|all| &all.rows);
    let row = rows.find(|row| row.id == *id);
    row.map_or_else(
        || format!("The version {}", escape(id.as_str())),
        |row| escape(row.words.as_str()),
    )
}

/// Every version and how it stands. It can be long.
pub(super) fn list(update: &UpdateRecord, versions: Option<&Versions>) -> String {
    match update.state {
        UpdateState::Planned | UpdateState::Copied | UpdateState::Stopped => return String::new(),
        UpdateState::Migrated
        | UpdateState::VersionsTested
        | UpdateState::Ready
        | UpdateState::Switching
        | UpdateState::Done => {}
    }
    let title = "<h2>The versions</h2>";
    let Some(all) = versions else {
        return format!("{title}<p>We can't read right now how they stand.</p>");
    };
    if all.stands.is_empty() {
        return format!("{title}<p>Nobody uses a version of their own.</p>");
    }
    let rows = all.stands.iter().map(|one| {
        format!(
            "<li><strong>{}</strong><br>{}{}{}{}</li>",
            wish(&one.version, versions),
            how_it_stands(one, update),
            new_labels(update, &one.version, all),
            failures(&one.failures),
            not_seen(&one.not_seen)
        )
    });
    format!("{title}<ul>{}</ul>", rows.collect::<String>())
}

fn how_it_stands(one: &Stands, update: &UpdateRecord) -> String {
    let doubt = doubt_about(update, &one.version);
    let result = match one.result {
        None if one.tries == 0 => "Not tested yet.",
        None => "It is being built and tested.",
        Some(VersionResult::Passed) => match doubt {
            Doubt::Page => "It works with the new release.",
            Doubt::NobodySaw => {
                "It works with the new release in our tests, and the owner has read what nobody saw."
            }
            // Nobody has shown that it works.
            Doubt::Check | Doubt::CheckAndPage => "It comes along, because the owner said yes.",
        },
        Some(VersionResult::Failed) => match one.after_failure(update) {
            AfterFailure::AnotherTry => "It does not work with the new release so far.",
            AfterFailure::NoTryLeft => "It does not work with the new release.",
            // The number of the try would say that another one can come.
            AfterFailure::OwnerSaidNo => {
                return "It stays behind, because the owner said no.".to_owned();
            }
        },
        Some(VersionResult::NeedsPerson) => match doubt {
            Doubt::Page => PAGE_DIFFERS,
            Doubt::NobodySaw => {
                "It works with the new release in our tests, but nobody has seen all of it with live data."
            }
            Doubt::Check => "Its check does not show whether it works with the new release.",
            Doubt::CheckAndPage => {
                "Its check does not show whether it works with the new release, and a page looks different."
            }
        },
        Some(VersionResult::ParentFailed) => "The version that it is built on does not come along.",
        Some(VersionResult::Unsure) => {
            "The tests did not say whether it works, so it counts as not working."
        }
    };
    let is_passed = one.result == Some(VersionResult::Passed);
    let result = if is_passed && yes_was_also_to_unseen(update, &one.version) {
        format!("{result} {SAID_YES_UNSEEN}")
    } else {
        result.to_owned()
    };
    match one.tries {
        0 => result,
        tries => format!("{result} Try {tries} of {MOST_TRIES}."),
    }
}

/// What was put into the check of its new build. Nobody has written the check like this, so the owner reads it.
fn new_labels(update: &UpdateRecord, id: &VersionId, all: &Versions) -> String {
    let tries = update.versions.get(id).and_then(|row| row.tries.as_ref());
    let Some(Try::Built(new)) = tries.map(|tries| &tries.last) else {
        return String::new();
    };
    let row = all.rows.iter().find(|row| row.id == new.version);
    let build = row.and_then(|row| row.build.as_ref());
    let labels = build.into_iter().flat_map(|build| build.check.labels());
    let sentences = labels.map(|(before, now)| {
        let [before, now] = [before, now].map(|label| escape(label.as_str()));
        format!("<br>Its check looked for \"{now}\" in place of \"{before}\".")
    });
    sentences.collect()
}

fn yes_was_also_to_unseen(update: &UpdateRecord, version: &VersionId) -> bool {
    let tries = update
        .versions
        .get(version)
        .and_then(|row| row.tries.as_ref());
    let owner = tries.and_then(|tries| match &tries.last {
        Try::Built(new) => new.owner.as_ref(),
        Try::Running | Try::NotUsable => None,
    });
    owner.is_some_and(|answer| answer.also_unseen)
}

/// After three tries, the first reason can be the one that helps.
fn failures(all: &BTreeMap<u8, LastFailure>) -> String {
    let all = all.iter().map(|(number, why)| {
        let why = escape(&failure(why));
        format!("<br>Try {number} did not pass: {why}")
    });
    all.collect()
}

/// "It works" says nothing about these. The step of its own check that nobody could do has a list of its own.
fn not_seen(what: &NotSeen) -> String {
    let mut text = String::new();
    if !what.pages.is_empty() {
        let pages: Vec<_> = what.pages.iter().map(String::as_str).collect();
        let pages = escape(&pages.join(", "));
        text += &format!("<br>No journey of the comparison opened these pages: {pages}");
    }
    if !what.journeys.is_empty() {
        let journeys: Vec<_> = what.journeys.iter().map(JourneyId::as_str).collect();
        let journeys = escape(&journeys.join(", "));
        text += &format!(
            "<br>These journeys were not played, because somebody in them neither made the wish nor is in its check: \
             {journeys}"
        );
    }
    text
}

/// Of a check only the place. What the page showed stays out: a hostile page could write something there
/// that looks like ours, and it can be about a real person.
fn failure(why: &LastFailure) -> String {
    match why {
        LastFailure::CheckFailed(failure) => {
            let (scene, step) = (u64::from(failure.scene), u64::from(failure.step));
            format!("its check failed in scene {scene}, step {step}.")
        }
        LastFailure::NotUsable { why } => format!("the change could not be used: {why}"),
        LastFailure::OtherTest { why } => why.clone(),
    }
}
