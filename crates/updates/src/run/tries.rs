//! One try to build a version again on the new release.

use super::Updates;
use super::look::Begun;
use super::record::{Going, Halt, not_now};
use crate::plan::{Event, VersionEvent};
use yours_core::files::{MadeOf, NoWay, made_of};
use yours_core::ids::{BuildHash, Hash, PointId, ReleaseId, UpdateId, VersionId};
use yours_core::ports::fleet::Retire;
use yours_core::ports::ledger::LedgerError;
use yours_core::ports::updates::{BuiltAgain, NewParent, NoBuild, TryOrder};
use yours_core::ports::versions::LastFailure;
use yours_core::serves::AppVersion;
use yours_core::text::Invalid;
use yours_core::version::{
    Build, BuiltOn, Sharing, Tries, Try, UpdateRecord, VersionRecord, WishState,
};

/// As long as a random ID.
const ID_LENGTH: usize = 32;

/// The ID of what this try makes. The same try always gives the same, so what a crash left of it can be
/// named.
pub(super) fn id_of(
    update: &UpdateId,
    old: &VersionId,
    parent: Option<&BuildHash>,
    number: u8,
) -> Result<VersionId, Invalid> {
    let parent = parent.map_or("main", |build| build.0.as_str());
    // No ID has a slash in it.
    id_from(&format!("{update}/{old}/{parent}/{number}"))
}

pub(super) fn id_from(name: &str) -> Result<VersionId, Invalid> {
    let hash = Hash::of(name.as_bytes());
    let id: String = hash.as_str().chars().take(ID_LENGTH).collect();
    VersionId::new(id)
}

/// What the last try of this version made, or can have made.
pub(super) fn made_by(
    update: &UpdateId,
    old: &VersionId,
    tries: &Tries,
) -> Result<VersionId, Invalid> {
    id_of(update, old, tries.parent.as_ref(), tries.number)
}

pub(super) fn build_of(row: &VersionRecord) -> Result<&Build, Halt> {
    let missing = || Halt::NotNow(format!("the version {} has no build", row.id));
    row.build.as_ref().ok_or_else(missing)
}

fn the_tries<'a>(record: &'a UpdateRecord, id: &VersionId) -> Option<&'a Tries> {
    record.versions.get(id)?.tries.as_ref()
}

/// How often this try has begun.
fn goes(record: &UpdateRecord, id: &VersionId, (parent, number): (Option<&BuildHash>, u8)) -> u8 {
    let is_it = |tries: &Tries| tries.number == number && tries.parent.as_ref() == parent;
    let row = record.versions.get(id);
    let row = row.filter(|row| row.tries.as_ref().is_some_and(is_it));
    row.map_or(0, |row| row.goes)
}

impl Updates {
    pub(super) async fn row(&self, id: &VersionId) -> Result<VersionRecord, Halt> {
        let row = self.parts.ledger.version(id).await.map_err(not_now)?;
        row.ok_or_else(|| not_now(LedgerError::Missing))
    }

    /// The clean point of the main app of this release, if it is still there.
    pub(super) async fn base(&self, release: &ReleaseId) -> Result<Option<PointId>, Halt> {
        let base = self.parts.ledger.base(release).await.map_err(not_now)?;
        Ok(base.map(|base| base.point))
    }

    /// Everything of this version is gone, and its row stays without a build.
    pub(super) async fn retire_version(&self, id: &VersionId) -> Result<(), Halt> {
        let what = Retire::Version(id.clone());
        self.parts.fleet.retire(&what).await.map_err(not_now)
    }

    pub(super) async fn one_try(
        &self,
        going: &mut Going,
        id: &VersionId,
        parent: Option<&BuildHash>,
        number: u8,
    ) -> Result<(), Halt> {
        let update = going.record.id.clone();
        let version = id_of(&update, id, parent, number).map_err(not_now)?;
        if let Some(before) = the_tries(&going.record, id) {
            let made = made_by(&update, id, before).map_err(not_now)?;
            if made != version {
                // Once the new try is stored, nobody knows this one any more.
                self.retire_version(&made).await?;
            }
        }
        let go = goes(&going.record, id, (parent, number)) + 1;
        let ended = self.one_go(going, id, &version, (parent, number), go).await;
        let begun = Begun {
            version: id,
            made: Some(&version),
            given_back: VersionEvent::GoGivenBack { number, go },
        };
        self.settle(going, begun, ended).await
    }

    async fn one_go(
        &self,
        going: &mut Going,
        id: &VersionId,
        version: &VersionId,
        (parent, number): (Option<&BuildHash>, u8),
        go: u8,
    ) -> Result<(), Halt> {
        let about = |event| Event::Version(id.clone(), event);
        let begins = VersionEvent::TryBegins {
            parent: parent.cloned(),
            number,
        };
        let begins = [about(begins), about(VersionEvent::GoBegins { number, go })];
        self.tell(going, &begins).await.map_err(not_now)?;
        // What a go that was cut off has left.
        self.retire_version(version).await?;

        let order = self
            .order(&going.record, id, version.clone(), (parent, number))
            .await?;
        let events = match self.parts.build.one_try(&order).await {
            Ok(built) => {
                let (build, how) = (built.build.hash.clone(), built.how);
                let row = new_row(&order, built);
                let saved = self.parts.ledger.save_version(&row).await;
                saved.map_err(not_now)?;
                let version = row.id;
                vec![about(VersionEvent::Built {
                    number,
                    version,
                    build,
                    how,
                })]
            }
            Err(NoBuild::NotUsable { why }) => {
                let why = LastFailure::NotUsable { why };
                let ends = about(VersionEvent::NotUsable { number });
                vec![ends, about(VersionEvent::TryFails { number, why })]
            }
            Err(NoBuild::NotNow { why }) => return Err(Halt::Unclear(why)),
            Err(NoBuild::Ours { why }) => return Err(Halt::NotNow(why)),
        };
        self.tell(going, &events).await.map_err(not_now)
    }

    async fn order(
        &self,
        record: &UpdateRecord,
        id: &VersionId,
        version: VersionId,
        (parent, number): (Option<&BuildHash>, u8),
    ) -> Result<TryOrder, Halt> {
        let old = self.row(id).await?;
        let row = record.versions.get(id);
        Ok(TryOrder {
            parent: self.new_parent(record, &old.parent, parent).await?,
            old_parent: self.old_parent(&old).await?,
            old,
            version,
            release: record.to.clone(),
            number,
            last_failure: row.and_then(|row| row.last_failure.clone()),
        })
    }

    /// `None`: something of it is gone, and nothing brings it back. The last step of a switch removes the clean point
    /// of the release before, so that is so for whatever an update has left behind there.
    async fn old_parent(&self, old: &VersionRecord) -> Result<Option<MadeOf>, Halt> {
        let release = &build_of(old)?.release;
        match made_of(&*self.parts.ledger, &old.parent, release).await {
            Ok(made_of) => Ok(Some(made_of)),
            Err(NoWay::NotBuilt(_) | NoWay::NoBase(_)) => Ok(None),
            Err(NoWay::Ledger(error)) => Err(not_now(error)),
        }
    }

    async fn new_parent(
        &self,
        record: &UpdateRecord,
        old: &AppVersion,
        build: Option<&BuildHash>,
    ) -> Result<NewParent, Halt> {
        let (version, on) = if let (AppVersion::Wish(old), Some(build)) = (old, build) {
            let new = the_tries(record, old).and_then(|tries| match &tries.last {
                Try::Built(new) if new.build == *build => Some(new.version.clone()),
                Try::Built(_) | Try::Running | Try::NotUsable => None,
            });
            let missing = || not_now("what the version is built on is not there");
            let new = new.ok_or_else(missing)?;
            (AppVersion::Wish(new), BuiltOn::Version(build.clone()))
        } else {
            (AppVersion::Main, BuiltOn::Release(record.to.clone()))
        };
        let made_of = made_of(&*self.parts.ledger, &version, &record.to).await;
        let made_of = made_of.map_err(not_now)?;
        let itself = made_of.builds.last().map(|build| &build.clean_point);
        Ok(NewParent {
            point: itself.unwrap_or(&made_of.main).clone(),
            version,
            on,
            made_of,
        })
    }
}

/// The same wish of the same person. Nobody shares it before its tests are over.
///
/// An update carries over nothing that nobody said yes to. The ledger may not know of that yes yet, and then
/// the state of the old row would leave this one open for ever.
fn new_row(order: &TryOrder, built: BuiltAgain) -> VersionRecord {
    VersionRecord {
        id: order.version.clone(),
        parent: order.parent.version.clone(),
        state: WishState::Accepted,
        sharing: Sharing::Private,
        cannot_start: false,
        build: Some(built.build),
        ..order.old.clone()
    }
}
