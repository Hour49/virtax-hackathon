//! What a person hears about the update that made the live release live. The facts are the rows of the
//! ledger and of the live database, and nothing that a version says.
#![allow(clippy::unwrap_used)]

use std::collections::BTreeMap;
use yours_core::access::PersonAccess;
use yours_core::choice::{Notice, WhyNot, after_the_update};
use yours_core::serves::AppVersion;
use yours_core::version::{
    Candidate, OwnerAnswer, Part, TestedVersion, Tries, Try, UpdateRecord, UpdateState, UsedBefore,
    Verdict,
};
use yours_testkit::build::{built, person, release, school_time, update, version, wish};

const ALL: [Part; 4] = [
    Part::OwnCheck,
    Part::ParentChecks,
    Part::OwnerChecks,
    Part::Comparison,
];

/// Everything passed, also Ana's records.
fn passed() -> Candidate {
    Candidate {
        version: version("steps-2"),
        build: built("steps-2").build.unwrap().hash,
        how: None,
        found: ALL.map(|part| (part, Verdict::Passed)).into(),
        records_of: [(person("ana"), Verdict::Passed)].into(),
        had_in_the_copy: [].into(),
        owner: None,
        not_seen: Default::default(),
    }
}

fn tried(number: u8, last: Try) -> TestedVersion {
    TestedVersion {
        tries: Some(Tries {
            parent: None,
            number,
            last,
        }),
        ..TestedVersion::default()
    }
}

/// Ana used "steps" when the switch was about to begin, and this came out of its tests.
fn the_update(before: &PersonAccess, steps: Option<TestedVersion>) -> UpdateRecord {
    let used = UsedBefore {
        version: version("steps"),
        last_epoch: before.last_epoch(),
    };
    UpdateRecord {
        id: update("update-1"),
        from: release("release-1"),
        to: release("release-2"),
        state: UpdateState::Done,
        switch: None,
        versions: steps
            .map(|steps| (version("steps"), steps))
            .into_iter()
            .collect(),
        used_before: [(person("ana"), used)].into(),
        lost_switches: 0,
        later_copies: 0,
        without_the_owner: false,
        why_stopped: None,
        cleared_up: false,
    }
}

fn told(name: &str, access: &PersonAccess, live: &str, updates: &[UpdateRecord]) -> Option<Notice> {
    after_the_update(&person(name), access, &release(live), updates)
}

fn on_steps() -> PersonAccess {
    PersonAccess::new_person().move_to(wish("steps")).unwrap()
}

/// Where the switch can bring somebody, and what they hear there.
#[test]
fn each_person_hears_what_the_switch_did_with_their_version() {
    let before = on_steps();
    let came = the_update(&before, Some(tried(1, Try::Built(passed()))));
    let failed = the_update(&before, Some(tried(3, Try::NotUsable)));
    let why = WhyNot::DidNotWork;
    for (to, update, notice) in [
        (wish("steps-2"), &came, Notice::VersionCameAlong),
        (wish("steps"), &failed, Notice::OldVersionStays(why)),
        (AppVersion::Main, &failed, Notice::VersionLeftBehind(why)),
    ] {
        let after = before.move_to(to.clone()).unwrap();
        let all = std::slice::from_ref(update);
        assert_eq!(told("ana", &after, "release-2", all), Some(notice));
        // A trial later on does not change where they are.
        let tries = after
            .start_trial(version("next"), None, school_time().plus(60), school_time())
            .unwrap();
        assert_eq!(told("ana", &tries, "release-2", all), Some(notice));
        // An older update, or a newer one that stopped, says nothing about it.
        let stopped = UpdateRecord {
            id: update.id.clone(),
            from: release("release-2"),
            to: release("release-3"),
            state: UpdateState::Stopped,
            ..update.clone()
        };
        let older = UpdateRecord {
            from: release("release-0"),
            to: release("release-1"),
            ..the_update(&PersonAccess::new_person(), None)
        };
        let all = [older, update.clone(), stopped];
        assert_eq!(told("ana", &after, "release-2", &all), Some(notice));
    }
}

#[test]
fn nobody_hears_of_something_that_did_not_happen_to_them() {
    let before = on_steps();
    let ours = the_update(&before, Some(tried(1, Try::Built(passed()))));
    let all = std::slice::from_ref(&ours);
    for to in [wish("steps-2"), wish("steps"), AppVersion::Main] {
        let after = before.move_to(to).unwrap();
        // Ben used no version before.
        assert_eq!(told("ben", &after, "release-2", all), None);
        // The next update made another release live.
        assert_eq!(told("ana", &after, "release-3", all), None);
        for state in [
            UpdateState::Planned,
            UpdateState::Copied,
            UpdateState::Migrated,
            UpdateState::VersionsTested,
            UpdateState::Ready,
            UpdateState::Switching,
            UpdateState::Stopped,
        ] {
            let other = UpdateRecord {
                state,
                ..ours.clone()
            };
            let all = std::slice::from_ref(&other);
            assert_eq!(told("ana", &after, "release-2", all), None, "{state:?}");
        }
        // They chose something themselves later.
        for chose in [wish("steps-2"), wish("steps"), AppVersion::Main] {
            let chose = after.move_to(chose).unwrap();
            assert_eq!(told("ana", &chose, "release-2", all), None);
        }
    }
}

/// "Came along" needs the new version of this very wish. Any other one is a thing that no switch does, so we
/// don't make a sentence of it.
#[test]
fn only_the_new_build_of_their_own_wish_came_along() {
    let before = on_steps();
    let after = before.move_to(wish("colours")).unwrap();
    for steps in [
        Some(tried(1, Try::Built(passed()))),
        Some(tried(1, Try::Running)),
        Some(tried(3, Try::NotUsable)),
        Some(TestedVersion::default()),
        None,
    ] {
        let update = the_update(&before, steps);
        let all = std::slice::from_ref(&update);
        assert_eq!(told("ana", &after, "release-2", all), None);
    }
}

fn with(change: impl FnOnce(&mut Candidate)) -> Option<TestedVersion> {
    let mut candidate = passed();
    change(&mut candidate);
    Some(tried(3, Try::Built(candidate)))
}

/// The same, with this one answer changed.
fn put<Key: Ord + Clone>(
    all: &BTreeMap<Key, Verdict>,
    key: Key,
    verdict: Verdict,
) -> BTreeMap<Key, Verdict> {
    let mut all = all.clone();
    all.insert(key, verdict);
    all
}

fn says(is_fine: bool) -> Option<OwnerAnswer> {
    let by = person("owner-1");
    let also_unseen = false;
    Some(OwnerAnswer {
        by,
        is_fine,
        also_unseen,
    })
}

/// The reason follows from what the ledger has about the tests, so it is there after a restart too. If a
/// test failed, that is the reason, whatever else is open.
#[test]
fn the_reason_is_what_the_tests_said() {
    use Verdict::{Failed, LooksDifferent, Unsure};
    let found = |part, verdict| with(|new| new.found = put(&new.found, part, verdict));
    let looks = |owner: Option<OwnerAnswer>| {
        with(|new| {
            new.found.insert(Part::Comparison, LooksDifferent);
            new.owner = owner;
        })
    };
    let records = |who, verdict| with(|new| new.records_of = put(&new.records_of, who, verdict));
    let cases = [
        (Some(tried(3, Try::NotUsable)), WhyNot::DidNotWork),
        (found(Part::OwnCheck, Failed), WhyNot::DidNotWork),
        (found(Part::ParentChecks, Failed), WhyNot::DidNotWork),
        (found(Part::OwnerChecks, Failed), WhyNot::DidNotWork),
        (found(Part::Comparison, Failed), WhyNot::DidNotWork),
        (records(person("ana"), Failed), WhyNot::DidNotWork),
        (
            with(|new| {
                new.found.insert(Part::Comparison, LooksDifferent);
                new.found.insert(Part::OwnCheck, Unsure);
                new.records_of.insert(person("ben"), Failed);
            }),
            WhyNot::DidNotWork,
        ),
        (looks(None), WhyNot::LooksDifferent),
        (looks(says(false)), WhyNot::LooksDifferent),
        // The owner said yes, so it is something else: nobody has looked for Ana's records.
        (
            with(|new| {
                new.found.insert(Part::Comparison, LooksDifferent);
                new.owner = says(true);
                new.records_of.clear();
            }),
            WhyNot::NotSure,
        ),
        (found(Part::Comparison, Unsure), WhyNot::NotSure),
        (records(person("ana"), Unsure), WhyNot::NotSure),
        (with(|new| new.records_of.clear()), WhyNot::NotSure),
        (with(|new| new.found.clear()), WhyNot::NotSure),
        // No try has begun, because there was nothing to build it on.
        (Some(TestedVersion::default()), WhyNot::BuiltOnAnother),
        // It was in no test, for example because it is newer than the tests.
        (None, WhyNot::NotSure),
    ];
    let before = on_steps();
    for (number, (steps, why)) in cases.into_iter().enumerate() {
        let update = the_update(&before, steps);
        let all = std::slice::from_ref(&update);
        for (to, notice) in [
            (wish("steps"), Notice::OldVersionStays(why)),
            (AppVersion::Main, Notice::VersionLeftBehind(why)),
        ] {
            let after = before.move_to(to).unwrap();
            let found = told("ana", &after, "release-2", all);
            assert_eq!(found, Some(notice), "case {number}");
        }
    }
}
