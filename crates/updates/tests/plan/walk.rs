//! Many invented updates, with results and accidents picked by a number. The rules are written here
//! a second time, straight from the stored record, so that a mistake has to be made twice.

use crate::stage::{Row, Stage, V, hash, owner, parts_of, records};
use std::collections::BTreeSet;
use std::ops::Range;
use yours_core::ids::{PersonId, VersionId};
use yours_core::serves::AppVersion;
use yours_core::version::{
    Candidate, How, OldVersionSafety, Part, Try, UpdateState, Verdict, VersionResult,
};
use yours_testkit::build::{operation, version};
use yours_updates::plan::{Event, GoesTo, Work, people};

const TREES: [&[Row<'_>]; 4] = [
    &[("a", "main", &["ana", "ben"])],
    &[
        ("a", "main", &["ana"]),
        ("b", "a", &["ben"]),
        ("c", "b", &["cleo"]),
    ],
    &[
        ("a", "main", &[]),
        ("b", "a", &["ana", "ben"]),
        ("c", "a", &["cleo"]),
    ],
    &[
        ("d", "main", &["ana"]),
        ("a", "d", &["ben"]),
        ("c", "main", &["cleo"]),
        ("b", "c", &["dora"]),
    ],
];

/// The same number gives the same walk.
struct Dice(u64);

impl Dice {
    fn below(&mut self, count: usize) -> usize {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005);
        self.0 = self.0.wrapping_add(1_442_695_040_888_963_407);
        usize::try_from(self.0 >> 33).unwrap() % count
    }

    fn one_in(&mut self, count: usize) -> bool {
        self.below(count) == 0
    }

    fn verdict(&mut self) -> Verdict {
        match self.below(12) {
            0 => Verdict::Failed,
            1 => Verdict::Unsure,
            _ => Verdict::Passed,
        }
    }
}

fn candidate<'a>(stage: &'a Stage, id: &VersionId) -> Option<&'a Candidate> {
    let tries = stage.record.versions.get(id)?.tries.as_ref()?;
    match &tries.last {
        Try::Built(candidate) => Some(candidate),
        Try::Running | Try::NotUsable => None,
    }
}

/// May people go to the new build? Read from the record, not from `result`.
fn is_proven(stage: &Stage, id: &VersionId) -> bool {
    let (Some(new), Some(info)) = (candidate(stage, id), stage.versions.get(id)) else {
        return false;
    };
    let parent = match &info.parent {
        AppVersion::Main => None,
        AppVersion::Wish(parent) if is_proven(stage, parent) => {
            candidate(stage, parent).map(|parent| parent.build.clone())
        }
        AppVersion::Wish(_) => return false,
    };
    let tries = stage.record.versions[id].tries.as_ref().unwrap();
    let is_fine = |part: &Part| match new.found.get(part) {
        Some(Verdict::Passed) => true,
        Some(Verdict::LooksDifferent) => new.owner.as_ref().is_some_and(|owner| owner.is_fine),
        Some(Verdict::Failed | Verdict::Unsure) | None => false,
    };
    let has_records = |person: &PersonId| new.records_of.get(person) == Some(&Verdict::Passed);
    tries.parent == parent
        && parts_of(&info.parent).iter().all(is_fine)
        && info.people.iter().all(has_records)
}

fn check(stage: &Stage) {
    let mut rows = vec![("zoe", AppVersion::Main)];
    for id in stage.versions.parents_first() {
        let decision = stage.decision(id.as_str());
        let is_new = decision.goes_to == GoesTo::NewVersion;
        assert_eq!(is_new, is_proven(stage, id), "{id}: {:#?}", stage.record);
        let passed = stage.result(id.as_str()) == Some(VersionResult::Passed);
        assert_eq!(is_new, passed);
        let row = stage.record.versions.get(id);
        let old = row.and_then(|row| row.old_version.as_ref());
        let is_safe = old.is_some_and(|old| old.safety == OldVersionSafety::Safe);
        assert!(decision.goes_to != GoesTo::OldVersion || is_safe, "{id}");
        let number = row.and_then(|row| row.tries.as_ref());
        assert!(number.is_none_or(|tries| (1..=3).contains(&tries.number)));
        rows.push(("late", AppVersion::Wish(id.clone())));
    }
    // `late` has no test of their own, so they never get a new build.
    for (name, uses) in rows {
        let to = stage.sends(name, &uses);
        assert!(to == uses || to == AppVersion::Main, "{name}: {to}");
    }
}

fn check_work(stage: &Stage, work: &[Work]) {
    let mut seen = BTreeSet::new();
    let order = stage.versions.parents_first();
    let mut last = 0;
    for one in work {
        let (kind, id) = match one {
            Work::Build { version, .. } => ("new", version),
            Work::Test { version, .. } => ("new", version),
            Work::AskOwner { version, .. } => ("new", version),
            Work::TestOldVersion { version, .. } => ("old", version),
        };
        assert!(seen.insert((kind, id)), "twice: {work:?}");
        let place = order.iter().position(|one| *one == id).unwrap();
        assert!(place >= last, "a child before its parent: {work:?}");
        last = place;
    }
}

/// Does this piece of work, with any result that it can have. A crash can come in the middle.
fn does(stage: &mut Stage, work: &Work, dice: &mut Dice, builds: &mut usize) {
    match work {
        Work::Build {
            version: id,
            parent,
            number,
        } => {
            let (parent, number) = (parent.clone(), *number);
            stage.of(id.as_str(), V::TryBegins { parent, number });
            if dice.one_in(5) {
                return;
            }
            if dice.one_in(6) {
                stage.of(id.as_str(), V::NotUsable { number });
                return;
            }
            *builds += 1;
            let version = version(&format!("{id}-{builds}"));
            let built = V::Built {
                number,
                version,
                build: hash(&format!("{id}, build {builds}")),
                how: How::Rebuilt,
            };
            stage.of(id.as_str(), built);
        }
        Work::Test {
            version: id,
            build,
            parts,
            records_of,
        } => {
            for part in parts {
                if stage.build(id.as_str()) == *build && !dice.one_in(8) {
                    let looks_different = *part == Part::Comparison && dice.one_in(3);
                    let verdict = if looks_different {
                        Verdict::LooksDifferent
                    } else {
                        dice.verdict()
                    };
                    stage.finds(id.as_str(), *part, verdict);
                }
            }
            for person in records_of {
                let verdict = dice.verdict();
                stage.of(id.as_str(), records(build, person.as_str(), verdict));
            }
        }
        Work::AskOwner { version: id, build } => {
            let is_fine = !dice.one_in(3);
            stage.of(id.as_str(), owner(build, is_fine));
        }
        Work::TestOldVersion { version: id, .. } => {
            let safety = if dice.one_in(2) {
                OldVersionSafety::Safe
            } else {
                OldVersionSafety::Unsafe
            };
            stage.old_is(id.as_str(), safety);
        }
    }
}

/// Goes on until there is no work, through the switch at some moment. Returns how it ended.
fn walk(number: u64) -> (usize, UpdateState) {
    let mut dice = Dice(number);
    let mut stage = Stage::new(TREES[dice.below(TREES.len())]);
    let mut builds = 0;
    for _ in 0..1000 {
        check(&stage);
        let work = stage.work();
        check_work(&stage, &work);
        let event = Event::Tested {
            without_the_owner: true,
        };
        // Once the tests are over, the switch can come at any time.
        if stage.record.state == UpdateState::Migrated
            && (work.is_empty() || dice.one_in(4))
            && stage.try_event(&event).is_ok()
        {
            stage.goes_on_to(UpdateState::Switching);
            let rows = people(&stage.record, &stage.versions, &[]);
            assert!(rows.is_empty());
            assert_eq!(stage.work(), []);
            stage.happens(Event::Switched(operation("the-switch")));
            continue;
        }
        if work.is_empty() {
            return (builds, stage.record.state);
        }
        let one = work[dice.below(work.len())].clone();
        does(&mut stage, &one, &mut dice, &mut builds);
    }
    panic!("walk {number} does not end: {:#?}", stage.record);
}

/// Nobody is switched without a proof, whatever happens in between, and the work always ends. A
/// parent has at most 3 builds and each child at most 3 on each of them.
fn walks(numbers: Range<u64>) {
    let mut most = 0;
    for number in numbers {
        let (builds, state) = walk(number);
        assert_eq!(state, UpdateState::Done, "walk {number}");
        most = most.max(builds);
    }
    assert!((4..=3 + 9 + 27).contains(&most), "{most}");
}

// Four tests, because they run side by side.

#[test]
fn invented_updates_0_to_749() {
    walks(0..750);
}

#[test]
fn invented_updates_750_to_1499() {
    walks(750..1500);
}

#[test]
fn invented_updates_1500_to_2249() {
    walks(1500..2250);
}

#[test]
fn invented_updates_2250_to_2999() {
    walks(2250..3000);
}
