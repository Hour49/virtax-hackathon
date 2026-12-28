//! The buttons in the panel for the changes of others (spec 13): "Try it" and "Stop it" on `app`, "Keep it" and "No" on `try`.
//! **The decisions are those of `Openings`,** as on `manage`.

use super::super::stands::{Page, Unclear};
use super::super::widget::{self, Keep, others};
use super::super::{Answer, Asks, Wishes};
use super::{is, keep_of, ways_of};
use crate::frame::Says;
use crate::manage::shared::slots::Line;
use crate::manage::shared::{Deed, EPOCH, OWN_IS_OPEN, VERSION, refusal};
use crate::router::InFrame;
use yours_core::ids::{Epoch, VersionId};
use yours_sharing::joins::Stands;
use yours_sharing::opening::Standing;
use yours_sharing::openings::{Offer, Problem, Trying};

/// What stands in the two places, before it is markup.
#[derive(Default)]
pub(super) struct ForOthers {
    offers: Vec<Offer>,
    own: Option<(VersionId, Standing)>,
}

fn unclear(problem: &Problem) -> Unclear {
    if let Problem::Later { why } = problem {
        tracing::warn!(%why, "nobody knows what others have opened");
    }
    Unclear("whoever knows the changes of others")
}

impl Wishes {
    /// What they try now, if somebody else has made it.
    pub(super) async fn anothers(&self, asks: &Asks<'_>) -> Result<Option<Trying>, Unclear> {
        if !self.parts.frame.is_school() {
            return Ok(None);
        }
        let trying = self.parts.openings.trying(asks.person()).await;
        trying.map_err(|problem| unclear(&problem))
    }

    /// While a wish of theirs is open there is nothing: they can't try a second change.
    pub(super) async fn for_others(
        &self,
        asks: &Asks<'_>,
        page: &Page,
    ) -> Result<ForOthers, Unclear> {
        if page.now.is_open() || !self.parts.frame.is_school() {
            return Ok(ForOthers::default());
        }
        let openings = &self.parts.openings;
        let offers = openings.offers(asks.person()).await;
        let own = match self.own_in_use(asks.person()).await? {
            Some(own) => {
                let standing = openings.standing_of(&own).await;
                let standing = standing.map_err(|problem| unclear(&problem))?;
                standing.map(|standing| (own.id, standing))
            }
            None => None,
        };
        Ok(ForOthers {
            offers: offers.map_err(|problem| unclear(&problem))?,
            own,
        })
    }

    /// What stands in the two places around the form.
    pub(super) fn beside_the_form(
        &self,
        all: &ForOthers,
        ways: widget::Ways<'_>,
        around: &super::super::words::Around<'_>,
    ) -> others::Places {
        let lines = all.offers.iter().map(|offer| Line {
            version: &offer.version,
            made_by: self.parts.frame.name_of(&offer.author),
            words: &offer.words,
        });
        let lines: Vec<_> = lines.collect();
        let own = all.own.as_ref().map(|(own, standing)| (own, *standing));
        others::places(&lines, own, ways, around)
    }

    /// On `app`, in place of everything else.
    pub(super) fn is_ready(&self, asks: &Asks<'_>, it: &Trying) -> Answer {
        let name = self.parts.frame.name_of(&it.author);
        self.piece(asks, "", |around| others::ready(name, &it.words, around))
    }

    /// On `try`. `why`: their answer did not work.
    pub(super) fn trial_of_anothers(
        &self,
        asks: &Asks<'_>,
        frame: &InFrame,
        it: &Trying,
        why: Option<(Says, &str)>,
    ) -> Answer {
        if !is(&frame.version, &it.version) {
            return self.stale(asks, true);
        }
        let can_keep = keep_of(frame, &it.version);
        let manage = self.parts.frame.manage_address();
        let ways = ways_of(asks, &manage);
        let name = self.parts.frame.name_of(&it.author);
        self.piece(asks, "", |around| {
            let piece = if asks.query("no").is_none() {
                others::trying(name, it, can_keep, ways, around)
            } else {
                others::no(it, ways, around)
            };
            match why {
                Some(why) => piece.because(why),
                None => piece,
            }
        })
    }

    fn is_deed_for_others(&self, asks: &Asks<'_>, deed: &Deed<'_>) -> Result<(), Box<Answer>> {
        let (frame, deed) = (&self.parts.frame, deed.to_string());
        frame.is_deed_at(asks.place, asks.request, asks.session, &deed)
    }

    /// "Try it", on the line of somebody else's change.
    pub(super) async fn tries_anothers(&self, asks: &Asks<'_>) -> Answer {
        let Ok(version) = VersionId::new(asks.sent(VERSION)) else {
            return self.parts.frame.manage_has_no_such_page();
        };
        if let Err(refused) = self.is_deed_for_others(asks, &Deed::Try(&version)) {
            return *refused;
        }
        match self.begins_to_try(asks.person(), &version).await {
            Ok(Some(trying)) => self.is_ready(asks, &trying),
            Ok(None) => {
                let why = (Says::NotPossible, OWN_IS_OPEN);
                self.wish_now(asks, Some(why)).await
            }
            Err(problem) => self.refuses(asks, &problem).await,
        }
    }

    /// "Stop it", on the line of their own change.
    pub(super) async fn stops_sharing(&self, asks: &Asks<'_>) -> Answer {
        let Ok(version) = VersionId::new(asks.sent(VERSION)) else {
            return self.parts.frame.manage_has_no_such_page();
        };
        if let Err(refused) = self.is_deed_for_others(asks, &Deed::Stop(&version)) {
            return *refused;
        }
        match self.parts.openings.stop(asks.person(), &version).await {
            Ok(()) => self.wish_now(asks, None).await,
            Err(problem) => self.refuses(asks, &problem).await,
        }
    }

    /// "Keep it" and "Just remove it" for somebody else's change. **Nobody keeps what doesn't stand beside the button.**
    pub(super) async fn answers_anothers(
        &self,
        asks: &Asks<'_>,
        frame: &InFrame,
        is_yes: bool,
    ) -> Answer {
        let nothing = || self.parts.frame.manage_has_no_such_page();
        let epoch = asks.sent(EPOCH).parse::<u64>().ok();
        let epoch = epoch.and_then(|number| Epoch::try_from(number).ok());
        let (Ok(version), Some(epoch)) = (VersionId::new(asks.sent(VERSION)), epoch) else {
            return nothing();
        };
        let deed = if is_yes {
            Deed::Yes(&version, epoch)
        } else {
            Deed::No(&version, epoch)
        };
        if let Err(refused) = self.is_deed_for_others(asks, &deed) {
            return *refused;
        }
        // Without a yes, also a version that can't start.
        let is_beside = if is_yes {
            keep_of(frame, &version) == Keep::Now
        } else {
            is(&frame.version, &version)
        };
        if !is_beside {
            let now = self.anothers(asks).await;
            let is_another =
                now.is_ok_and(|now| now.is_some_and(|it| !is(&frame.version, &it.version)));
            return self.stale(asks, is_another || self.is_another_tried(asks, frame).await);
        }
        let person = asks.person();
        let said = if is_yes {
            let _one_at_a_time = self.lock(person).await;
            self.parts.openings.yes(person, &version, epoch).await
        } else {
            self.parts.openings.no(person, &version, epoch).await
        };
        match said {
            Ok(Stands::Joined) if is_yes => self.piece(asks, "", |_| widget::kept().goes()),
            Ok(Stands::Ended) if !is_yes => self.piece(asks, "", |_| widget::removed().goes()),
            // Another answer came first.
            Ok(Stands::Joined | Stands::Ended) => self.trial_now(asks, frame, None).await,
            Err(problem) => self.refuses_an_answer(asks, frame, &problem).await,
        }
    }

    async fn refuses_an_answer(
        &self,
        asks: &Asks<'_>,
        frame: &InFrame,
        problem: &Problem,
    ) -> Answer {
        let Some((says, why)) = refusal(problem) else {
            return self.parts.frame.manage_has_no_such_page();
        };
        match self.anothers(asks).await {
            Ok(Some(it)) => self.trial_of_anothers(asks, frame, &it, Some((says, &why))),
            Ok(None) => self.trial_now(asks, frame, None).await,
            Err(unclear) => self.parts.frame.manage_failed(&unclear),
        }
    }

    /// On `app`: how things stand, and above it why the button did not work.
    async fn refuses(&self, asks: &Asks<'_>, problem: &Problem) -> Answer {
        match refusal(problem) {
            Some((says, why)) => self.wish_now(asks, Some((says, &why))).await,
            None => self.parts.frame.manage_has_no_such_page(),
        }
    }
}
