//! What a person hears after an update, in one plain sentence (spec 03, "What a person hears after an
//! update"), and which browser has heard it.

use super::answers::set_cookie;
use super::{Answer, TOLD_COOKIE};
use crate::router::{View, cookie};
use http::HeaderMap;
use yours_core::choice::{Notice, WhyNot};
use yours_core::ids::{Hash, PersonId};

/// A year. Until the next update, nobody hears the same news again.
const REMEMBERED: u64 = 365 * 24 * 60 * 60;

/// The same words in our bar and in the page that is still open.
pub(super) fn sentence(notice: Notice) -> String {
    match notice {
        Notice::VersionCannotStart => {
            "Your version could not start, so this is the normal app.".to_owned()
        }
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

/// What our bar says this time. News is said once, but a lost version until the person chooses one.
pub(super) fn to_say(headers: &HeaderMap, person: &PersonId, view: &View) -> Option<Notice> {
    let now = Told::now(person, view);
    // What somebody else has seen in this browser says nothing about this person.
    let before = Told::read(headers).filter(|before| before.person == now.person);
    match view.notice {
        Some(Notice::VersionCannotStart | Notice::VersionLeftBehind(_)) => view.notice,
        Some(Notice::VersionCameAlong | Notice::OldVersionStays(_) | Notice::AppUpdated) => {
            view.notice.filter(|_| before != Some(now))
        }
        None => before
            .is_some_and(|before| before != now)
            .then_some(Notice::AppUpdated),
    }
}

/// Only for a page that has the app and the news in it. "Could not start" stands in place of the news, so
/// it has not been said yet.
pub(super) fn was_said(answer: &mut Answer, person: &PersonId, view: &View) {
    if view.notice != Some(Notice::VersionCannotStart) {
        let Told { person, release } = Told::now(person, view);
        let told = format!("{person}.{release}");
        set_cookie(answer, TOLD_COOKIE, &told, Some(REMEMBERED));
    }
}
