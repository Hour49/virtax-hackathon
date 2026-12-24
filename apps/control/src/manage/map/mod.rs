//! The live map of versions and machines (spec 03, "The live map").
//!
//! `read` asks everybody, `meaning` decides what that says, `changed` remembers what the last map showed,
//! `place` puts each wish somewhere, and `picture` and `words` show it.

mod changed;
mod meaning;
mod picture;
mod place;
mod read;
mod signs;
mod words;

use super::updates::Results;
use crate::frame::{Frame, ManagePage, Says};
use crate::shell::site::{Answered, Site};
use changed::Memory;
use http::{Method, Request, Response, StatusCode};
use std::num::NonZeroU8;
use std::sync::{Arc, Mutex, PoisonError};
use yours_core::Answer;
use yours_core::ids::PersonId;
use yours_core::ports::ledger::Ledger;
use yours_core::ports::live::{ReleaseState, Session, StoreError};
use yours_core::ports::platform::Capacity;
use yours_core::ports::system::Clock;
use yours_core::serves::AppVersion;

/// On `manage.<host>`: the page. `?still` does not load itself again, and `?words` shows the wishes in
/// their own words. Both together: `?still&words`.
pub const MAP: &str = "/map";
/// The past of all wishes (spec 03, "The tree"). It knows `?still` and `?words` too, and `?grow`.
pub const TREE: &str = "/map/tree";
/// The page loads itself again after so many seconds. Every movement in `style.css` that repeats fits into
/// them. (starting value)
const AGAIN_AFTER: NonZeroU8 = NonZeroU8::new(3).unwrap();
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
    words: bool,
}

impl Wanted {
    fn of(query: Option<&str>) -> Self {
        let has = |word| query.is_some_and(|query| query.split('&').any(|part| part == word));
        Self {
            still: has("still"),
            words: has("words"),
        }
    }

    fn address(self) -> String {
        let words = [("still", self.still), ("words", self.words)];
        let words: Vec<_> = words.iter().filter(|(_, is_on)| *is_on).collect();
        let words: Vec<_> = words.iter().map(|(word, _)| *word).collect();
        match words.as_slice() {
            [] => MAP.to_owned(),
            words => format!("{MAP}?{}", words.join("&")),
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
        let facts = match read::all(&self.outside).await {
            Ok(facts) => facts,
            Err(error) => {
                tracing::error!(%error, "the map can't be read");
                return self.says(session, Says::Failed, words::NO_MAP, wanted);
            }
        };
        let map = meaning::of(&facts);
        let marks = {
            // Nothing panics while it is locked, and an old memory only marks too much or too little.
            let mut memory = self.memory.lock().unwrap_or_else(PoisonError::into_inner);
            memory.look(&map, facts.now)
        };
        let page = words::page(&map, &marks, wanted, facts.now);
        self.says(session, Says::Fine, &page, wanted)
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
            if is_get && request.uri().path() == TREE && self.owners.contains(&session.person) {
                let mut answer = Response::new(b"not built yet".to_vec());
                *answer.status_mut() = StatusCode::NOT_IMPLEMENTED;
                return answer;
            }
            let is_map = is_get && request.uri().path() == MAP;
            // Before anything is read, so nobody else can tell that there is such a page.
            if !is_map || !self.owners.contains(&session.person) {
                return frame.manage_has_no_such_page();
            }
            let wanted = Wanted::of(request.uri().query());
            self.page(&session, wanted).await
        })
    }
}
