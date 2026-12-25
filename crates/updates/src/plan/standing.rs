//! How a version stands: what follows from the record, and is never stored.

use super::comparison::whole;
use super::{Decision, GoesTo, InUse, MOST_GOES, MOST_ROUNDS, MOST_TRIES, Versions, decide};
use std::collections::BTreeSet;
use yours_core::ids::{BuildHash, PersonId, VersionId};
use yours_core::serves::AppVersion;
use yours_core::version::{
    Candidate, OldVersionSafety, Part, TestedVersion, Tries, Try, UpdateRecord, UpdateState,
    Verdict, VersionResult,
};

/// The answers about a build that are still missing or unsure.
#[derive(Default)]
pub(super) struct Open {
    pub parts: BTreeSet<Part>,
    pub records_of: BTreeSet<PersonId>,
}

/// What a version can be built on.
pub(super) enum Parent {
    /// `None`: the main app of the new release.
    Ready(Option<BuildHash>),
    /// It has no new version that people go to.
    GivesNone,
    NotKnownYet,
}

pub(super) fn tries<'a>(record: &'a UpdateRecord, id: &VersionId) -> Option<&'a Tries> {
    record.versions.get(id)?.tries.as_ref()
}

/// How many rounds of tests of this build have begun.
pub fn rounds(record: &UpdateRecord, id: &VersionId, build: &BuildHash) -> u8 {
    let row = record.versions.get(id);
    let begun = row.and_then(|row| row.rounds.get(build));
    begun.copied().unwrap_or(0)
}

/// Its last try came to no end in any go, so nobody begins it again.
pub(super) fn is_out_of_goes(record: &UpdateRecord, id: &VersionId) -> bool {
    let row = record.versions.get(id);
    row.is_some_and(|row| {
        let is_running = row
            .tries
            .as_ref()
            .is_some_and(|tries| tries.last == Try::Running);
        is_running && row.goes >= MOST_GOES
    })
}

pub(super) fn candidate(tries: &Tries) -> Option<&Candidate> {
    match &tries.last {
        Try::Built(candidate) => Some(candidate),
        Try::Running | Try::NotUsable => None,
    }
}

pub(super) fn parent(record: &UpdateRecord, versions: &Versions, info: &InUse) -> Parent {
    let AppVersion::Wish(id) = &info.parent else {
        return Parent::Ready(None);
    };
    match result(record, versions, id) {
        None => Parent::NotKnownYet,
        Some(VersionResult::Passed) => match tries(record, id).and_then(candidate) {
            Some(new) => Parent::Ready(Some(new.build.clone())),
            None => Parent::GivesNone,
        },
        Some(
            VersionResult::Failed
            | VersionResult::NeedsPerson
            | VersionResult::ParentFailed
            | VersionResult::Unsure,
        ) => Parent::GivesNone,
    }
}

fn parts_of(info: &InUse) -> impl Iterator<Item = Part> {
    let has_parent = info.parent != AppVersion::Main;
    let all = [
        Part::OwnCheck,
        Part::ParentChecks,
        Part::OwnerChecks,
        Part::Comparison,
    ];
    all.into_iter()
        .filter(move |part| has_parent || *part != Part::ParentChecks)
}

/// Without an answer, and with one that says nothing.
fn is_open(verdict: Option<&Verdict>) -> bool {
    match verdict {
        None | Some(Verdict::Unsure) => true,
        Some(Verdict::Passed | Verdict::LooksDifferent | Verdict::Failed) => false,
    }
}

pub(super) fn open(new: &Candidate, info: &InUse) -> Open {
    let people = info.people.iter();
    Open {
        parts: parts_of(info)
            .filter(|part| is_open(new.found.get(part)))
            .collect(),
        records_of: people
            .filter(|person| is_open(new.records_of.get(*person)))
            .cloned()
            .collect(),
    }
}

/// What the tests say about this build, before anybody asks the owner. `None`: some have no answer
/// yet, and none has failed. The records of somebody who joined later are about them only.
pub(super) fn tested(new: &Candidate, info: &InUse) -> Option<Verdict> {
    let parts = parts_of(info).map(|part| new.found.get(&part));
    let people = info.people.iter().map(|person| new.records_of.get(person));
    let all: Vec<Option<&Verdict>> = parts.chain(people).collect();
    if all.contains(&Some(&Verdict::Failed)) {
        return Some(Verdict::Failed);
    }
    let all: Option<Vec<Verdict>> = all.into_iter().map(|verdict| verdict.copied()).collect();
    match all.map(whole) {
        // Nothing is wrong, and nobody has seen all of it with live data. So the owner reads that first.
        Some(Verdict::Passed) if new.not_seen.check_step.is_some() => Some(Verdict::LooksDifferent),
        all => all,
    }
}

/// Has a test asked for a person? Without one, the owner only has to read something, and there is no "no".
pub(super) fn has_a_no(new: &Candidate) -> bool {
    let mut found = new.found.values();
    found.any(|verdict| *verdict == Verdict::LooksDifferent)
}

/// The result of the last try on this build of its parent. `None`: it has not ended.
pub(crate) fn last_try(tries: &Tries, info: &InUse) -> Option<VersionResult> {
    let new = match &tries.last {
        Try::Running => return None,
        Try::NotUsable => return Some(VersionResult::Failed),
        Try::Built(new) => new,
    };
    let owner = new.owner.as_ref().map(|answer| answer.is_fine);
    Some(match (tested(new, info)?, owner) {
        (Verdict::Failed, _) => VersionResult::Failed,
        (Verdict::Unsure, _) => VersionResult::Unsure,
        (Verdict::Passed, _) | (Verdict::LooksDifferent, Some(true)) => VersionResult::Passed,
        (Verdict::LooksDifferent, Some(false)) => VersionResult::Failed,
        (Verdict::LooksDifferent, None) => VersionResult::NeedsPerson,
    })
}

/// What a person has to decide about a new build.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Doubt {
    Page,
    /// Without the wish, its check does not fail as it should, so it proves nothing.
    Check,
    CheckAndPage,
    /// Every test has passed, but no world with live data could do its check to the end. It is no question: the owner
    /// reads it (spec 05, "What nobody saw with live data").
    NobodySaw,
}

/// The first step of its check that no world with live data could do, in our words. About its last build.
pub fn nobody_saw(row: &TestedVersion) -> Option<&str> {
    let new = row.tries.as_ref().and_then(candidate)?;
    new.not_seen.check_step.as_deref()
}

/// `None`: the tests of its last build have found neither.
pub fn doubt(row: &TestedVersion) -> Option<Doubt> {
    let new = row.tries.as_ref().and_then(candidate)?;
    let is_open = |part| new.found.get(&part) == Some(&Verdict::LooksDifferent);
    match (is_open(Part::OwnCheck), is_open(Part::Comparison)) {
        (true, true) => Some(Doubt::CheckAndPage),
        (true, false) => Some(Doubt::Check),
        (false, true) => Some(Doubt::Page),
        (false, false) => nobody_saw(row).map(|_| Doubt::NobodySaw),
    }
}

/// The owner said no to a build whose check proves nothing. Each other build has the same check, so none comes. They
/// were asked when every test had its answer and none had failed, so what fails later changes nothing about it.
pub(crate) fn no_is_final(tries: &Tries) -> bool {
    candidate(tries).is_some_and(|new| {
        new.found.get(&Part::OwnCheck) == Some(&Verdict::LooksDifferent)
            && new.owner.as_ref().is_some_and(|answer| !answer.is_fine)
    })
}

/// Has the last try failed itself? While it is built and tested, `result` is still that of the one before.
pub(crate) fn last_has_failed(tries: &Tries) -> bool {
    match &tries.last {
        Try::Running => false,
        Try::NotUsable => true,
        Try::Built(new) => {
            let mut verdicts = new.found.values().chain(new.records_of.values());
            verdicts.any(|verdict| *verdict == Verdict::Failed)
                || new.owner.as_ref().is_some_and(|answer| !answer.is_fine)
        }
    }
}

/// Can another try come after this one, if it has failed?
pub(super) fn has_another(tries: &Tries) -> bool {
    tries.number < MOST_TRIES && !no_is_final(tries)
}

/// The tries on this build of the parent. Those on an older one were for something that is gone.
pub(super) fn tries_on<'a>(
    record: &'a UpdateRecord,
    id: &VersionId,
    parent: &Option<BuildHash>,
) -> Option<&'a Tries> {
    tries(record, id).filter(|tries| tries.parent == *parent)
}

/// How a version came through so far. `None`: we don't know it yet, also when we don't know it of its
/// parent. While a second or third try is on its way, the last one counts.
pub fn result(record: &UpdateRecord, versions: &Versions, id: &VersionId) -> Option<VersionResult> {
    let info = versions.get(id)?;
    let parent = match parent(record, versions, info) {
        Parent::Ready(build) => build,
        Parent::GivesNone => return Some(VersionResult::ParentFailed),
        Parent::NotKnownYet => return None,
    };
    let tries = tries_on(record, id, &parent)?;
    if let (Some(new), None) = (candidate(tries), last_try(tries, info))
        && rounds(record, id, &new.build) >= MOST_ROUNDS
    {
        // Nobody asks again, so what is missing stays unknown.
        return Some(VersionResult::Unsure);
    }
    if is_out_of_goes(record, id) {
        return Some(VersionResult::Unsure);
    }
    // A next try begins only after the last one failed.
    let before = (tries.number > 1).then_some(VersionResult::Failed);
    last_try(tries, info).or(before)
}

/// After a yes, its people can go to a new version, or one can be built for them: the owner is asked about it, or
/// about one that it is built on.
pub(crate) fn waits_for_the_owner(
    record: &UpdateRecord,
    versions: &Versions,
    id: &VersionId,
) -> bool {
    match result(record, versions, id) {
        Some(VersionResult::NeedsPerson) => true,
        Some(VersionResult::ParentFailed) => match versions.get(id).map(|info| &info.parent) {
            Some(AppVersion::Wish(parent)) => waits_for_the_owner(record, versions, parent),
            Some(AppVersion::Main) | None => false,
        },
        Some(VersionResult::Passed | VersionResult::Failed | VersionResult::Unsure) | None => false,
    }
}

/// What the test of the old version says, if the people still use the build that was tested.
pub(crate) fn old_version(
    record: &UpdateRecord,
    versions: &Versions,
    id: &VersionId,
) -> Option<OldVersionSafety> {
    let test = record.versions.get(id)?.old_version.as_ref()?;
    (test.build == versions.get(id)?.build).then_some(test.safety)
}

/// Is another try possible, or on its way? For a version whose parent is ready.
fn has_tries_left(record: &UpdateRecord, versions: &Versions, id: &VersionId) -> bool {
    let (Some(tries), Some(info)) = (tries(record, id), versions.get(id)) else {
        return true;
    };
    has_another(tries) || last_try(tries, info) != Some(VersionResult::Failed)
}

/// What happens to the people of a version. Without a result it is as for `Unsure`.
pub fn decision(record: &UpdateRecord, versions: &Versions, id: &VersionId) -> Decision {
    decide(
        result(record, versions, id).unwrap_or(VersionResult::Unsure),
        old_version(record, versions, id).unwrap_or(OldVersionSafety::Unsafe),
        has_tries_left(record, versions, id),
    )
}

/// Where everyone goes at the switch, in the same order and with nobody left out. `people` are the
/// rows of the live database, read after its gate was closed. Whoever joined a version after its
/// tests has no test of their own records, so they don't go to the new one yet. A version that is
/// not part of the update gives way to the main app.
pub fn people(
    record: &UpdateRecord,
    versions: &Versions,
    people: &[(PersonId, AppVersion)],
) -> Vec<(PersonId, AppVersion)> {
    let goes_to = |person: &PersonId, id: &VersionId| {
        let new = tries(record, id).and_then(candidate);
        let has_records = |new: &&Candidate| new.records_of.get(person) == Some(&Verdict::Passed);
        let is_safe = old_version(record, versions, id) == Some(OldVersionSafety::Safe);
        let old = || match is_safe {
            true => AppVersion::Wish(id.clone()),
            false => AppVersion::Main,
        };
        match decision(record, versions, id).goes_to {
            GoesTo::NewVersion => match new.filter(has_records) {
                Some(new) => AppVersion::Wish(new.version.clone()),
                None => old(),
            },
            GoesTo::OldVersion => old(),
            GoesTo::MainApp => AppVersion::Main,
        }
    };
    let rows = people.iter().map(|(person, uses)| {
        let to = match uses {
            AppVersion::Main => AppVersion::Main,
            AppVersion::Wish(id) => goes_to(person, id),
        };
        (person.clone(), to)
    });
    rows.collect()
}

/// The old versions that nobody may use with the new release: they have no new one that passed, and no
/// test shows that they are safe. When the update is over, no try is left for any of them.
pub fn left_behind(record: &UpdateRecord, versions: &Versions) -> BTreeSet<VersionId> {
    if record.state != UpdateState::Done {
        return BTreeSet::new();
    }
    let all = versions.parents_first().into_iter();
    all.filter(|id| decision(record, versions, id).goes_to == GoesTo::MainApp)
        .cloned()
        .collect()
}

/// The versions that stay impossible, so the ledger's `cannot_start` is set for them: the old build
/// was found unsafe, and no try is left for the version, or for the one it is built on. Nobody is in
/// here before the switch, because until then all old versions work.
pub fn cannot_start(record: &UpdateRecord, versions: &Versions) -> BTreeSet<VersionId> {
    let (mut given_up, mut impossible) = (BTreeSet::new(), BTreeSet::new());
    if record.state != UpdateState::Done {
        return impossible;
    }
    for id in versions.parents_first() {
        let is_given_up = match result(record, versions, id) {
            Some(VersionResult::Failed) => !has_tries_left(record, versions, id),
            Some(VersionResult::ParentFailed) => {
                let parent = versions.get(id).map(|info| &info.parent);
                matches!(parent, Some(AppVersion::Wish(parent)) if given_up.contains(parent))
            }
            Some(VersionResult::Passed | VersionResult::NeedsPerson | VersionResult::Unsure)
            | None => false,
        };
        if is_given_up {
            given_up.insert(id);
            if old_version(record, versions, id) == Some(OldVersionSafety::Unsafe) {
                impossible.insert(id.clone());
            }
        }
    }
    impossible
}
