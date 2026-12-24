//! What a person reads, as markup. All sentences of these pages are here, except those of `No` and `Problem`.
//!
//! Every text that is not ours goes through `escape`: the words of a wish, what the AI says about its test,
//! and names of files.

use super::places::Unsure;
use super::stands::Page;
use crate::frame::{ManagePage, Says};
use yours_core::access::Role;
use yours_core::ids::VersionId;
use yours_core::serves::AppVersion;
use yours_core::time::Time;
use yours_core::version::WishWords;
use yours_wishes::accept::{Problem, Trying};

/// A form for a wish sends its `NUMBER` and its `WORDS`, all others the version that they are about.
pub const NUMBER: &str = "number";
pub const WORDS: &str = "words";
pub const VERSION: &str = "version";

/// What a page shows.
#[derive(Debug, Clone, Copy)]
pub enum Shows<'a> {
    /// `/`. With `still`, it doesn't load itself again. `problem`: the app could not be changed.
    First {
        page: &'a Page,
        still: bool,
        problem: Option<&'a Problem>,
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
        problem: Option<&'a Problem>,
    },
    /// Another wish while one is open.
    OneAtATime {
        typed: &'a str,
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
    /// They want another app while a wish is open.
    EndsTheWish {
        wish: &'a VersionId,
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
    /// The number in the form for a wish.
    pub number: &'a str,
    /// `Frame::deed_field` for this session. Markup.
    pub field: &'a dyn Fn(&str) -> String,
}

/// The whole answer, except its headers. The title says how the wish stands, too.
pub fn page(_shows: &Shows<'_>, _around: &Around<'_>) -> ManagePage<'static> {
    ManagePage {
        says: Says::Failed,
        title: "not written yet",
        body: String::new(),
        again_after: None,
    }
}
