//! What a person hears about their wish when they open the app (spec 03, "What a person hears about their wish").

use super::answers::set_cookie;
use super::html::escape;
use super::news::{self, News, REMEMBERED};
use super::whose::short;
use super::widget::OLD;
use super::{Answer, Frame, TOLD_WISH_COOKIE};
use crate::router::cookie;
use http::HeaderMap;
use std::collections::BTreeSet;
use yours_core::choice::Notice;
use yours_core::ids::{Hash, PersonId, VersionId};
use yours_core::ports::ledger::LedgerError;
use yours_core::version::{VersionRecord, WishState};
use yours_wishes::build::{self, End, Look, No, NotYet};

/// The one line below our bar.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Line {
    Update(Notice),
    Ready,
    /// They try the change of somebody else (spec 13).
    Tries,
    /// This wish came to nothing, and this browser has not said it yet.
    NotBuilt(VersionId),
}

impl Line {
    /// The first that fits. What is not said this time waits for the next one. `latest` is the wish that they made
    /// last, if we know it. `trial`: `Ready` or `Tries`, if one runs.
    pub(super) fn choose(
        update: Option<News>,
        trial: Option<Self>,
        latest: Option<&VersionRecord>,
        headers: &HeaderMap,
    ) -> Option<Self> {
        match update {
            Some(News::First(notice)) => Some(Self::Update(notice)),
            _ if trial.is_some() => trial,
            Some(News::Again(notice)) => Some(Self::Update(notice)),
            None => latest
                .filter(|wish| wish.state == WishState::NotBuilt)
                .filter(|wish| cookie(headers, TOLD_WISH_COOKIE) != Some(told(wish).as_str()))
                .map(|wish| Self::NotBuilt(wish.id.clone())),
        }
    }
}

/// A hash, so whoever reads the cookies of a computer finds neither a name nor a wish in them.
fn told(wish: &VersionRecord) -> String {
    let VersionRecord { author, id, .. } = wish;
    Hash::of(format!("told {author} not built {id}").as_bytes()).to_string()
}

/// Only for a page with the line in it.
pub(super) fn was_said(answer: &mut Answer, wish: &VersionRecord) {
    set_cookie(answer, TOLD_WISH_COOKIE, &told(wish), Some(REMEMBERED));
}

impl Frame {
    /// The line while this version is tried.
    pub(super) async fn line_of_a_trial(&self, person: &PersonId, tried: &VersionId) -> Line {
        match self.is_anothers(person, tried).await {
            Ok(true) => Line::Tries,
            Ok(false) => Line::Ready,
            Err(error) => {
                tracing::warn!(%error, "our bar can't say whose change is tried");
                Line::Ready
            }
        }
    }

    /// Somebody else has made it and offered it to others (spec 13).
    async fn is_anothers(
        &self,
        person: &PersonId,
        version: &VersionId,
    ) -> Result<bool, LedgerError> {
        let ledger = &self.outside.ledger;
        let version = ledger.version(version).await?;
        let Some(version) = version.filter(|version| version.author != *person) else {
            return Ok(false);
        };
        let wish = ledger.shared_wish(&version.family).await?;
        Ok(wish.is_some_and(|wish| wish.open.is_some()))
    }

    /// The wish that they made last. `Ok(None)`: they have never made one. An update makes a new version of an
    /// older wish in the same family, and that is no new wish.
    pub(super) async fn latest_wish(
        &self,
        person: &PersonId,
    ) -> Result<Option<VersionRecord>, LedgerError> {
        let mut wishes = self.outside.ledger.versions().await?;
        let mut families = BTreeSet::new();
        wishes.retain(|one| one.author == *person && families.insert(one.family.clone()));
        Ok(wishes.pop())
    }

    /// As markup. It has no words of the wish: somebody may look over their shoulder.
    pub(super) async fn line(&self, line: &Line) -> String {
        let (says, link) = match line {
            Line::Update(Notice::TakenBack) => {
                let to = format!("{}/?app", self.origin("manage"));
                (
                    news::sentence(Notice::TakenBack),
                    Some((to, "Choose your app")),
                )
            }
            Line::Update(notice) => (news::sentence(*notice), None),
            Line::Ready => {
                let link = (self.try_address(), "Try it");
                ("Your wish is ready.".to_owned(), Some(link))
            }
            Line::Tries => {
                let link = (self.try_address(), "Try it");
                let says = "You are trying a change that somebody else has made.";
                (says.to_owned(), Some(link))
            }
            Line::NotBuilt(wish) => {
                let (says, text) = if self.can_do_it_already(wish).await {
                    ("Your wish: the app can do this already.", "See where")
                } else {
                    ("We didn't build your wish.", "See why")
                };
                let link = (format!("{}/", self.origin("manage")), text);
                (says.to_owned(), Some(link))
            }
        };
        // The widget says how a wish stands, and nothing about an update.
        let is_update = matches!(line, Line::Update(_));
        let is_old = if is_update { "" } else { OLD };
        let link = link.map(|(to, text)| format!(" <a href=\"{}\">{text}</a>", escape(&to)));
        format!(
            "<p class=\"notice {is_old}\" role=\"status\">{}{}</p>",
            escape(&says),
            link.unwrap_or_default()
        )
    }

    /// `false` also if nobody says why: "We didn't build it" is true for both.
    async fn can_do_it_already(&self, wish: &VersionId) -> bool {
        match build::look(&*self.outside.ledger, wish).await {
            Ok(Look::Ended(End::No(No::Already { .. }))) => true,
            Ok(_) => false,
            Err(error) => {
                tracing::warn!(%error, "our bar can't say why a wish was not built");
                false
            }
        }
    }

    /// For the bar of a trial and the strip of the widget, as markup. The name comes from the AI's check, so it is a text from outside.
    pub async fn where_to_look(&self, version: &VersionId) -> String {
        let link = match build::look(&*self.outside.ledger, version).await {
            Ok(Look::Ended(End::Checked(checked))) => checked.look_at,
            // An update made this version, say.
            Ok(_) | Err(NotYet::NoSuchWish) => None,
            Err(error) => {
                tracing::warn!(%error, "the bar of a trial can't say where the new thing is");
                None
            }
        };
        let link = link.map(|link| short(link.as_str()));
        match link.filter(|link| !link.is_empty()) {
            Some(link) => format!("New on the first page: \"<bdi>{}</bdi>\".", escape(&link)),
            None => "Look around, then decide.".to_owned(),
        }
    }
}
