//! What a person reads, as markup. All sentences of these pages are here, except those of `No` and `Problem`.
//!
//! Every text that is not ours goes through `escape`: the words of a wish, what the AI says about its test,
//! and names of files.
//!
//! `first` has the page `/`, `answers` the questions and what a form gets that did not work, and `parts` what
//! they share. Text from outside becomes markup only there.

mod answers;
pub(super) mod first;
pub(super) mod parts;

use super::forms::Ends;
use super::places::Unsure;
use super::stands::{NotHere, Page};
use crate::frame::{ManagePage, Says};
pub(super) use answers::NO_SUCH_PLACE;
use answers::{ends, no, to_keep, yes};
use parts::{bright, open_my_app};
use std::num::NonZeroU8;
use yours_core::access::Role;
use yours_core::ids::VersionId;
use yours_core::serves::AppVersion;
use yours_core::time::Time;
use yours_core::version::WishWords;
use yours_wishes::accept::{Problem, Trying};
use yours_wishes::build::Card;

/// A form for a wish sends its `NUMBER` and its `WORDS`, all others the version that they are about.
pub const NUMBER: &str = "number";
pub const WORDS: &str = "words";
pub const VERSION: &str = "version";
/// The number of a card, from 1. It is in the address of "Not like this", in the form of that question and in the
/// address of the form for a wish. The text of a card is in none of them.
pub const CARD: &str = "card";

/// What a page shows.
#[derive(Debug, Clone, Copy)]
pub enum Shows<'a> {
    /// `/`. With `still`, it doesn't load itself again. `problem`: the app could not be changed.
    First {
        page: &'a Page,
        still: bool,
        problem: Option<&'a Problem>,
    },
    /// `/?app`, and nobody can say how their latest wish stands. So it offers no other one.
    OnlyTheApp {
        page: &'a Page,
    },
    /// `/trial/yes`: asks once more. `problem`: the yes before this one did not work.
    Yes {
        words: &'a WishWords,
        trying: &'a Trying,
        unsure: &'a Unsure,
        problem: Option<&'a Problem>,
    },
    /// `/trial/no`, in the same way.
    No {
        wish: &'a VersionId,
        words: &'a WishWords,
        /// They want this one to be different, with its number.
        card: Option<(u8, &'a Card)>,
        problem: Option<&'a Problem>,
    },
    /// Another wish while one is open.
    OneAtATime {
        typed: &'a str,
    },
    /// Another wish while nobody can add to the app that they use.
    NotHere {
        typed: &'a str,
        why: NotHere,
    },
    NotSent {
        typed: &'a str,
        why: NotSent,
    },
    /// The session has ended since the page was opened.
    SignedOut {
        typed: &'a str,
    },
    /// They sent a wish, and the store doesn't say if they are still signed in. So there can be no form.
    NoAnswer {
        typed: &'a str,
    },
    /// They sent a wish from an old page, and there is no AI any more.
    NoAi {
        typed: &'a str,
    },
    /// They want another app while a wish is open. `is_tried`: they try it, and can have saved something.
    EndsTheWish {
        wish: &'a VersionId,
        is_tried: bool,
        words: &'a WishWords,
        to: &'a AppVersion,
    },
    /// The stores gave no answer, and nobody wanted to change something.
    CantShow,
}

/// Why a form with a wish did not arrive. It comes again with what they typed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotSent {
    Empty,
    TooLong,
    /// Characters that nobody sees were in it. The form has them no more, or nobody could ever send it.
    Unseen,
    /// The place that they showed us has no name on our list, for example since an update.
    NoSuchPlace,
    /// The form is from another session.
    TooOld,
    /// We don't know if it arrived. The same form counts once, so it keeps its number.
    NoAnswer,
}

/// What the words need besides.
#[derive(Clone, Copy)]
pub struct Around<'a> {
    /// `Frame::manage_bar`, or nothing for somebody who is not signed in. Markup.
    pub bar: &'a str,
    /// `Frame::app_address` and `Frame::try_address`.
    pub app: &'a str,
    pub trial: &'a str,
    /// For the example. `None`: nobody knows it.
    pub role: Option<Role>,
    pub now: Time,
    /// Without an AI nobody can make a wish. All the rest works.
    pub has_ai: bool,
    /// In place of our sentence about the AI service. Text of whoever runs the program.
    pub note: Option<&'a str>,
    /// The number in the form for a wish.
    pub number: &'a str,
    /// `Frame::deed_field` for this session. Markup.
    pub field: &'a dyn Fn(&str) -> String,
}

/// Several pages say these.
const MAKE: &str = "Make a wish";
const WHAT: &str = "What should your app do for you?";
const NO_AI: &str = "You can't make a wish right now";
const NEEDS_AI: &str = "<p>Wishes need an AI, and none is set up here. Everything else works.</p>";
const NOT_HERE: &str = "You can't change this app yet";
const CHOOSE: &str = "Choose another app";

/// Below `NOT_HERE`. Markup.
fn why_not_here(why: NotHere) -> &'static str {
    match why {
        NotHere::AnothersWish => {
            "<p>Your app is made from the wish of somebody else, and we can't add to such an app yet.</p>"
        }
        NotHere::OldVersion => {
            "<p>Your version is from before the last update of the app. The next update tries again to bring it along. \
             In the normal app you can make a wish now.</p>"
        }
    }
}

/// How long a page that changes by itself stays. `first` says it, too.
const SECONDS: Option<NonZeroU8> = NonZeroU8::new(10);

/// What the pages differ in.
pub(super) struct Told {
    says: Says,
    /// The title, too: whoever has many tabs open sees nothing else of the page.
    heading: &'static str,
    /// Markup.
    below: String,
    /// It changes without a click, so the browser looks again.
    changes: bool,
}

impl Told {
    /// It stays as it is until somebody clicks.
    fn new(says: Says, heading: &'static str, below: String) -> Self {
        Self {
            says,
            heading,
            below,
            changes: false,
        }
    }
}

/// The whole answer, except its headers. The title says how the wish stands, too.
pub fn page(shows: &Shows<'_>, around: &Around<'_>) -> ManagePage<'static> {
    let told = told(shows, around);
    let (heading, below) = (told.heading, told.below);
    ManagePage {
        says: told.says,
        title: heading,
        body: format!("{}<main><h1>{heading}</h1>{below}</main>", around.bar),
        again_after: SECONDS.filter(|_| told.changes),
    }
}

fn told(shows: &Shows<'_>, around: &Around<'_>) -> Told {
    let not_sent = "Your wish was not sent.";
    match *shows {
        Shows::First {
            page,
            still,
            problem,
        } => first::page(page, still, problem, around),
        Shows::OnlyTheApp { page } => first::only_the_app(page, around),
        Shows::Yes {
            words,
            trying,
            unsure,
            problem,
        } => yes(words, trying, unsure, problem, around),
        Shows::No {
            wish,
            words,
            card,
            problem,
        } => no(wish, words, card, problem, around),
        Shows::NotSent { typed, why } => answers::not_sent(typed, why, around),
        Shows::OneAtATime { typed } => {
            let why = "Your first wish is not done yet, so this one was not sent.";
            let next = bright("See my first wish", "/");
            to_keep("One wish at a time", why, typed, next)
        }
        Shows::NotHere { typed, why } => answers::not_here(typed, why, not_sent),
        Shows::SignedOut { typed } => {
            let next = bright("Sign in", around.app);
            to_keep("You are not signed in any more", not_sent, typed, next)
        }
        Shows::NoAnswer { typed } => {
            let why = "Something went wrong on our side.";
            let next = bright("Open this page again", "/");
            let told = to_keep("Your wish was not sent", why, typed, next);
            Told {
                says: Says::Failed,
                ..told
            }
        }
        Shows::NoAi { typed } => {
            let told = to_keep(NO_AI, not_sent, typed, open_my_app(around));
            let below = format!("{NEEDS_AI}{}", told.below);
            Told { below, ..told }
        }
        Shows::EndsTheWish {
            wish,
            is_tried,
            words,
            to,
        } => ends(Ends { wish, is_tried }, words, to, around),
        Shows::CantShow => Told {
            changes: true,
            ..Told::new(
                Says::Failed,
                "We can't show this page right now",
                "<p>Something went wrong on our side. We try again by ourselves.</p>".to_owned(),
            )
        },
    }
}

/// How a page is answered that tells of this.
pub(super) fn says(problem: Option<&Problem>) -> Says {
    match problem {
        None => Says::Fine,
        Some(Problem::NoSuchWish) => Says::NotThere,
        Some(Problem::Changed | Problem::OtherTrial | Problem::TooManyRecords) => Says::NotPossible,
        Some(Problem::Updating) => Says::NotNow,
        Some(Problem::Later { .. } | Problem::Owner { .. }) => Says::Failed,
    }
}

#[cfg(test)]
mod tests;
