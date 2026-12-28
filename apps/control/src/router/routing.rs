//! Gather trusted facts, then let core choose the destination. Never turn a lookup error into main.

use super::{Router, Show, ViewError};
use yours_core::access::PersonAccess;
use yours_core::choice::{self, Address, Destination, Notice, VersionFacts, Wanted};
use yours_core::ids::{Epoch, PersonId, ReleaseId};
use yours_core::ports::ledger::LedgerError;
use yours_core::ports::live::{Session, StoreError};
use yours_core::secret::Secret;
use yours_core::serves::{AppVersion, Serves, World};
use yours_core::version::{Sharing, VersionRecord, WishWords};

pub(super) struct Route {
    pub session: Session,
    pub access: PersonAccess,
    pub destination: Destination,
    /// The wish whose version answers. `None`: the main app does.
    pub wish: Option<Shown>,
    pub binding: Binding,
}

/// The wish whose version somebody sees.
pub(super) struct Shown {
    pub words: WishWords,
    pub author: PersonId,
}

/// Bind both the selected right and the displayed app, including a fallback from a broken trial.
#[derive(Clone, PartialEq, Eq)]
pub(super) struct Binding {
    pub version: AppVersion,
    pub epoch: Epoch,
    pub displayed: AppVersion,
    pub pass_epoch: Epoch,
    pub release: ReleaseId,
}

impl Router {
    pub(super) async fn session(&self, key: &Secret<String>) -> Result<Session, ViewError> {
        let session = self.outside.live.session(key, self.outside.clock.now());
        let session = tokio::time::timeout(self.settings.request_time, session)
            .await
            .map_err(|_| StoreError::Failed {
                why: "session lookup timed out".into(),
            })??
            .ok_or(ViewError::NoSession)?;
        if session.until <= self.outside.clock.now() {
            return Err(ViewError::NoSession);
        }
        Ok(session)
    }

    pub(super) async fn route(&self, key: &Secret<String>, show: Show) -> Result<Route, ViewError> {
        tokio::time::timeout(self.settings.request_time, self.read_route(key, show))
            .await
            .map_err(|_| {
                ViewError::Store(StoreError::Failed {
                    why: "routing lookup timed out".into(),
                })
            })?
    }

    async fn read_route(&self, key: &Secret<String>, show: Show) -> Result<Route, ViewError> {
        let session = self.session(key).await?;
        let access = self
            .outside
            .live
            .access(&World::Live, &session.person)
            .await?
            .ok_or(ViewError::NoSession)?;
        let release = self.outside.release.live(&World::Live).await?.release;
        let wanted = match show {
            Show::NormalApp => Wanted::Main {
                epoch: access.epoch(),
            },
            Show::Current => choice::wanted(Address::App, &access, self.outside.clock.now())
                .map_err(|_| ViewError::NoTrial)?,
            Show::Trial => choice::wanted(Address::Try, &access, self.outside.clock.now())
                .map_err(|_| ViewError::NoTrial)?,
        };
        let (destination, wish) = self.destination(wanted, &session, &release).await?;
        let (version, epoch) = right(&access, show, self.outside.clock.now())?;
        let binding = Binding {
            version,
            epoch,
            displayed: destination.serves.app_version(),
            pass_epoch: destination.epoch,
            release,
        };
        Ok(Route {
            session,
            access,
            destination,
            wish,
            binding,
        })
    }

    /// What our own page says around the app. A request to the app needs it only when its view is over.
    pub(super) async fn notice(
        &self,
        route: &Route,
        show: Show,
    ) -> Result<Option<Notice>, ViewError> {
        if show != Show::Current || route.destination.notice.is_some() {
            return Ok(route.destination.notice);
        }
        let updates = self.outside.ledger.updates();
        let updates = tokio::time::timeout(self.settings.request_time, updates).await;
        let updates = updates.map_err(|_| LedgerError::Failed {
            why: "reading the updates timed out".into(),
        })??;
        let (person, live) = (&route.session.person, &route.binding.release);
        let notice = choice::after_the_update(person, &route.access, live, &updates);
        Ok(notice)
    }

    async fn destination(
        &self,
        wanted: Wanted,
        session: &Session,
        release: &ReleaseId,
    ) -> Result<(Destination, Option<Shown>), ViewError> {
        match wanted {
            Wanted::Main { epoch } => {
                let destination = Destination {
                    serves: Serves::Everyone {
                        release: release.clone(),
                    },
                    epoch,
                    notice: None,
                };
                Ok((destination, None))
            }
            Wanted::Version(wanted) => {
                let record = self
                    .outside
                    .ledger
                    .version(&wanted.version)
                    .await?
                    .ok_or(LedgerError::Missing)?;
                if self.is_taken_back(&session.person, &record).await? {
                    let destination = Destination {
                        serves: Serves::Everyone {
                            release: release.clone(),
                        },
                        epoch: wanted.main_epoch,
                        notice: Some(Notice::TakenBack),
                    };
                    return Ok((destination, None));
                }
                let mut is_shared = false;
                if record.sharing == Sharing::Shared
                    && let Some(build) = record.build
                {
                    is_shared = self
                        .outside
                        .ledger
                        .approval(&build.hash)
                        .await?
                        .is_some_and(|approval| {
                            approval.build == build.hash && approval.taken_back.is_none()
                        });
                }
                let facts = VersionFacts {
                    is_shared,
                    cannot_start: record.cannot_start,
                };
                let destination = wanted.destination(&session.person, facts, release);
                let is_main = destination.serves.app_version() == AppVersion::Main;
                let shown = Shown {
                    words: record.words,
                    author: record.author,
                };
                Ok((destination, (!is_main).then_some(shown)))
            }
        }
    }

    /// Does this person use a change of somebody else that an owner has taken back (spec 13)? It is the same question for a trial.
    /// **Without an answer nobody gets the version.** Whoever made it is not asked about: it stays theirs.
    async fn is_taken_back(
        &self,
        person: &PersonId,
        version: &VersionRecord,
    ) -> Result<bool, LedgerError> {
        if version.author == *person {
            return Ok(false);
        }
        let wish = self.outside.ledger.shared_wish(&version.family).await?;
        Ok(wish.is_some_and(|wish| wish.is_taken_back()))
    }
}

fn right(
    access: &PersonAccess,
    show: Show,
    now: yours_core::time::Time,
) -> Result<(AppVersion, Epoch), ViewError> {
    match show {
        Show::Current | Show::NormalApp => Ok((access.version().clone(), access.epoch())),
        Show::Trial => {
            let trial = access.trial_at(now).ok_or(ViewError::NoTrial)?;
            Ok((AppVersion::Wish(trial.version.clone()), trial.epoch))
        }
    }
}
