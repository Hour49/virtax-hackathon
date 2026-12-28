//! Changes of others that this person has joined, in the list "Which app do you use?" (spec 13), and what the pages for sharing
//! ask about somebody's own wishes.

use super::place::Spotted;
use super::stands::{App, Choice, Facts, Page, Unclear};
use super::{Answer, Asks, LIVE, Wishes, no_ledger};
use crate::frame::Place;
use crate::manage::shared::{OTHERS, SHARING};
use http::Request;
use tokio::sync::OwnedMutexGuard;
use yours_core::access::Role;
use yours_core::choice::{NoReturn, may_return};
use yours_core::ids::{PersonId, VersionId};
use yours_core::ports::live::Session;
use yours_core::serves::{AppVersion, World};
use yours_core::sharing::SharedWish;
use yours_core::version::VersionRecord;
use yours_sharing::openings::{Problem, Trying};

impl Wishes {
    /// The one that a wish and "Use this" take, too. While it is held, this person begins nothing else.
    pub async fn lock(&self, person: &PersonId) -> OwnedMutexGuard<()> {
        self.locks.of(person).await
    }

    /// Also yes if nobody can say how it stands.
    pub async fn has_an_open_wish(&self, person: &PersonId) -> Result<bool, Unclear> {
        let facts = self.facts(person).await?;
        Ok(self.open_wish(&facts).await.is_some())
    }

    /// For the question about a trial, if nobody says whose it is: the page that `/trial/yes` has for its own silence.
    pub fn nobody_knows(
        &self,
        request: &Request<Vec<u8>>,
        session: &Session,
        problem: &Problem,
    ) -> Answer {
        tracing::warn!(?problem, "nobody knows whose change is tried");
        let asks = Asks {
            request,
            session,
            place: Place::Manage,
            view: "",
            spotted: Spotted::Nothing,
            can_point: false,
        };
        self.cant_show(&asks, Unclear("the ledger or the live database"))
    }

    /// "Try it", for the change of somebody else. `Ok(None)`: a wish of their own is open, so nothing began.
    pub async fn begins_to_try(
        &self,
        person: &PersonId,
        version: &VersionId,
    ) -> Result<Option<Trying>, Problem> {
        let _one_at_a_time = self.lock(person).await;
        let has_one = self.has_an_open_wish(person).await;
        let has_one = has_one.map_err(|unclear| Problem::Later {
            why: unclear.to_string(),
        })?;
        if has_one {
            return Ok(None);
        }
        self.parts.openings.start(person, version).await.map(Some)
    }

    /// The version that they use, if it is their own wish.
    pub async fn own_in_use(&self, person: &PersonId) -> Result<Option<VersionRecord>, Unclear> {
        let facts = self.facts(person).await?;
        let AppVersion::Wish(id) = facts.access.version() else {
            return Ok(None);
        };
        Ok(facts.mine().find(|version| version.id == *id).cloned())
    }

    /// Below the page and outside of `<main>`: the ways to what others have made.
    pub(super) fn to_others(&self, asks: &Asks<'_>) -> String {
        let frame = &self.parts.frame;
        if asks.request.uri().path() != "/" || !frame.is_school() {
            return String::new();
        }
        let owner = if frame.is_owner(asks.person()) {
            format!(" <a href=\"{SHARING}\">Changes for others</a>")
        } else {
            String::new()
        };
        format!(
            "<aside class=\"bar\"><p><a href=\"{OTHERS}\">Changes of others</a>{owner}</p></aside>"
        )
    }

    /// The page with a line for each change of others that they said yes to. **Going back is a way into it,** so the same people see
    /// the line for whom `Trials::go_to` would work: with the role of its author, and if no owner has taken it back.
    pub(super) async fn with_joined(&self, facts: &Facts, mut page: Page) -> Result<Page, Unclear> {
        let wishes = self.parts.ledger.shared_wishes().await.map_err(no_ledger)?;
        for wish in &wishes {
            let Some(app) = joined(facts, wish) else {
                continue;
            };
            let author = wish_author(facts, wish).ok_or(Unclear("the ledger"))?;
            if !self.have_the_same_role(&facts.person, author).await? {
                continue;
            }
            if page.apps.is_empty() {
                // Only somebody who uses the normal app and has nothing else has no list.
                page.apps.push(App {
                    version: AppVersion::Main,
                    words: None,
                    is: Choice::InUse,
                });
            }
            page.apps.push(app);
        }
        Ok(page)
    }

    async fn have_the_same_role(&self, one: &PersonId, other: &PersonId) -> Result<bool, Unclear> {
        let role = async |person| {
            let role = self.parts.live.role(&World::Live, person).await;
            role.map_err(|_| Unclear(LIVE))
        };
        Ok(Role::is_the_same(role(one).await?, role(other).await?))
    }
}

fn wish_author<'a>(facts: &'a Facts, wish: &SharedWish) -> Option<&'a PersonId> {
    let mut family = facts.versions.iter();
    let one = family.find(|version| version.family == wish.family)?;
    Some(&one.author)
}

/// The version of this wish that they use, else the newest that they can go to. `None`: they never said yes to it, it is their own,
/// or it was taken back.
fn joined(facts: &Facts, wish: &SharedWish) -> Option<App> {
    let family = facts.versions.iter();
    let family = family.filter(|version| version.family == wish.family);
    let family: Vec<_> = family
        .filter(|version| version.author != facts.person)
        .collect();
    let is_used = |version: &VersionRecord| matches!(facts.access.version(), AppVersion::Wish(id) if *id == version.id);
    let line = |version: &VersionRecord, is| {
        Some(App {
            version: AppVersion::Wish(version.id.clone()),
            words: Some(version.words.clone()),
            is,
        })
    };
    if wish.is_taken_back() {
        return None;
    }
    if let Some(used) = family.iter().find(|version| is_used(version)) {
        return line(used, Choice::InUse);
    }
    if !wish.joined.contains(&facts.person) {
        return None;
    }
    let mut is = Choice::LeftBehind;
    for version in family.iter().rev() {
        match may_return(&facts.person, version, Some(wish), &facts.updates) {
            Ok(()) if facts.works_now(version) => return line(version, Choice::Possible),
            Err(NoReturn::Updating) => is = Choice::Updating,
            Ok(()) | Err(NoReturn::NotUsable | NoReturn::NotTheirs) => {}
        }
    }
    line(family.last()?, is)
}
