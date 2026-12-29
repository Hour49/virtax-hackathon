//! Who may try a shared version, and which records come along.
//!
//! **The switch-off tests** are `refuses!`, as in `approval.rs`: the same person is offered the version when only
//! the one reason is taken away.

use crate::stage::{Stage, hash, uses, wish_of};
use yours_core::access::{CopyRecords, PersonAccess};
use yours_core::formats::check::Check;
use yours_core::ids::{OperationId, UpdateId};
use yours_core::version::{Sharing, UpdateRecord, UpdateState, VersionRecord, WishState};
use yours_sharing::joining::{Facts, NotOffered, Offer, Records, offer};
use yours_testkit::build::{at, family, person, release, version, wish};

const TICK: (&str, &str) = ("tick", "assignment-{assignment}.step-{n}");
const NOTE: (&str, &str) = ("note", "assignment-{assignment}.note");

/// The wish keeps these kinds of records.
fn keeps(row: &mut VersionRecord, kinds: &[(&str, &str)]) {
    let kinds = kinds.iter().map(|(name, key)| {
        serde_json::json!({
            "name": name, "key_pattern": key, "meaning": "What was noted.", "example": { "done": true },
        })
    });
    let check: Check = serde_json::from_value(serde_json::json!({
        "version": 1,
        "names": { "links": [], "headings": [], "labels": [], "records": kinds.collect::<Vec<_>>() },
        "scenes": [{ "as": "pupil-1", "steps": [{ "open": "/steps" }, { "expect_status": 200 }] }],
    }))
    .unwrap();
    row.build.as_mut().unwrap().check = check.into();
}

/// `steps` of Ana is shared. Ben uses his `plan`, and Cleo the main app. All three keep ticks.
struct Shared {
    stage: Stage,
    updates: Vec<UpdateRecord>,
    live: &'static str,
}

impl Shared {
    fn new() -> Self {
        let mut stage = Stage::waiting();
        for row in &mut stage.versions {
            keeps(row, &[TICK]);
        }
        stage.row("steps").sharing = Sharing::Shared;
        stage.is_approved_by("olga");
        Self {
            stage,
            updates: vec![],
            live: "release-1",
        }
    }

    fn offer(&self, name: &str) -> Result<Offer, NotOffered> {
        let mut everyone = self.stage.everyone.iter();
        let row = everyone.find(|(id, _)| *id == person(name));
        let row = row.map_or_else(PersonAccess::new_person, |(_, row)| row.clone());
        offer(&Facts {
            person: &person(name),
            row: &row,
            wish: &self.stage.wish,
            versions: &self.stage.versions,
            approval: self.stage.approval.as_ref(),
            live: &release(self.live),
            updates: &self.updates,
        })
    }

    fn records(&self, name: &str) -> Records {
        self.offer(name).unwrap().records
    }

    /// The newest version of Ben's wish, or a wish of his that is built on something.
    fn add(&mut self, id: &str, of: &str, on: &str, kinds: &[(&str, &str)]) {
        let mut row = wish_of(id, "ben");
        row.family = family(of);
        if on != "main" {
            row.parent = wish(on);
        }
        keeps(&mut row, kinds);
        self.stage.versions.push(row);
    }
}

fn from(old: &str) -> Records {
    Records::ComeAlong(CopyRecords {
        from: family(old),
        to: family("steps"),
    })
}

fn update(state: UpdateState, to: &str) -> UpdateRecord {
    UpdateRecord {
        id: UpdateId::new("the-update").unwrap(),
        from: release("release-0"),
        to: release(to),
        state,
        switch: Some(OperationId::new("the-switch").unwrap()),
        versions: [].into(),
        used_before: [].into(),
        why_stopped: None,
        cleared_up: false,
        lost_switches: 0,
        later_copies: 0,
        without_the_owner: false,
    }
}

macro_rules! refuses {
    ($($name:ident, $who:literal, $why:ident, |$s:ident| $attack:block, without $off:block)*) => {$(
        #[test]
        fn $name() {
            let mut $s = Shared::new();
            $attack
            assert_eq!($s.offer($who), Err(NotOffered::$why));
            $off
            let offer = $s.offer($who).expect("the rule is not what refused it");
            assert_eq!(offer.version, version("steps"));
        }
    )*};
}

refuses! {
    whose_wish_was_not_named_is_not_offered_it, "zoe", NotForThem, |s| {},
        without { s.stage.wish.wishes[2].author = person("zoe"); }

    whoever_uses_it_has_said_yes, "ben", SaidYes, |s| { s.stage.now_uses("ben", "steps"); },
        without { s.stage.now_uses("ben", "plan"); }

    whoever_uses_something_built_on_it_has_said_yes, "ben", SaidYes, |s| {
        s.add("layer", "layer", "steps", &[]);
        s.stage.now_uses("ben", "layer");
    }, without { s.stage.versions[3].parent = wish("plan"); }

    whoever_joined_once_goes_back_without_a_trial, "cleo", SaidYes, |s| {
        s.stage.wish.joined.insert(person("cleo"));
    }, without { s.stage.wish.joined.clear(); }

    whose_own_wish_it_is_goes_back_without_a_trial, "ana", SaidYes, |s| {
        s.stage.now_uses("ana", "main");
    }, without {
        s.stage.wish.wishes[1].author = person("ana");
        s.stage.wish.wishes[0].author = person("zoe");
        s.stage.versions[0].author = person("zoe");
    }

    without_an_approval_it_is_not_offered, "ben", NotShared, |s| { s.stage.approval = None; },
        without { s.stage.is_approved_by("olga"); }

    an_approval_that_was_taken_back_does_not_count, "ben", NotShared, |s| {
        s.stage.approval.as_mut().unwrap().taken_back = Some(at(3_000));
    }, without { s.stage.approval.as_mut().unwrap().taken_back = None; }

    an_approval_of_another_build_does_not_count, "ben", NotShared, |s| {
        s.stage.approval.as_mut().unwrap().build = hash("plan");
    }, without { s.stage.approval.as_mut().unwrap().build = hash("steps"); }

    a_version_that_only_waits_for_the_owner_is_not_offered, "ben", NotShared, |s| {
        s.stage.row("steps").sharing = Sharing::WaitingForOwner;
    }, without { s.stage.row("steps").sharing = Sharing::Shared; }

    a_version_that_cannot_start_is_not_offered, "ben", NotShared, |s| {
        s.stage.row("steps").cannot_start = true;
    }, without { s.stage.row("steps").cannot_start = false; }

    a_version_that_is_not_accepted_is_not_offered, "ben", NotShared, |s| {
        s.stage.row("steps").state = WishState::Refused;
    }, without { s.stage.row("steps").state = WishState::Accepted; }

    a_version_for_another_release_is_not_offered, "ben", NotShared, |s| { s.live = "release-2"; },
        without { s.live = "release-1"; }

    nobody_begins_before_an_update_is_cleared_up, "ben", Updating, |s| {
        s.updates = vec![update(UpdateState::Done, "release-1")];
    }, without { s.updates[0].cleared_up = true; }
}

/// Until the switch, the old version is the right one.
#[test]
fn an_update_that_is_being_tested_stops_nobody() {
    let mut shared = Shared::new();
    shared.updates = vec![update(UpdateState::VersionsTested, "release-2")];
    assert_eq!(shared.offer("ben").unwrap().version, version("steps"));
}

/// The answer names the reason that lasts longest.
#[test]
fn the_first_reason_is_the_answer() {
    let mut shared = Shared::new();
    shared.updates = vec![update(UpdateState::Done, "release-1")];
    assert_eq!(shared.offer("ben"), Err(NotOffered::Updating));
    shared.stage.approval = None;
    assert_eq!(shared.offer("ben"), Err(NotOffered::NotShared));
    shared.stage.now_uses("ben", "steps");
    assert_eq!(shared.offer("ben"), Err(NotOffered::SaidYes));
    shared.stage.now_uses("ben", "plan");
    shared.stage.wish.wishes.remove(1);
    assert_eq!(shared.offer("ben"), Err(NotOffered::NotForThem));
}

#[test]
fn after_an_update_the_new_version_is_offered_once_it_is_approved() {
    let mut shared = Shared::new();
    shared.stage.is_built_again();
    assert_eq!(shared.offer("ben"), Err(NotOffered::NotShared));
    let new = shared.stage.versions.last_mut().unwrap();
    keeps(new, &[TICK]);
    new.sharing = Sharing::Shared;
    shared.stage.approval.as_mut().unwrap().build = hash("steps-2");
    let offer = shared.offer("ben").unwrap();
    assert_eq!(offer.version, version("steps-2"));
    // Ben's records are still those of his family, and the shared ones too.
    assert_eq!(offer.records, from("plan"));
}

#[test]
fn records_of_the_same_kinds_come_along() {
    let mut shared = Shared::new();
    assert_eq!(shared.records("ben"), from("plan"));
    // Cleo uses the main app now. Her wish still has her ticks.
    assert_eq!(shared.records("cleo"), from("list"));
    // The shared version may keep more.
    keeps(shared.stage.row("steps"), &[NOTE, TICK]);
    assert_eq!(shared.records("ben"), from("plan"));
}

#[test]
fn records_that_the_shared_version_would_not_find_stay_behind() {
    let other_key = ("tick", "task-{assignment}.{n}");
    let other_name = ("done", TICK.1);
    for kinds in [&[other_key][..], &[other_name], &[TICK, NOTE]] {
        let mut shared = Shared::new();
        keeps(shared.stage.row("plan"), kinds);
        assert_eq!(shared.records("ben"), Records::StayBehind, "{kinds:?}");
    }
    let mut shared = Shared::new();
    keeps(shared.stage.row("steps"), &[]);
    assert_eq!(shared.records("ben"), Records::StayBehind);
    // The update could not carry his wish over, so nobody can say what it kept.
    let mut shared = Shared::new();
    shared.stage.row("plan").build = None;
    shared.stage.now_uses("ben", "main");
    assert_eq!(shared.records("ben"), Records::StayBehind);
}

#[test]
fn a_wish_without_records_has_nothing_to_bring() {
    let mut shared = Shared::new();
    keeps(shared.stage.row("plan"), &[]);
    assert_eq!(shared.records("ben"), Records::None);
}

/// He joined, went back to his own version, and has ticked there since.
#[test]
fn whoever_uses_their_old_wish_again_brings_its_records_again() {
    let mut shared = Shared::new();
    shared.stage.wish.joined.insert(person("ben"));
    assert_eq!(shared.records("ben"), from("plan"));
    // Also when his old wish is only a part of what he uses.
    shared.add("layer", "layer", "plan", &[NOTE]);
    shared.stage.now_uses("ben", "layer");
    assert_eq!(shared.records("ben"), from("plan"));
    shared.stage.now_uses("ben", "main");
    assert_eq!(shared.offer("ben"), Err(NotOffered::SaidYes));
}

#[test]
fn of_two_named_wishes_the_one_in_use_counts() {
    let mut shared = Shared::new();
    shared.stage.wish.wishes[2].author = person("ben");
    shared.stage.row("list").author = person("ben");
    assert_eq!(shared.records("ben"), from("plan"));
    shared.stage.now_uses("ben", "list");
    assert_eq!(shared.records("ben"), from("list"));
    shared.stage.now_uses("ben", "main");
    assert_eq!(shared.records("ben"), from("plan"));
}

/// An update made his wish again. What counts is the version that he uses, or else the newest one.
#[test]
fn the_kinds_are_those_of_the_version_in_use() {
    let mut shared = Shared::new();
    shared.add("plan-2", "plan", "main", &[NOTE]);
    shared.stage.now_uses("ben", "plan-2");
    assert_eq!(shared.records("ben"), Records::StayBehind);
    shared.stage.now_uses("ben", "plan");
    assert_eq!(shared.records("ben"), from("plan"));
    shared.stage.now_uses("ben", "main");
    assert_eq!(shared.records("ben"), Records::StayBehind);
}

/// The page shows it again before the yes.
#[test]
fn trying_it_already_changes_no_offer() {
    let mut shared = Shared::new();
    let (ben, row) = uses("ben", "plan");
    let trying = row.start_trial(version("steps"), None, at(9_000), at(1_000));
    shared.stage.everyone.retain(|(id, _)| *id != ben);
    shared.stage.everyone.push((ben, trying.unwrap()));
    assert_eq!(shared.records("ben"), from("plan"));
}
