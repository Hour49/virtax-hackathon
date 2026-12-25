//! From one record to the next.

use super::standing::{
    Parent, candidate, has_a_no, has_another, last_try, parent, result, rounds, tested, tries,
};
use super::work::{is_open_for_versions, needs_old_version};
use super::{
    Event, InUse, MOST_COPIES, MOST_GOES, MOST_LOST_SWITCHES, MOST_ROUNDS, Refused, VersionEvent,
    Versions,
};
use std::collections::{BTreeMap, BTreeSet};
use yours_core::ids::{BuildHash, Hash, OperationId, PersonId, VersionId};
use yours_core::ports::versions::LastFailure;
use yours_core::serves::AppVersion;
use yours_core::version::{
    Candidate, How, NotSeen, OldVersionSafety, OldVersionTest, OwnerAnswer, Part, Silence,
    TestedVersion, Tries, Try, UpdateRecord, UpdateState, Verdict, VersionResult,
};

/// The next record. The caller stores it before it does anything else.
///
/// A verdict about a build only gets worse, from `Passed` to `LooksDifferent` to `Failed`, because a
/// test that gives two answers proves nothing. `Unsure` gives way to any other. An old version that
/// was found unsafe stays unsafe.
pub fn apply(
    record: &UpdateRecord,
    versions: &Versions,
    event: &Event,
) -> Result<UpdateRecord, Refused> {
    let mut next = record.clone();
    if let Event::Version(id, event) = event {
        if !is_open_for_versions(record.state) {
            return Err(Refused::WrongState(record.state));
        }
        let info = versions.get(id).ok_or(Refused::UnknownVersion)?;
        Change {
            record,
            versions,
            id,
            info,
        }
        .apply(event, next.versions.entry(id.clone()).or_default())?;
    } else {
        next.state = next_state(record, versions, event)?;
        if let Event::SwitchBegins(operation) = event {
            next.switch = Some(operation.clone());
        }
        if let Event::SwitchPutOff(_) = event {
            next.switch = None;
        }
        if let (Event::SwitchLost { why, .. }, UpdateState::Switching) = (event, record.state) {
            next.lost_switches += 1;
            if next.state == UpdateState::Ready {
                next.switch = None;
            } else {
                next.why_stopped = Some(format!(
                    "during {MOST_LOST_SWITCHES} switches, the live database could not be reached or could not do \
                     its part. It did not refuse the new release. The last reason: {why}"
                ));
            }
        }
        if *event == Event::ClearedUp {
            next.cleared_up = true;
        }
        if *event == Event::WithoutTheOwner {
            next.without_the_owner = true;
        }
        if let Event::SavedSince { copy, people } = event {
            saved_since(&mut next, *copy, people)?;
        }
    }
    Ok(next)
}

/// A step that comes a second time stays where it led to.
fn next_state(
    record: &UpdateRecord,
    versions: &Versions,
    event: &Event,
) -> Result<UpdateState, Refused> {
    use UpdateState::{Copied, Done, Migrated, Planned, Ready, Stopped, Switching, VersionsTested};
    let state = record.state;
    match (event, state) {
        (Event::Copied, Planned | Copied) => Ok(Copied),
        (Event::Migrated { new_app }, Copied | Migrated) => match new_app {
            Verdict::Passed => Ok(Migrated),
            Verdict::Failed => Ok(Stopped),
            Verdict::Unsure | Verdict::LooksDifferent => Err(Refused::WrongVerdict),
        },
        (
            Event::Migrated {
                new_app: Verdict::Failed,
            },
            Stopped,
        ) => Ok(Stopped),
        (Event::WithoutTheOwner | Event::SavedSince { .. }, Migrated) => Ok(Migrated),
        (Event::Tested { without_the_owner }, Migrated) => {
            tests_are_over(record, versions, *without_the_owner)?;
            Ok(VersionsTested)
        }
        (Event::Tested { .. }, VersionsTested) => Ok(VersionsTested),
        (Event::Prepared, VersionsTested | Ready) => Ok(Ready),
        (Event::SwitchBegins(_), Ready) => Ok(Switching),
        (Event::SwitchBegins(operation), Switching) => same_switch(record, operation, Switching),
        (Event::Switched(operation), Switching | Done) => same_switch(record, operation, Done),
        (Event::SwitchNeverHappened(operation), Switching) => {
            same_switch(record, operation, Stopped)
        }
        (Event::SwitchPutOff(operation), Switching) => same_switch(record, operation, Ready),
        (Event::SwitchLost { switch, .. }, Switching) => {
            same_switch(record, switch, after_a_lost_switch(record))
        }
        // The record has forgotten that switch.
        (Event::SwitchPutOff(_) | Event::SwitchLost { .. }, Ready) => Ok(Ready),
        // Only a switch that had begun can have ended like this.
        (Event::SwitchNeverHappened(switch) | Event::SwitchLost { switch, .. }, Stopped)
            if record.switch.is_some() =>
        {
            same_switch(record, switch, Stopped)
        }
        (Event::Stopped, Planned | Copied | Migrated | VersionsTested | Ready | Stopped) => {
            Ok(Stopped)
        }
        (Event::ClearedUp, Done | Stopped) => Ok(state),
        (
            Event::Copied
            | Event::Migrated { .. }
            | Event::Version(..)
            | Event::WithoutTheOwner
            | Event::SavedSince { .. }
            | Event::Tested { .. }
            | Event::Prepared
            | Event::SwitchBegins(_)
            | Event::Switched(_)
            | Event::SwitchNeverHappened(_)
            | Event::SwitchPutOff(_)
            | Event::SwitchLost { .. }
            | Event::Stopped
            | Event::ClearedUp,
            _,
        ) => Err(Refused::WrongState(state)),
    }
}

fn after_a_lost_switch(record: &UpdateRecord) -> UpdateState {
    if record.lost_switches + 1 >= MOST_LOST_SWITCHES {
        UpdateState::Stopped
    } else {
        UpdateState::Ready
    }
}

fn same_switch(
    record: &UpdateRecord,
    operation: &OperationId,
    then: UpdateState,
) -> Result<UpdateState, Refused> {
    if record.switch.as_ref() == Some(operation) {
        Ok(then)
    } else {
        Err(Refused::OtherSwitch)
    }
}

/// Everything else that was found out about these builds stays. The rounds begin again, because the builds had passed.
fn saved_since(
    next: &mut UpdateRecord,
    copy: u8,
    people: &BTreeMap<VersionId, BTreeSet<PersonId>>,
) -> Result<(), Refused> {
    let newest = next.later_copies + 1;
    if copy == newest && newest > 1 {
        // The same again.
        return Ok(());
    }
    if copy != newest + 1 || copy > MOST_COPIES {
        return Err(Refused::NotTheNextCopy);
    }
    next.later_copies += 1;
    for (id, people) in people {
        let row = next.versions.get_mut(id).ok_or(Refused::UnknownVersion)?;
        let Some(Tries {
            last: Try::Built(new),
            ..
        }) = &mut row.tries
        else {
            return Err(Refused::OtherBuild);
        };
        for person in people {
            new.records_of.remove(person);
            new.had_in_the_copy.remove(person);
        }
        row.rounds.remove(&new.build);
    }
    Ok(())
}

/// An unsure version does not hold up the update: its people don't go to the new one.
fn tests_are_over(
    record: &UpdateRecord,
    versions: &Versions,
    without_the_owner: bool,
) -> Result<(), Refused> {
    let which = |is_meant: &dyn Fn(&VersionId) -> bool| -> Vec<VersionId> {
        let all = versions.parents_first().into_iter();
        all.filter(|id| is_meant(id)).cloned().collect()
    };
    let testing = which(&|id| {
        result(record, versions, id).is_none() || needs_old_version(record, versions, id)
    });
    if !testing.is_empty() {
        return Err(Refused::StillTesting(testing));
    }
    let asked = which(&|id| result(record, versions, id) == Some(VersionResult::NeedsPerson));
    if !without_the_owner && !asked.is_empty() {
        return Err(Refused::OwnerIsAsked(asked));
    }
    Ok(())
}

/// Something about one version.
struct Change<'a> {
    record: &'a UpdateRecord,
    versions: &'a Versions,
    id: &'a VersionId,
    info: &'a InUse,
}

impl Change<'_> {
    fn apply(&self, event: &VersionEvent, row: &mut TestedVersion) -> Result<(), Refused> {
        match event {
            VersionEvent::OldVersion { build, safety } => {
                row.old_version = Some(self.old_version(build, *safety)?);
            }
            VersionEvent::TestsBegin { build, round } => {
                self.may_begin_tests(build, *round)?;
                row.rounds.insert(build.clone(), *round);
            }
            VersionEvent::RoundGivenBack { build, round } => {
                let left = self.give_back(build, *round)?;
                row.rounds.insert(build.clone(), left);
            }
            VersionEvent::TryFails { number, why } => {
                fails(row, self.current(*number)?.number, why);
            }
            VersionEvent::TryBegins { parent, number } => begins(row, self.begin(parent, *number)?),
            VersionEvent::GoBegins { number, go } => {
                self.is_running(*number)?;
                may_begin(*go, row.goes, MOST_GOES, &GO)?;
                row.goes = *go;
            }
            VersionEvent::GoGivenBack { number, go } => {
                self.is_running(*number)?;
                row.goes = without(*go, row.goes, &GO)?;
            }
            VersionEvent::NotUsable { number } => {
                row.tries = Some(self.end(*number, Try::NotUsable)?);
            }
            VersionEvent::NoAnswer { number } => self.no_answer(*number, row)?,
            VersionEvent::Built {
                number,
                version,
                build,
                how,
            } => row.tries = Some(self.built(*number, version, build, *how)?),
            VersionEvent::Found {
                build,
                part,
                verdict,
            } => row.tries = Some(self.found(build, part, *verdict)?),
            VersionEvent::NotSeen { build, not_seen } => {
                row.tries = Some(self.not_seen(build, not_seen)?);
            }
            VersionEvent::Silent { build, part, why } => {
                row.tries = Some(self.silent(build, *part, why, row)?);
            }
            VersionEvent::RecordsOf {
                build,
                person,
                verdict,
            } => row.tries = Some(self.records_of(build, person, *verdict)?),
            VersionEvent::HadInTheCopy { build, person, had } => {
                row.tries = Some(self.had_in_the_copy(build, person, had)?);
            }
            VersionEvent::OwnerSays { build, by, is_fine } => {
                row.tries = Some(self.owner_says(build, by, *is_fine)?);
            }
        }
        Ok(())
    }

    fn found(&self, build: &BuildHash, part: &Part, verdict: Verdict) -> Result<Tries, Refused> {
        self.on_candidate(build, |new| {
            let can_be_open = matches!(part, Part::OwnCheck | Part::Comparison);
            if verdict == Verdict::LooksDifferent && !can_be_open {
                return Err(Refused::WrongVerdict);
            }
            note(&mut new.found, part, verdict);
            Ok(())
        })
    }

    /// The same place in a later round is a failure.
    fn silent(
        &self,
        build: &BuildHash,
        part: Part,
        why: &LastFailure,
        row: &mut TestedVersion,
    ) -> Result<Tries, Refused> {
        let round = rounds(self.record, self.id, build);
        let before = row.silent.get(&part).filter(|one| one.build == *build);
        let is_again = before.is_some_and(|one| one.round < round && is_there_too(one, why));
        if is_again {
            let failed = self.found(build, &part, Verdict::Failed)?;
            fails(row, failed.number, why);
            return Ok(failed);
        }
        let silence = Silence {
            build: build.clone(),
            round,
            why: why.clone(),
        };
        row.silent.insert(part, silence);
        self.found(build, &part, Verdict::Unsure)
    }

    fn records_of(
        &self,
        build: &BuildHash,
        person: &PersonId,
        verdict: Verdict,
    ) -> Result<Tries, Refused> {
        self.on_candidate(build, |new| {
            if verdict == Verdict::LooksDifferent {
                return Err(Refused::WrongVerdict);
            }
            note(&mut new.records_of, person, verdict);
            Ok(())
        })
    }

    fn had_in_the_copy(
        &self,
        build: &BuildHash,
        person: &PersonId,
        had: &Hash,
    ) -> Result<Tries, Refused> {
        self.on_candidate(build, |new| {
            new.had_in_the_copy.insert(person.clone(), had.clone());
            Ok(())
        })
    }

    fn not_seen(&self, build: &BuildHash, not_seen: &NotSeen) -> Result<Tries, Refused> {
        self.on_candidate(build, |new| {
            new.not_seen = not_seen.clone();
            Ok(())
        })
    }

    fn owner_says(
        &self,
        build: &BuildHash,
        by: &PersonId,
        is_fine: bool,
    ) -> Result<Tries, Refused> {
        self.on_candidate(build, |new| {
            let is_asked = tested(new, self.info) == Some(Verdict::LooksDifferent);
            if !is_asked || !(is_fine || has_a_no(new)) {
                return Err(Refused::NotAsked);
            }
            let by = by.clone();
            new.owner = Some(OwnerAnswer { by, is_fine });
            Ok(())
        })
    }

    fn old_version(
        &self,
        build: &BuildHash,
        safety: OldVersionSafety,
    ) -> Result<OldVersionTest, Refused> {
        if *build != self.info.build {
            return Err(Refused::OtherBuild);
        }
        let row = self.record.versions.get(self.id);
        let before = row.and_then(|row| row.old_version.as_ref());
        let was_unsafe = OldVersionTest {
            build: build.clone(),
            safety: OldVersionSafety::Unsafe,
        };
        if before == Some(&was_unsafe) {
            return Ok(was_unsafe);
        }
        Ok(OldVersionTest {
            build: build.clone(),
            safety,
        })
    }

    fn may_begin_tests(&self, build: &BuildHash, round: u8) -> Result<(), Refused> {
        self.is_tested_now(build)?;
        let begun = rounds(self.record, self.id, build);
        may_begin(round, begun, MOST_ROUNDS, &ROUND)
    }

    fn give_back(&self, build: &BuildHash, round: u8) -> Result<u8, Refused> {
        self.is_tested_now(build)?;
        without(round, rounds(self.record, self.id, build), &ROUND)
    }

    /// The old build, or the newest new one.
    fn is_tested_now(&self, build: &BuildHash) -> Result<(), Refused> {
        if *build != self.info.build {
            self.on_candidate(build, |_| Ok(()))?;
        }
        Ok(())
    }

    /// The build of the parent that a try begins on, or that its outcome is for.
    fn parent(&self) -> Result<Option<BuildHash>, Refused> {
        match parent(self.record, self.versions, self.info) {
            Parent::Ready(build) => Ok(build),
            Parent::GivesNone | Parent::NotKnownYet => Err(Refused::ParentNotReady),
        }
    }

    fn begin(&self, on: &Option<BuildHash>, number: u8) -> Result<Tries, Refused> {
        if self.parent()? != *on {
            return Err(Refused::ParentNotReady);
        }
        let last = tries(self.record, self.id).filter(|tries| tries.parent == *on);
        let next = match last {
            None => 1,
            Some(tries) if tries.number == number => return Ok(tries.clone()),
            Some(tries) if last_try(tries, self.info) == Some(VersionResult::Failed) => {
                let next = tries.number.saturating_add(1);
                if number == next && !has_another(tries) {
                    return Err(Refused::NoTryLeft);
                }
                next
            }
            Some(_) => return Err(Refused::NotTheNextTry),
        };
        if number != next {
            return Err(Refused::NotTheNextTry);
        }
        Ok(Tries {
            parent: on.clone(),
            number,
            last: Try::Running,
        })
    }

    /// The try with this number, if it was for the build that the parent has now.
    fn current(&self, number: u8) -> Result<&Tries, Refused> {
        let parent = self.parent()?;
        let tries = tries(self.record, self.id).ok_or(Refused::NotTheNextTry)?;
        if tries.parent != parent {
            return Err(Refused::ParentNotReady);
        }
        if tries.number != number {
            return Err(Refused::NotTheNextTry);
        }
        Ok(tries)
    }

    /// A go belongs to the try that has not ended yet.
    fn is_running(&self, number: u8) -> Result<(), Refused> {
        let is_running = self.current(number)?.last == Try::Running;
        is_running.then_some(()).ok_or(Refused::NotTheNextTry)
    }

    fn end(&self, number: u8, last: Try) -> Result<Tries, Refused> {
        let tries = self.current(number)?;
        if tries.last != Try::Running && tries.last != last {
            return Err(Refused::NotTheNextTry);
        }
        Ok(Tries {
            last,
            ..tries.clone()
        })
    }

    /// `last_failure` stays as it was: that there was no answer is nothing that the next try can repair.
    fn no_answer(&self, number: u8, row: &mut TestedVersion) -> Result<(), Refused> {
        row.tries = Some(self.end(number, Try::NotUsable)?);
        let why = "There was no answer.".to_owned();
        row.failures.insert(number, LastFailure::NotUsable { why });
        Ok(())
    }

    fn built(
        &self,
        number: u8,
        version: &VersionId,
        build: &BuildHash,
        how: How,
    ) -> Result<Tries, Refused> {
        let tries = self.current(number)?;
        if let Some(new) = candidate(tries) {
            // Again the same: what was found out since then stays.
            let is_same = new.build == *build && new.version == *version;
            return is_same.then(|| tries.clone()).ok_or(Refused::OtherBuild);
        }
        self.end(
            number,
            Try::Built(Candidate {
                version: version.clone(),
                build: build.clone(),
                how: Some(how),
                found: BTreeMap::new(),
                records_of: BTreeMap::new(),
                had_in_the_copy: BTreeMap::new(),
                owner: None,
                not_seen: NotSeen::default(),
            }),
        )
    }

    /// Changes what we know about this build, if it is the newest one, on the newest one of its
    /// parent. The parent need not be ready: what a test found out stays true while its owner thinks.
    fn on_candidate(
        &self,
        build: &BuildHash,
        change: impl FnOnce(&mut Candidate) -> Result<(), Refused>,
    ) -> Result<Tries, Refused> {
        let newest = |id| tries(self.record, id).and_then(candidate);
        let parent = match &self.info.parent {
            AppVersion::Main => None,
            AppVersion::Wish(id) => Some(newest(id).ok_or(Refused::OtherBuild)?.build.clone()),
        };
        let mut all = tries(self.record, self.id)
            .ok_or(Refused::OtherBuild)?
            .clone();
        match &mut all.last {
            Try::Built(new) if new.build == *build && all.parent == parent => change(new)?,
            Try::Built(_) | Try::Running | Try::NotUsable => return Err(Refused::OtherBuild),
        }
        Ok(all)
    }
}

/// The last reason is for the next try, and all of them are for the owner.
fn fails(row: &mut TestedVersion, number: u8, why: &LastFailure) {
    row.last_failure = Some(why.clone());
    row.failures.insert(number, why.clone());
}

fn begins(row: &mut TestedVersion, begun: Tries) {
    if row.tries.as_ref() == Some(&begun) {
        return;
    }
    if begun.number == 1 {
        // They were about tries on another parent.
        row.last_failure = None;
        row.failures.clear();
    }
    row.goes = 0;
    row.tries = Some(begun);
}

/// Something that begins only a few times, and what a wrong number hears.
struct Counted {
    not_the_next: Refused,
    none_left: Refused,
}

const ROUND: Counted = Counted {
    not_the_next: Refused::NotTheNextRound,
    none_left: Refused::NoRoundLeft,
};

const GO: Counted = Counted {
    not_the_next: Refused::NotTheNextGo,
    none_left: Refused::NoGoLeft,
};

/// The next one, or the last one again.
fn may_begin(number: u8, begun: u8, most: u8, what: &Counted) -> Result<(), Refused> {
    if number > most {
        return Err(what.none_left.clone());
    }
    let is_same = number == begun && begun > 0;
    let is_next = number == begun.saturating_add(1);
    let fits = is_same || is_next;
    fits.then_some(()).ok_or(what.not_the_next.clone())
}

/// How many have begun without this one. Only the last one can be given back.
fn without(number: u8, begun: u8, what: &Counted) -> Result<u8, Refused> {
    let left = number.checked_sub(1);
    // `begun == left`: it is given back already.
    left.filter(|left| begun == number || begun == *left)
        .ok_or(what.not_the_next.clone())
}

/// The place counts. What the page before it showed can be another text each time.
fn is_there_too(before: &Silence, why: &LastFailure) -> bool {
    match (&before.why, why) {
        (LastFailure::CheckFailed(one), LastFailure::CheckFailed(other)) => {
            (one.scene, one.step) == (other.scene, other.step)
        }
        (one, other) => one == other,
    }
}

/// The later one in the order of `Verdict` counts.
fn note<K: Ord + Clone>(all: &mut BTreeMap<K, Verdict>, key: &K, verdict: Verdict) {
    let known = all.entry(key.clone()).or_insert(verdict);
    *known = verdict.max(*known);
}
