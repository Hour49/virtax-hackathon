//! From what the stores say about a person's wishes to what the page shows. No I/O.
//!
//! A wish has a family. An update makes a new version of it, so a family can have several versions, and the
//! page shows one line for each family.

use super::places::Unsure;
use yours_core::access::PersonAccess;
use yours_core::ids::{PersonId, VersionId};
use yours_core::serves::AppVersion;
use yours_core::time::Time;
use yours_core::version::{UpdateRecord, VersionRecord, WishWords};
use yours_wishes::accept::{Problem, Stands, Trying};
use yours_wishes::build::{Doing, Look, No, NotYet};

/// What the stores say about one person, read for one page.
#[derive(Debug, Clone, PartialEq)]
pub struct Facts {
    pub person: PersonId,
    /// The person's row in the live database. It alone says which app they use.
    pub access: PersonAccess,
    /// Every version in the ledger, of everybody, the oldest first. Without the rows that a cut-off
    /// `Builder::take` left: those are no wishes.
    pub versions: Vec<VersionRecord>,
    /// The oldest first. The last one that is done has made its release the live one.
    pub updates: Vec<UpdateRecord>,
}

/// What the builder and the trials say about the wish that the page is about (`Facts::wish`).
#[derive(Debug, Clone, PartialEq)]
pub struct Answers {
    pub built: Built,
    /// `Ok(None)`: its trial has not begun.
    pub tried: Result<Option<Stands>, Problem>,
    /// Our own side was in trouble with it, and we wait before the next try.
    pub waits: bool,
    /// How many open wishes of other people are older.
    pub before: usize,
}

/// `Builder::look`, without what no page needs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Built {
    /// `since` is when they sent it.
    Working {
        since: Time,
        doing: Doing,
        try_number: u8,
    },
    /// It passed its test.
    Checked,
    No(No),
    /// The builder doesn't know it: an update made this version.
    NotAWish,
    NoAnswer,
}

impl From<Result<Look, NotYet>> for Built {
    fn from(_: Result<Look, NotYet>) -> Self {
        Self::NoAnswer
    }
}

/// All that the first page shows.
#[derive(Debug, Clone, PartialEq)]
pub struct Page {
    pub now: Now,
    /// "Which app do you use?": the normal app, then a line for each wish that they said yes to, the oldest
    /// first. Empty if they never said yes and use the normal app, because then there is nothing to choose.
    pub apps: Vec<App>,
    /// Their other wishes that came to nothing, the newest first.
    pub earlier: Vec<Earlier>,
}

/// What the page is about. `words` are the person's own.
#[derive(Debug, Clone, PartialEq)]
pub enum Now {
    NoWish,
    /// They want to ask for an earlier wish again.
    Again {
        words: WishWords,
    },
    /// Nobody has begun with it.
    InLine {
        words: WishWords,
        before: usize,
    },
    /// `since` is when they sent it. `None`: nobody says it any more.
    Working {
        words: WishWords,
        since: Option<Time>,
        at: At,
        try_number: u8,
    },
    /// Our own side is in trouble, and we go on by ourselves.
    Waits {
        words: WishWords,
    },
    Ready {
        words: WishWords,
        trying: Trying,
        unsure: Unsure,
    },
    /// They use an app of their own. `None`: it is made from the wish of somebody else.
    Own {
        words: Option<WishWords>,
    },
    /// They have an app of their own, and use the normal one.
    Normal,
    /// They said no, the time was up, or an update ended the trial.
    Over {
        words: WishWords,
    },
    NotBuilt {
        words: WishWords,
        no: No,
    },
    /// It is made for another app than the one that they use now, so it can't become theirs.
    OutOfDate {
        words: WishWords,
    },
}

impl Now {
    /// The wish can still become their app. Until it has ended, they can't make another one.
    pub fn is_open(&self) -> bool {
        false
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum At {
    WritesTest,
    WritesCode,
    RunsTest,
    /// It passed, and its trial has not begun yet.
    GetsReady,
}

#[derive(Debug, Clone, PartialEq)]
pub struct App {
    pub version: AppVersion,
    /// `None`: the normal app.
    pub words: Option<WishWords>,
    pub is: Choice,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Choice {
    InUse,
    /// They can go there now.
    Possible,
    /// No version of this wish works with the live release.
    LeftBehind,
    /// An update is going on, and until it is over nobody knows.
    Updating,
}

/// A wish that came to nothing.
#[derive(Debug, Clone, PartialEq)]
pub struct Earlier {
    pub wish: VersionId,
    pub words: WishWords,
    pub became: Became,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Became {
    NotKept,
    NotBuilt,
    OutOfDate,
}

/// The stores don't say how the wish stands, so no page can say it. The reason is for the log: it names who
/// didn't answer, and nothing that they said.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("{0} can't say how a wish stands")]
pub struct Unclear(pub &'static str);

impl Facts {
    /// The wish that the page is about: the open one, else the latest that they made. A wish that has not
    /// ended is open as long as they use the app that it is made for. `None`: they have none.
    ///
    /// An update that builds an old wish again makes no new wish of it.
    pub fn wish(&self) -> Option<&VersionRecord> {
        None
    }

    /// `/`. `answers` are about `self.wish()`, and `None` if there is none.
    ///
    /// The row in the live database counts most, then the ledger's row, then what the builder says.
    pub fn page(&self, _answers: Option<&Answers>) -> Result<Page, Unclear> {
        Err(Unclear("not written yet:"))
    }

    /// `/?app`, after they chose an app: about the one that they use, whatever became of their latest wish.
    pub fn page_of_the_app(&self) -> Page {
        Page {
            now: Now::NoWish,
            apps: vec![],
            earlier: vec![],
        }
    }

    /// `/?again=<wish>`: `page` with the words of an earlier wish in the form. It stays as it is while a wish
    /// is open, and for a wish that is not theirs or not there: nobody learns which of the two.
    pub fn again(&self, page: Page, _wish: &str) -> Page {
        page
    }
}
