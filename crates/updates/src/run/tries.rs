//! One try to build a version again on the new release.

use super::Updates;
use super::look::Begun;
use super::proof::names_a_label;
use super::record::{Going, Halt, after, not_now};
use crate::plan::{Event, VersionEvent};
use yours_core::files::{MadeOf, NoWay, made_of};
use yours_core::ids::{BuildHash, Hash, PointId, ReleaseId, UpdateId, VersionId};
use yours_core::ports::fleet::Retire;
use yours_core::ports::ledger::{LedgerError, change_version};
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

    /// The clean point of the invented school that this release was made with.
    pub(super) async fn school(&self, release: &ReleaseId) -> Result<PointId, Halt> {
        let base = self.parts.ledger.base(release).await.map_err(not_now)?;
        let missing = || Halt::NotNow(format!("the release {release} has no school"));
        Ok(base.ok_or_else(missing)?.school)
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
        let version = id_of(&going.record.id, id, parent, number).map_err(not_now)?;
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
        self.begin_try(going, id, version, &begins).await?;
        // What a go that was cut off has left.
        self.retire_version(version).await?;

        let ends_without = |why| {
            let ends = about(VersionEvent::NotUsable { number });
            vec![ends, about(VersionEvent::TryFails { number, why })]
        };
        let order = self.order(going, id, version.clone(), (parent, number));
        let order = match order.await? {
            Ok(order) => order,
            Err(why) => return self.tell(going, &ends_without(why)).await.map_err(not_now),
        };
        let events = match self.parts.build.one_try(&order).await {
            // By another check than the one that was ordered, a wrong version could pass.
            Ok(built) if built.build.check != order.check => {
                return Err(not_now("the new build came back with another check"));
            }
            Ok(built) => {
                let (build, how) = (built.build.hash.clone(), built.how);
                let row = new_row(&order, built);
                let there = self.parts.ledger.version(&row.id).await.map_err(not_now)?;
                if there.as_ref().is_some_and(|there| there.build.is_some()) {
                    return Err(not_now("somebody else has saved this new version"));
                }
                let saved = self.parts.ledger.replace_version(there.as_ref(), &row);
                let saved = saved.await;
                saved.map_err(not_now)?;
                let version = row.id;
                vec![about(VersionEvent::Built {
                    number,
                    version,
                    build,
                    how,
                })]
            }
            Err(NoBuild::NotUsable { why }) => ends_without(LastFailure::NotUsable { why }),
            Err(NoBuild::NoAnswer) => vec![about(VersionEvent::NoAnswer { number })],
            Err(NoBuild::NotNow { why }) => return Err(Halt::Unclear(why)),
            Err(NoBuild::Ours { why }) => return Err(Halt::NotNow(why)),
        };
        self.tell(going, &events).await.map_err(not_now)
    }

    /// The build of the try before is removed first: once the new try is stored, nobody knows it any more. The
    /// owner may still change a no about it into a yes. So nobody can answer from here on, and if somebody just
    /// did, this try does not begin and nothing is removed. If the program ends before the new try is stored, the
    /// row of the version says already that its build is gone, and `owner_says` looks there.
    async fn begin_try(
        &self,
        going: &mut Going,
        id: &VersionId,
        version: &VersionId,
        begins: &[Event],
    ) -> Result<(), Halt> {
        let alone = self.alone_with(going).await.map_err(not_now)?;
        let next = after(going, begins).map_err(not_now)?;
        if let Some(before) = the_tries(&going.record, id) {
            let made = made_by(&going.record.id, id, before).map_err(not_now)?;
            if made != *version {
                self.forget_build(&made).await?;
                self.retire_version(&made).await?;
            }
        }
        self.store(&alone, going, next).await.map_err(not_now)
    }

    /// The fleet does this last, after the points. It still finds them: each one names the version. Whatever
    /// somebody else changes in the row meanwhile stays, and the build goes all the same: all of it is removed next.
    async fn forget_build(&self, id: &VersionId) -> Result<(), Halt> {
        let ledger = &*self.parts.ledger;
        let Some(row) = ledger.version(id).await.map_err(not_now)? else {
            return Ok(());
        };
        let gone = |row: &VersionRecord| {
            row.build.is_some().then(|| VersionRecord {
                build: None,
                ..row.clone()
            })
        };
        let changed = change_version(ledger, row, gone).await;
        let _ = changed.map_err(not_now)?;
        Ok(())
    }

    /// Whether the newest build of this version is still there for its people.
    pub(super) async fn has_its_build(
        &self,
        record: &UpdateRecord,
        id: &VersionId,
    ) -> Result<bool, LedgerError> {
        let Some(Try::Built(new)) = the_tries(record, id).map(|tries| &tries.last) else {
            return Ok(false);
        };
        let row = self.parts.ledger.version(&new.version).await?;
        Ok(row.is_some_and(|row| row.build.is_some()))
    }

    /// The inner `Err`: its check doesn't fit the new release, so nobody is asked for a build.
    async fn order(
        &self,
        going: &mut Going,
        id: &VersionId,
        version: VersionId,
        (parent, number): (Option<&BuildHash>, u8),
    ) -> Result<Result<TryOrder, LastFailure>, Halt> {
        let old = self.row(id).await?;
        let parent = self.new_parent(&going.record, &old.parent, parent);
        let (parent, old_parent) = (parent.await?, self.old_parent(&old).await?);
        let release = self.release(&going.record.to).await?;
        let on = (&release, &parent.version);
        let check = match self.new_check(going, &old, on).await? {
            Ok(check) => check,
            Err(why) => return Ok(Err(why)),
        };
        let row = going.record.versions.get(id);
        let last_failure = row.and_then(|row| row.last_failure.clone());
        Ok(Ok(TryOrder {
            parent,
            old_parent,
            check,
            old,
            version,
            release: going.record.to.clone(),
            number,
            last_failure: last_failure.filter(|why| !names_a_label(why, &release.label_renames)),
        }))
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
        let itself = made_of.builds.last().map(|itself| &itself.hash);
        // The tries say which build has passed. With another one in the row, the new version would say that it is built
        // on the one, and stand on the other.
        if itself != build {
            return Err(not_now("what the version is built on has another build"));
        }
        Ok(NewParent {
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
