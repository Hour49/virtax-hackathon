//! From what the stores say about a person's wishes to what the page shows. No I/O.
//!
//! A wish has a family. An update makes a new version of it, so a family can have several versions, and the
//! page shows one line for each family.

use super::places::{Unsure, unsure};
use yours_core::access::PersonAccess;
use yours_core::choice::{NoReturn, may_return, works_with};
use yours_core::ids::{FamilyId, PersonId, VersionId};
use yours_core::serves::AppVersion;
use yours_core::time::Time;
use yours_core::version::{UpdateRecord, UpdateState, VersionRecord, WishState, WishWords};
use yours_wishes::accept::{Problem, Stands, Trying};
use yours_wishes::build::{Card, Doing, End, Look, No, NotYet};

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
    /// How many wishes of other people come first.
    pub before: usize,
    /// `false`: a wish from before that question, or nobody could say.
    pub asks_if_okay: bool,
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
    fn from(says: Result<Look, NotYet>) -> Self {
        match says {
            Ok(Look::Working {
                since,
                doing,
                try_number,
                asks_if_okay: _,
            }) => Self::Working {
                since,
                doing,
                try_number,
            },
            Ok(Look::Ended(End::Checked(_))) => Self::Checked,
            Ok(Look::Ended(End::No(no))) => Self::No(no),
            Err(NotYet::NoSuchWish) => Self::NotAWish,
            Err(NotYet::Later { .. } | NotYet::Running | NotYet::Ledger(_)) => Self::NoAnswer,
        }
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
    /// `Facts::not_here`: a wish would be refused, so the page asks for none.
    pub not_here: Option<NotHere>,
}

/// Why nobody can add to the app that this person uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotHere {
    /// It is made from the wish of somebody else. **Nobody can build on one yet**: that is not decided, and it needs tests
    /// of its own (spec 06, "Building on top").
    AnothersWish,
    /// They stayed on a version of theirs from before the last update.
    OldVersion,
}

/// What the page is about. `words` are the person's own.
#[derive(Debug, Clone, PartialEq)]
pub enum Now {
    NoWish,
    /// They want to ask for an earlier wish again.
    Again {
        words: WishWords,
        /// They said "Not like this" to it, so it stands below their words.
        card: Option<Card>,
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
        /// `false`: nobody has judged the words, so the page doesn't say so.
        asks_if_okay: bool,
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
        match self {
            Self::InLine { .. }
            | Self::Working { .. }
            | Self::Waits { .. }
            | Self::Ready { .. } => true,
            Self::NoWish
            | Self::Again { .. }
            | Self::Own { .. }
            | Self::Normal
            | Self::Over { .. }
            | Self::NotBuilt { .. }
            | Self::OutOfDate { .. } => false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum At {
    AsksIfOkay,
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
        self.open().or_else(|| self.latest())
    }

    /// The latest that they made, whatever became of it.
    pub fn latest(&self) -> Option<&VersionRecord> {
        self.wishes().last().map(|wish| wish.now)
    }

    /// The open wish, as far as the rows say it. The trials and the builder can know already that it has ended.
    pub fn open(&self) -> Option<&VersionRecord> {
        // The newest: for a moment, the ledger still calls a trial open that is over.
        self.mine().rev().find(|version| self.is_open(version))
    }

    /// They try this wish, so they can have saved something in it. Also when the time is up and nobody has tidied up.
    pub fn is_tried(&self, wish: &VersionRecord) -> bool {
        let trial = self.access.stored_trial();
        trial.is_some_and(|trial| trial.version == wish.id)
    }

    /// `/`. `answers` are about `self.wish()`, and `None` if there is none.
    ///
    /// The row in the live database counts most, then the ledger's row, then what the builder says.
    pub fn page(&self, answers: Option<&Answers>) -> Result<Page, Unclear> {
        match self.wish() {
            Some(wish) => self.page_about(wish, answers),
            None => Ok(self.page_of_the_app()),
        }
    }

    /// The same, about this wish of theirs.
    pub fn page_about(
        &self,
        wish: &VersionRecord,
        answers: Option<&Answers>,
    ) -> Result<Page, Unclear> {
        let now = self.stands(wish, answers)?;
        Ok(self.with(now, Some(&wish.family)))
    }

    /// `/?app`, after they chose an app: about the one that they use, whatever became of their latest wish.
    pub fn page_of_the_app(&self) -> Page {
        self.with(self.about_the_app(), None)
    }

    /// `/?again=<wish>`: `page` with the words of an earlier wish in the form. It stays as it is while a wish
    /// is open, and for a wish that is not theirs or not there: nobody learns which of the two. No row has a card, so
    /// that comes later (`Wishes::not_like_this`).
    pub fn again(&self, page: Page, wish: &str) -> Page {
        match self.mine().find(|version| version.id.as_str() == wish) {
            Some(found) if !page.now.is_open() => Page {
                now: Now::Again {
                    words: found.words.clone(),
                    card: None,
                },
                earlier: self.earlier(Some(&found.family)),
                ..page
            },
            _ => page,
        }
    }

    /// How many wishes of other people come before this one in line. `open`: all that are not done and don't have to
    /// wait, the oldest first.
    pub fn before(&self, wish: &VersionRecord, open: &[VersionId]) -> usize {
        let is_theirs = |id: &VersionId| self.mine().any(|version| version.id == *id);
        let older = open.iter().take_while(|id| **id != wish.id);
        older.filter(|id| !is_theirs(id)).count()
    }

    /// `about`: the wish that the page is about, so it is not among the others.
    fn with(&self, now: Now, about: Option<&FamilyId>) -> Page {
        Page {
            now,
            apps: self.apps(),
            earlier: self.earlier(about),
            not_here: self.not_here(),
        }
    }

    /// **Everything here goes through this one:** the ledger has the wishes of everybody.
    pub fn mine(&self) -> impl DoubleEndedIterator<Item = &VersionRecord> {
        let all = self.versions.iter();
        all.filter(|version| version.author == self.person)
    }

    /// Why a wish for the app that they use would be refused. `None`: it would be taken. A version that the ledger
    /// doesn't know is not theirs.
    pub fn not_here(&self) -> Option<NotHere> {
        let AppVersion::Wish(id) = self.access.version() else {
            return None;
        };
        let Some(own) = self.mine().find(|version| version.id == *id) else {
            return Some(NotHere::AnothersWish);
        };
        self.is_old(own).then_some(NotHere::OldVersion)
    }

    /// A finished update has replaced the release that it is made for. The builder ends every wish for such a version
    /// (`No::WaitsForUpdate`), also if it is safe with the new data. So `works_with` is not the question here.
    ///
    /// "It isn't made for the release of the last finished update" would be wrong for a moment: people come to the newest
    /// one in the live database first, and only then the ledger says that the update is done.
    fn is_old(&self, version: &VersionRecord) -> bool {
        let mut done = self
            .updates
            .iter()
            .filter(|update| update.state == UpdateState::Done);
        let build = version.build.as_ref();
        build.is_some_and(|build| done.any(|update| update.from == build.release))
    }

    /// The oldest first.
    fn wishes(&self) -> Vec<Wish<'_>> {
        let mut wishes: Vec<Wish<'_>> = Vec::new();
        for version in self.mine() {
            let same = wishes
                .iter_mut()
                .find(|wish| wish.now.family == version.family);
            match same {
                Some(wish) => {
                    if !self.uses(wish.now) {
                        wish.now = version;
                    }
                    wish.versions.push(version);
                }
                None => wishes.push(Wish {
                    now: version,
                    versions: vec![version],
                }),
            }
        }
        wishes
    }

    fn uses(&self, version: &VersionRecord) -> bool {
        matches!(self.access.version(), AppVersion::Wish(id) if *id == version.id)
    }

    fn is_open(&self, version: &VersionRecord) -> bool {
        use WishState::{Accepted, Live, NotBuilt, Refused};
        let has_ended = matches!(version.state, NotBuilt | Accepted | Live | Refused);
        !has_ended && version.parent == *self.access.version()
    }

    /// They said yes to it. The ledger hears of that a moment after their own row.
    fn is_kept(&self, wish: &Wish<'_>) -> bool {
        let is_accepted = |state| matches!(state, WishState::Accepted | WishState::Live);
        self.uses(wish.now) || wish.versions.iter().any(|one| is_accepted(one.state))
    }

    fn about_the_app(&self) -> Now {
        match self.access.version() {
            AppVersion::Wish(id) => {
                let own = self.mine().find(|version| version.id == *id);
                let words = own.map(|version| version.words.clone());
                Now::Own { words }
            }
            AppVersion::Main if self.wishes().iter().any(|wish| self.is_kept(wish)) => Now::Normal,
            AppVersion::Main => Now::NoWish,
        }
    }

    fn stands(&self, wish: &VersionRecord, answers: Option<&Answers>) -> Result<Now, Unclear> {
        let words = wish.words.clone();
        if self.uses(wish) {
            return Ok(Now::Own { words: Some(words) });
        }
        let answers = answers.ok_or(Unclear("nobody was asked, so nobody"));
        match wish.state {
            WishState::Accepted | WishState::Live => Ok(self.about_the_app()),
            WishState::Refused => Ok(Now::Over { words }),
            // Why, only the others know.
            WishState::NotBuilt => {
                let answers = answers?;
                ended(&words, answers).ok_or(who_is_silent(answers))
            }
            WishState::Asked
            | WishState::Sorted
            | WishState::Building
            | WishState::Checking
            | WishState::Trying => self.not_ended(wish, answers?),
        }
    }

    /// The ledger calls it open.
    fn not_ended(&self, wish: &VersionRecord, answers: &Answers) -> Result<Now, Unclear> {
        let words = wish.words.clone();
        match &answers.tried {
            Ok(Some(Stands::Trying(trying))) => return ready(wish, trying),
            Ok(Some(Stands::Ended)) => return Ok(Now::Over { words }),
            // They said yes after we read their row, or went on to another app since. The next look knows.
            Ok(Some(Stands::Accepted)) => return Err(Unclear("the live database")),
            Ok(None) | Err(_) => {}
        }
        if !self.is_open(wish) {
            return Ok(Now::OutOfDate { words });
        }
        if let Some(ended) = ended(&words, answers) {
            return Ok(ended);
        }
        if answers.waits {
            return Ok(Now::Waits { words });
        }
        at_work(words, answers)
    }

    fn apps(&self) -> Vec<App> {
        let uses_main = *self.access.version() == AppVersion::Main;
        let wishes = self.wishes();
        let kept = wishes.iter().filter(|wish| self.is_kept(wish));
        let kept: Vec<App> = kept.map(|wish| self.app(wish)).collect();
        if uses_main && kept.is_empty() {
            return kept;
        }
        let normal = App {
            version: AppVersion::Main,
            words: None,
            is: if uses_main {
                Choice::InUse
            } else {
                Choice::Possible
            },
        };
        [normal].into_iter().chain(kept).collect()
    }

    /// The line of a wish: the version in use, else the newest that they can go to.
    fn app(&self, wish: &Wish<'_>) -> App {
        let line = |version: &VersionRecord, is| App {
            version: AppVersion::Wish(version.id.clone()),
            words: Some(version.words.clone()),
            is,
        };
        if self.uses(wish.now) {
            return line(wish.now, Choice::InUse);
        }
        let mut is = Choice::LeftBehind;
        for version in wish.versions.iter().rev() {
            // These are their own wishes. Shared versions of others have no place on this page yet.
            match may_return(&self.person, version, None, &self.updates) {
                Ok(()) if self.works_now(version) => {
                    return line(version, Choice::Possible);
                }
                Err(NoReturn::Updating) => is = Choice::Updating,
                Ok(()) | Err(NoReturn::NotUsable | NoReturn::NotTheirs) => {}
            }
        }
        line(wish.now, is)
    }

    /// Does it work with the live release? `Trials::go_to` refuses every other one, and `may_return` doesn't
    /// look at it: an old version keeps its build as long as another app is built on it.
    pub(super) fn works_now(&self, version: &VersionRecord) -> bool {
        let mut updates = self.updates.iter().rev();
        let last = updates.find(|update| update.state == UpdateState::Done);
        // Before the first update there is only one release.
        last.is_none_or(|last| {
            let build = version.build.as_ref();
            build.is_some_and(|build| works_with(&version.id, build, &last.to, &self.updates))
        })
    }

    fn earlier(&self, about: Option<&FamilyId>) -> Vec<Earlier> {
        let wishes = self.wishes();
        let others = wishes.iter().rev();
        let others = others.filter(|wish| about != Some(&wish.now.family) && !self.is_kept(wish));
        let lines = others.filter_map(|wish| {
            Some(Earlier {
                wish: wish.now.id.clone(),
                words: wish.now.words.clone(),
                became: self.became(wish.now)?,
            })
        });
        lines.collect()
    }

    /// What became of a wish that they never said yes to. `None`: it is still open.
    fn became(&self, version: &VersionRecord) -> Option<Became> {
        match version.state {
            WishState::Refused => Some(Became::NotKept),
            WishState::NotBuilt => Some(Became::NotBuilt),
            WishState::Asked
            | WishState::Sorted
            | WishState::Building
            | WishState::Checking
            | WishState::Trying => (!self.is_open(version)).then_some(Became::OutOfDate),
            WishState::Accepted | WishState::Live => None,
        }
    }
}

/// A wish of theirs, with every version that an update made of it.
struct Wish<'a> {
    /// The version that they use, else the newest.
    now: &'a VersionRecord,
    /// The oldest first.
    versions: Vec<&'a VersionRecord>,
}

/// The buttons on the page are about `trying.wish`, so its words have to be the ones above them.
fn ready(wish: &VersionRecord, trying: &Trying) -> Result<Now, Unclear> {
    if trying.wish != wish.id {
        return Err(Unclear("the trials speak of another wish and"));
    }
    let build = wish.build.as_ref().ok_or(Unclear("the ledger"))?;
    Ok(Now::Ready {
        words: wish.words.clone(),
        unsure: unsure(&build.change, trying),
        trying: trying.clone(),
    })
}

/// How a wish ended before anybody could try it, if somebody says so.
fn ended(words: &WishWords, answers: &Answers) -> Option<Now> {
    let words = words.clone();
    match (&answers.built, &answers.tried) {
        (Built::No(no), _) => Some(Now::NotBuilt {
            words,
            no: no.clone(),
        }),
        (_, Err(Problem::Owner { reason, why })) => {
            let (reason, why) = (*reason, why.clone());
            let no = No::Owner { reason, why };
            Some(Now::NotBuilt { words, no })
        }
        (_, Err(Problem::Changed)) => Some(Now::OutOfDate { words }),
        _ => None,
    }
}

fn at_work(words: WishWords, answers: &Answers) -> Result<Now, Unclear> {
    let (since, at, try_number) = match &answers.built {
        Built::Working {
            since,
            doing,
            try_number,
        } => {
            let at = match doing {
                Doing::Nothing => {
                    let before = answers.before;
                    return Ok(Now::InLine { words, before });
                }
                Doing::AsksIfOkay => At::AsksIfOkay,
                Doing::WritesTest => At::WritesTest,
                Doing::WritesCode => At::WritesCode,
                Doing::RunsTest => At::RunsTest,
            };
            (Some(*since), at, *try_number)
        }
        Built::Checked if answers.tried == Ok(None) => (None, At::GetsReady, 1),
        Built::Checked | Built::No(_) | Built::NotAWish | Built::NoAnswer => {
            return Err(who_is_silent(answers));
        }
    };
    Ok(Now::Working {
        words,
        since,
        at,
        try_number,
        asks_if_okay: answers.asks_if_okay,
    })
}

/// Once the builder is done with a wish, only the trials know more.
fn who_is_silent(answers: &Answers) -> Unclear {
    Unclear(match answers.built {
        Built::Checked => "the trials",
        Built::Working { .. } | Built::No(_) | Built::NotAWish | Built::NoAnswer => "the builder",
    })
}

#[cfg(test)]
mod tests;
