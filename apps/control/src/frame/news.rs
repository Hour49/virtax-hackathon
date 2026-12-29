//! What a person hears after an update, in one plain sentence (spec 03, "What a person hears after an
//! update"), and which browser has heard it.

use super::answers::set_cookie;
use super::{Answer, TOLD_COOKIE};
use crate::router::{View, cookie};
use http::HeaderMap;
use yours_core::choice::{Notice, WhyNot};
use yours_core::ids::{Hash, PersonId};

/// A year. Until the next update or the next wish, nobody hears the same news again.
pub(super) const REMEMBERED: u64 = 365 * 24 * 60 * 60;

/// The same words in our bar and in the page that is still open.
pub(super) fn sentence(notice: Notice) -> String {
    match notice {
        Notice::VersionCannotStart => {
            "Your version could not start, so this is the normal app.".to_owned()
        }
        Notice::TakenBack => "This change was taken back, so this is the normal app.".to_owned(),
        Notice::VersionCameAlong => "The app was updated, and your version came along.".to_owned(),
        Notice::AppUpdated => "The app was updated.".to_owned(),
        Notice::OldVersionStays(why) => {
            let why = match why {
                WhyNot::DidNotWork => "the new one did not work in our tests",
                WhyNot::LooksDifferent => "a page of the new one looks different",
                WhyNot::BuiltOnAnother => BUILT_ON_ANOTHER,
                WhyNot::NotSure => "we could not test the new one completely",
            };
            format!("The app was updated. You keep your old version for now, because {why}.")
        }
        Notice::VersionLeftBehind(why) => {
            let why = match why {
                WhyNot::DidNotWork => "it did not work in our tests",
                WhyNot::LooksDifferent => "a page of it looks different now",
                WhyNot::BuiltOnAnother => BUILT_ON_ANOTHER,
                WhyNot::NotSure => "we could not test it completely",
            };
            format!(
                "The app was updated, and your version could not come along, because {why}. This is the \
                 normal app. Your wish and everything you saved are kept."
            )
        }
    }
}

const BUILT_ON_ANOTHER: &str = "it is built on another version that could not come along";

/// The same in short, for the page that is still open.
pub(super) fn heading(notice: Notice) -> &'static str {
    match notice {
        Notice::VersionCameAlong => "Your version came along",
        Notice::OldVersionStays(_) => "You keep your old version for now",
        Notice::VersionLeftBehind(_) => "Your version could not come along",
        Notice::TakenBack => "This change was taken back",
        Notice::AppUpdated | Notice::VersionCannotStart => "The app is newer now",
    }
}

/// What this browser knows: who saw which release here last. Two hashes, so whoever reads the cookies of a
/// computer finds no name in them.
#[derive(PartialEq, Eq)]
struct Told {
    person: String,
    release: String,
}

impl Told {
    fn now(person: &PersonId, view: &View) -> Self {
        let release = format!("told {person} {}", view.release);
        Self {
            person: Hash::of(format!("told {person}").as_bytes()).to_string(),
            release: Hash::of(release.as_bytes()).to_string(),
        }
    }

    fn read(headers: &HeaderMap) -> Option<Self> {
        let (person, release) = cookie(headers, TOLD_COOKIE)?.split_once('.')?;
        Some(Self {
            person: person.to_owned(),
            release: release.to_owned(),
        })
    }
}

/// What there is to say about an update.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum News {
    /// This browser has not said it yet, or it says what stands below our bar. It comes before everything else.
    First(Notice),
    /// It was said, and is still true. Everything that can wait for the person comes before it.
    Again(Notice),
}

/// News is said once, but a lost version until the person chooses one.
pub(super) fn to_say(headers: &HeaderMap, person: &PersonId, view: &View) -> Option<News> {
    let now = Told::now(person, view);
    // What somebody else has seen in this browser says nothing about this person.
    let before = Told::read(headers).filter(|before| before.person == now.person);
    let is_said = before.as_ref() == Some(&now);
    match view.notice {
        Some(notice @ (Notice::VersionCannotStart | Notice::TakenBack)) => {
            Some(News::First(notice))
        }
        Some(notice) if !is_said => Some(News::First(notice)),
        Some(notice @ Notice::VersionLeftBehind(_)) => Some(News::Again(notice)),
        Some(Notice::VersionCameAlong | Notice::OldVersionStays(_) | Notice::AppUpdated) => None,
        None => (before.is_some() && !is_said).then_some(News::First(Notice::AppUpdated)),
    }
}

/// Only for a page that has the app and the news in it. "Could not start" and "was taken back" stand in place of the news, so
/// it has not been said yet.
pub(super) fn was_said(answer: &mut Answer, person: &PersonId, view: &View) {
    if !matches!(
        view.notice,
        Some(Notice::VersionCannotStart | Notice::TakenBack)
    ) {
        let Told { person, release } = Told::now(person, view);
        let told = format!("{person}.{release}");
        set_cookie(answer, TOLD_COOKIE, &told, Some(REMEMBERED));
    }
}
