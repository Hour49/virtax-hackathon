//! What can be done next.

use super::standing::{
    Parent, candidate, has_another, is_out_of_goes, last_try, old_version, open, parent, result,
    rounds, tries_on,
};
use super::{InUse, MOST_ROUNDS, Versions, Work};
use yours_core::ids::{BuildHash, VersionId};
use yours_core::version::{Tries, Try, UpdateRecord, UpdateState, VersionResult};

/// Work on versions needs the migrated copy, and the list of a running switch is fixed. After the
/// switch, the tries go on.
pub(super) fn is_open_for_versions(state: UpdateState) -> bool {
    match state {
        UpdateState::Migrated
        | UpdateState::VersionsTested
        | UpdateState::Ready
        | UpdateState::Done => true,
        UpdateState::Planned
        | UpdateState::Copied
        | UpdateState::Switching
        | UpdateState::Stopped => false,
    }
}

/// What is left to do for the versions, parents first. Nothing before the database changes, during
/// the switch, and after the update was stopped.
pub fn work(record: &UpdateRecord, versions: &Versions) -> Vec<Work> {
    let mut all = Vec::new();
    if !is_open_for_versions(record.state) {
        return all;
    }
    for id in versions.parents_first() {
        let Some(info) = versions.get(id) else {
            continue;
        };
        if let Parent::Ready(parent) = parent(record, versions, info) {
            let tries = tries_on(record, id, &parent);
            all.extend(on_new_version(record, id, info, parent, tries));
        }
        if needs_old_version(record, versions, id) {
            all.push(Work::TestOldVersion {
                version: id.clone(),
                build: info.build.clone(),
            });
        }
    }
    all
}

/// We know that its people can't go to a new version now, and not if they can stay. After the last round
/// it stays unknown, and counts as unsafe.
pub(crate) fn needs_old_version(
    record: &UpdateRecord,
    versions: &Versions,
    id: &VersionId,
) -> bool {
    let result = result(record, versions, id);
    result.is_some_and(|result| result != VersionResult::Passed)
        && old_version(record, versions, id).is_none()
        && versions
            .get(id)
            .is_some_and(|info| rounds(record, id, &info.build) < MOST_ROUNDS)
}

fn on_new_version(
    record: &UpdateRecord,
    id: &VersionId,
    info: &InUse,
    parent: Option<BuildHash>,
    tries: Option<&Tries>,
) -> Option<Work> {
    let build = |number| Work::Build {
        version: id.clone(),
        parent,
        number,
    };
    let Some(tries) = tries else {
        return Some(build(1));
    };
    if tries.last == Try::Running {
        return (!is_out_of_goes(record, id)).then(|| build(tries.number));
    }
    let result = last_try(tries, info);
    if result == Some(VersionResult::Failed) {
        return has_another(tries).then(|| build(tries.number + 1));
    }
    let new = candidate(tries)?;
    let open = open(new, info);
    if !open.parts.is_empty() || !open.records_of.is_empty() {
        let has_round = rounds(record, id, &new.build) < MOST_ROUNDS;
        return has_round.then(|| Work::Test {
            version: id.clone(),
            build: new.build.clone(),
            parts: open.parts,
            records_of: open.records_of,
        });
    }
    let is_asked = result == Some(VersionResult::NeedsPerson) && !record.without_the_owner;
    is_asked.then(|| Work::AskOwner {
        version: id.clone(),
        build: new.build.clone(),
    })
}
