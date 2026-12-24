//! The live map of versions and machines (spec 03, "The live map").
//!
//! `read` asks everybody, `meaning` decides what that says, `changed` remembers what the last map showed,
//! `place` puts each wish somewhere, and `picture` and `words` show it. `tree` is the second page: it shows the
//! past of all wishes, from the same facts.

mod changed;
mod meaning;
mod people;
mod picture;
mod place;
mod read;
mod signs;
mod tree;
mod words;

use super::updates::Results;
use crate::frame::{Frame, ManagePage, Says};
use crate::shell::site::{Answered, Site};
use changed::{Marks, Memory};
use http::{Method, Request, Response};
use meaning::Map;
pub use people::InUse;
use std::num::NonZeroU8;
use std::sync::{Arc, Mutex, PoisonError};
use yours_core::Answer;
use yours_core::ids::PersonId;
use yours_core::ports::ledger::Ledger;
use yours_core::ports::live::{ReleaseState, Session, StoreError};
use yours_core::ports::platform::Capacity;
use yours_core::ports::system::Clock;
use yours_core::serves::AppVersion;
use yours_core::time::Time;

/// On `manage.<host>`: the page. `?still` does not load itself again, and `?words` shows the wishes in
/// their own words. Both together: `?still&words`.
pub const MAP: &str = "/map";
/// The past of all wishes (spec 03, "The tree"). It knows `?still` and `?words` too, and `?grow`.
pub const TREE: &str = "/map/tree";
/// The page loads itself again after so many seconds. Every movement in `style.css` that repeats fits into
/// them. (starting value)
const AGAIN_AFTER: NonZeroU8 = NonZeroU8::new(3).unwrap();
/// The same for the tree while no update is going on. History only changes with an update. (starting value)
const TREE_AGAIN_AFTER: NonZeroU8 = NonZeroU8::new(30).unwrap();
const STYLE: &str = include_str!("style.css");

/// How many people use what in the live world. It gives numbers, so no page can show who they are.
pub trait People: Send + Sync {
    /// What nobody uses may be missing.
    fn count(&self) -> Answer<'_, Vec<(AppVersion, usize)>, StoreError>;
}

/// Everything that the map reaches outside of itself. It only reads.
#[derive(Clone)]
pub struct Outside {
    pub frame: Arc<Frame>,
    pub ledger: Arc<dyn Ledger>,
    /// Says which release is live. The ledger doesn't know it.
    pub release: Arc<dyn ReleaseState>,
    /// The memory of the server, as virtax measures it.
    pub capacity: Arc<dyn Capacity>,
    /// For the tree.
    pub people: Arc<dyn People>,
    /// `None`: this profile has no updates.
    pub results: Option<Arc<dyn Results>>,
    pub clock: Arc<dyn Clock>,
}

pub struct MapPages {
    outside: Outside,
    owners: Vec<PersonId>,
    memory: Mutex<Memory>,
}

/// What stands after the `?`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Wanted {
    still: bool,
    /// Only the tree knows it.
    grow: bool,
    words: bool,
}

impl Wanted {
    fn of(query: Option<&str>) -> Self {
        let has = |word| query.is_some_and(|query| query.split('&').any(|part| part == word));
        Self {
            still: has("still"),
            grow: has("grow"),
            words: has("words"),
        }
    }

    fn address(self, path: &str) -> String {
        let words = [
            ("still", self.still),
            ("grow", self.grow && path == TREE),
            ("words", self.words),
        ];
        let words: Vec<_> = words.iter().filter(|(_, is_on)| *is_on).collect();
        let words: Vec<_> = words.iter().map(|(word, _)| *word).collect();
        match words.as_slice() {
            [] => path.to_owned(),
            words => format!("{path}?{}", words.join("&")),
        }
    }
}

impl MapPages {
    pub fn new(outside: Outside, owners: Vec<PersonId>) -> Self {
        Self {
            outside,
            owners,
            memory: Mutex::default(),
        }
    }

    async fn page(&self, session: &Session, wanted: Wanted) -> Response<Vec<u8>> {
        let facts = match read::all(&self.outside, false).await {
            Ok(facts) => facts,
            Err(error) => {
                tracing::error!(%error, "the map can't be read");
                return self.says(session, Says::Failed, words::NO_MAP, wanted);
            }
        };
        let map = meaning::of(&facts);
        let marks = self.marks(&map, facts.now);
        let page = words::page(&map, &marks, wanted, facts.now);
        self.says(session, Says::Fine, &page, wanted)
    }

    /// Both pages share one memory, so a change is marked on whichever of them is looked at.
    fn marks(&self, map: &Map<'_>, now: Time) -> Marks {
        // Nothing panics while it is locked, and an old memory only marks too much or too little.
        let mut memory = self.memory.lock().unwrap_or_else(PoisonError::into_inner);
        memory.look(map, now)
    }

    async fn tree(&self, session: &Session, wanted: Wanted) -> Response<Vec<u8>> {
        let (says, main, again) = match read::all(&self.outside, true).await {
            Ok(facts) => {
                let map = meaning::of(&facts);
                let marks = self.marks(&map, facts.now);
                let page = tree::page(&facts, &map, &marks, wanted);
                let is_updating = facts.update.is_some();
                let again = if is_updating {
                    AGAIN_AFTER
                } else {
                    TREE_AGAIN_AFTER
                };
                (Says::Fine, page, again)
            }
            Err(error) => {
                tracing::error!(%error, "the tree can't be read");
                (Says::Failed, tree::NO_TREE.to_owned(), AGAIN_AFTER)
            }
        };
        let bar = self.outside.frame.manage_bar(session, TREE);
        let page = ManagePage {
            says,
            title: "Wishtree",
            body: format!("{bar}<main>{main}</main>"),
            again_after: (!wanted.still && !wanted.grow).then_some(again),
        };
        let style = tree::style(wanted.grow);
        self.outside.frame.manage_page_with(&page, style)
    }

    fn says(&self, session: &Session, says: Says, main: &str, wanted: Wanted) -> Response<Vec<u8>> {
        let bar = self.outside.frame.manage_bar(session, MAP);
        let page = ManagePage {
            says,
            title: "The map",
            body: format!("{bar}<main>{main}</main>"),
            again_after: (!wanted.still).then_some(AGAIN_AFTER),
        };
        self.outside.frame.manage_page_with(&page, STYLE)
    }
}

/// For every address on `manage` that begins with `MAP`.
impl Site for MapPages {
    fn answer<'a>(&'a self, request: Request<Vec<u8>>) -> Answered<'a> {
        Box::pin(async move {
            let frame = &self.outside.frame;
            let session = match frame.session(&request).await {
                Ok(session) => session,
                Err(answer) => return *answer,
            };
            let is_get = request.method() == Method::GET;
            let path = request.uri().path();
            let (is_map, is_tree) = (is_get && path == MAP, is_get && path == TREE);
            // Before anything is read, so nobody else can tell that there is such a page.
            if !(is_map || is_tree) || !self.owners.contains(&session.person) {
                return frame.manage_has_no_such_page();
            }
            let wanted = Wanted::of(request.uri().query());
            match is_tree {
                true => self.tree(&session, wanted).await,
                false => self.page(&session, wanted).await,
            }
        })
    }
}
