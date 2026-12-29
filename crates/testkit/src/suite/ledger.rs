//! The suite for `Ledger` and its part `OperationLog`.

use super::cases;
use crate::build::{
    Visitor, asked, at, built, epoch, family, looks_for, operation, person, point, release,
    renamed, update, version,
};
use serde_json::json;
use std::pin::Pin;
use std::sync::Arc;
use yours_core::formats::journey::JourneyId;
use yours_core::formats::release::{AppSource, ImageRef};
use yours_core::ids::{BuildHash, Hash};
use yours_core::machine::MachineState;
use yours_core::operation::{Operation, OperationState, PlannedStep, StepState};
use yours_core::ports::ledger::{Change, Ledger, LedgerError, change_version};
use yours_core::ports::versions::LastFailure;
use yours_core::sharing::{
    FactoryPart, FactoryReport, NamedWish, Open as OpenToOthers, Outcome, OwnersNo, OwnersYes,
    SharedWish,
};
use yours_core::version::{
    Approval, Base, Candidate, How, NotSeen, OldVersionSafety, OldVersionTest, OwnerAnswer, Part,
    Sharing, Silence, TestedVersion, Tries, Try, UpdateRecord, UpdateState, UsedBefore, Verdict,
    VersionRecord, WishState,
};

/// What the real side tests on a real disk.
pub const NOT_PROVEN: [&str; 3] = [
    "a row is on the disk when the answer comes: kill the program right after it",
    "a write that was cut off by a crash leaves the old row",
    "two calls at the same moment do not lose one of the changes",
];

/// Opens the ledger. Every call opens the same rows again, as after a restart.
pub type Open = Box<dyn Fn() -> Pin<Box<dyn Future<Output = Arc<dyn Ledger>>>>>;

/// An empty ledger.
pub struct Setup {
    pub open: Open,
}

/// Runs every case.
pub async fn run(make: impl AsyncFn() -> Setup) {
    cases! { make;
        what_is_not_there_is_none
        a_row_is_added_then_replaced
        machines_that_are_gone_are_left_out_where_nobody_wants_them
        a_row_that_has_changed_since_it_was_read_is_not_replaced
        a_yes_and_an_answer_about_sharing_are_not_lost_to_an_older_row
        all_rows_survive_a_restart
        a_row_from_before_we_wrote_down_how_is_still_read
        a_row_from_before_we_counted_lost_switches_is_still_read
        a_row_from_before_there_was_a_second_copy_is_still_read
        a_check_with_a_new_label_comes_back_as_it_was
        a_build_from_before_a_label_could_change_is_read_as_it_is
        two_releases_have_a_base_each
        a_yes_can_be_taken_back_and_given_again
        a_plan_is_added_once
        a_step_changes_alone
        open_work_is_listed_oldest_first
        versions_are_listed_oldest_first
        where_a_version_stands_changes_alone_and_only_from_what_we_saw
        a_change_of_sharing_is_not_lost_to_an_older_row
        a_family_has_one_shared_wish
        a_report_and_a_yes_leave_the_rest_of_a_shared_wish_alone
        who_may_use_a_wish_changes_alone_and_only_from_what_we_saw
        updates_are_listed_oldest_first
    }
}

fn plan(id: &str) -> Operation {
    let step = |name: &str| PlannedStep {
        name: name.to_owned(),
        state: StepState::Waiting,
    };
    Operation {
        id: operation(id),
        kind: "make-fork".to_owned(),
        input: json!({ "person": "ana", "text": "ă \"quoted\"\n" }),
        steps: vec![step("network"), step("disk"), step("machine")],
        state: OperationState::Open,
    }
}

fn build(text: &str) -> BuildHash {
    BuildHash(Hash::of(text.as_bytes()))
}

fn a_candidate() -> Candidate {
    let found = [
        (Part::OwnCheck, Verdict::Passed),
        (Part::Comparison, Verdict::LooksDifferent),
    ];
    Candidate {
        version: version("steps-2"),
        build: build("the new build"),
        how: Some(How::Rebuilt),
        found: found.into(),
        records_of: [(person("pupil-1"), Verdict::Unsure)].into(),
        had_in_the_copy: [(person("pupil-1"), Hash::of(b"their records"))].into(),
        owner: Some(OwnerAnswer {
            by: person("owner-1"),
            is_fine: true,
            also_unseen: true,
        }),
        not_seen: NotSeen {
            pages: ["/messages".to_owned()].into(),
            journeys: [JourneyId::new("teacher").unwrap()].into(),
            check_step: Some("journey check, step 2, on /messages".to_owned()),
        },
    }
}

/// With something in every field.
fn a_tested_version() -> TestedVersion {
    TestedVersion {
        tries: Some(Tries {
            parent: Some(build("the parent")),
            number: 2,
            last: Try::Built(a_candidate()),
        }),
        old_version: Some(OldVersionTest {
            build: build("the old build"),
            safety: OldVersionSafety::Unsafe,
        }),
        rounds: [(build("the new build"), 2), (build("the old build"), 1)].into(),
        goes: 2,
        silent: [(
            Part::Comparison,
            Silence {
                build: build("the new build"),
                round: 1,
                why: LastFailure::NotUsable {
                    why: "no answer at /steps".to_owned(),
                },
            },
        )]
        .into(),
        last_failure: Some(LastFailure::OtherTest {
            why: "a page differs".to_owned(),
        }),
        failures: [1, 2]
            .map(|number| {
                let why = format!("try {number} did not pass");
                (number, LastFailure::OtherTest { why })
            })
            .into(),
    }
}

fn an_update() -> UpdateRecord {
    UpdateRecord {
        id: update("update-1"),
        from: release("release-1"),
        to: release("release-2"),
        state: UpdateState::VersionsTested,
        switch: Some(operation("the-switch")),
        versions: [(version("steps"), a_tested_version())].into(),
        used_before: [(
            person("pupil-1"),
            UsedBefore {
                version: version("steps"),
                last_epoch: epoch(3),
            },
        )]
        .into(),
        lost_switches: 2,
        later_copies: 1,
        without_the_owner: true,
        why_stopped: Some("the owner called it off".to_owned()),
        cleared_up: true,
    }
}

fn a_yes(seconds: u64) -> Approval {
    Approval {
        build: BuildHash(Hash::of(b"a build")),
        by: person("owner-1"),
        at: at(seconds),
        taken_back: None,
    }
}

async fn what_is_not_there_is_none(setup: Setup) {
    let ledger = (setup.open)().await;
    let machine = Visitor::new("ana").machine();
    assert_eq!(ledger.machine(&machine.id).await, Ok(None));
    assert_eq!(ledger.machines().await, Ok(vec![]));
    assert_eq!(ledger.machines_there().await, Ok(vec![]));
    assert_eq!(ledger.version(&version("steps")).await, Ok(None));
    assert_eq!(ledger.versions().await, Ok(vec![]));
    assert_eq!(ledger.approval(&a_yes(1).build).await, Ok(None));
    assert_eq!(ledger.update(&update("update-1")).await, Ok(None));
    assert_eq!(ledger.updates().await, Ok(vec![]));
    assert_eq!(ledger.operation(&operation("op")).await, Ok(None));
    assert_eq!(ledger.open_operations().await, Ok(vec![]));

    // A change of something that is not there is an error, never a silent success.
    let missing = Err(LedgerError::Missing);
    assert_eq!(ledger.take_back(&a_yes(1).build, at(2)).await, missing);
    let id = operation("op");
    assert_eq!(ledger.set_step(&id, 0, &StepState::Started).await, missing);
    assert_eq!(ledger.set_state(&id, OperationState::Done).await, missing);
}

/// Every state but `Gone`, also `Unknown`: whoever counts what may still run must not miss one.
async fn machines_that_are_gone_are_left_out_where_nobody_wants_them(setup: Setup) {
    use MachineState::{Draining, Gone, Retiring, Running, Sleeping, Starting, Unknown, Waking};
    let ledger = (setup.open)().await;
    let mut all = vec![];
    for (number, state) in [
        Gone, Unknown, Starting, Running, Draining, Sleeping, Waking, Retiring, Gone,
    ]
    .into_iter()
    .enumerate()
    {
        let mut machine = Visitor::new("ana").machine();
        machine.id = crate::build::machine(&format!("machine-{number}"));
        machine.state = state;
        ledger.save_machine(&machine).await.unwrap();
        all.push(machine);
    }
    assert_eq!(ledger.machines_there().await, Ok(all[1..8].to_vec()));
    // One that goes away leaves this list and stays in the other one. The rest keeps its order.
    all[4].state = Gone;
    ledger.save_machine(&all[4]).await.unwrap();
    let there = [&all[1..4], &all[5..8]].concat();
    assert_eq!(ledger.machines_there().await, Ok(there));
    assert_eq!(ledger.machines().await, Ok(all));
}

async fn a_row_is_added_then_replaced(setup: Setup) {
    let ledger = (setup.open)().await;
    let mut machine = Visitor::new("ana").machine();
    ledger.save_machine(&machine).await.unwrap();
    // A machine that is gone stays in the list, so that it is known if it shows up late.
    machine.state = MachineState::Gone;
    ledger.save_machine(&machine).await.unwrap();
    assert_eq!(ledger.machines().await, Ok(vec![machine]));

    let other = asked("other");
    ledger.save_version(&asked("steps")).await.unwrap();
    ledger.save_version(&other).await.unwrap();
    let steps = built("steps");
    ledger.save_version(&steps).await.unwrap();
    assert_eq!(ledger.version(&steps.id).await, Ok(Some(steps)));
    assert_eq!(ledger.version(&other.id).await, Ok(Some(other)));
    assert_eq!(ledger.versions().await.unwrap().len(), 2);

    let mut update = an_update();
    ledger.save_update(&update).await.unwrap();
    update.state = UpdateState::Switching;
    ledger.save_update(&update).await.unwrap();
    assert_eq!(ledger.updates().await, Ok(vec![update]));
}

async fn a_row_that_has_changed_since_it_was_read_is_not_replaced(setup: Setup) {
    let ledger = (setup.open)().await;
    let changed = Err(LedgerError::Changed);
    let first = asked("steps");
    let second = built("steps");
    // There is none to replace, and nothing is added.
    let answer = ledger.replace_version(Some(&first), &second).await;
    assert_eq!(answer, changed);
    assert_eq!(ledger.versions().await, Ok(vec![]));
    ledger.replace_version(None, &first).await.unwrap();
    assert_eq!(ledger.replace_version(None, &second).await, changed);
    assert_eq!(ledger.version(&first.id).await, Ok(Some(first.clone())));
    let answer = ledger.replace_version(Some(&first), &second).await;
    assert_eq!(answer, Ok(()));
    let answer = ledger.replace_version(Some(&first), &first).await;
    assert_eq!(answer, changed);
    assert_eq!(ledger.versions().await, Ok(vec![second]));

    let first = an_update();
    let mut second = first.clone();
    second.state = UpdateState::Stopped;
    let answer = ledger.replace_update(Some(&first), &second).await;
    assert_eq!(answer, changed);
    ledger.replace_update(None, &first).await.unwrap();
    assert_eq!(ledger.replace_update(None, &second).await, changed);
    let answer = ledger.replace_update(Some(&first), &second).await;
    assert_eq!(answer, Ok(()));
    let answer = ledger.replace_update(Some(&first), &first).await;
    assert_eq!(answer, changed);
    assert_eq!(ledger.updates().await, Ok(vec![second]));
}

/// The rows are read, an answer is written, and then somebody has the older row in their hand.
async fn a_yes_and_an_answer_about_sharing_are_not_lost_to_an_older_row(setup: Setup) {
    let ledger = (setup.open)().await;
    let mut row = built("steps");
    (row.state, row.sharing) = (WishState::Trying, Sharing::WaitingForOwner);
    ledger.replace_version(None, &row).await.unwrap();
    let read = ledger.versions().await.unwrap().remove(0);

    (row.state, row.sharing) = (WishState::Accepted, Sharing::OwnerRefused);
    ledger.replace_version(Some(&read), &row).await.unwrap();
    let marked = |now: &VersionRecord| {
        let mut now = now.clone();
        now.cannot_start = true;
        Some(now)
    };
    let old = marked(&read).unwrap();
    let answer = ledger.replace_version(Some(&read), &old).await;
    assert_eq!(answer, Err(LedgerError::Changed));

    let changed = change_version(&*ledger, read, marked).await;
    assert_eq!(changed, Ok(Change::Stored));
    row.cannot_start = true;
    drop(ledger);
    let ledger = (setup.open)().await;
    assert_eq!(ledger.version(&row.id).await, Ok(Some(row)));
}

async fn all_rows_survive_a_restart(setup: Setup) {
    let ledger = (setup.open)().await;
    let machine = Visitor::new("ana").on("steps", "steps", 3.try_into().unwrap());
    let machine = machine.machine();
    let mut version = built("steps");
    version.state = WishState::Live;
    let (update, yes, mut plan) = (an_update(), a_yes(1), plan("op"));
    ledger.save_machine(&machine).await.unwrap();
    ledger.save_version(&version).await.unwrap();
    ledger.save_update(&update).await.unwrap();
    ledger.approve(&yes).await.unwrap();
    ledger.add_operation(&plan).await.unwrap();
    let made = StepState::Done(json!({ "id": "network-1", "list": [1, null, "x"] }));
    ledger.set_step(&plan.id, 0, &made).await.unwrap();
    plan.steps[0].state = made;
    drop(ledger);

    let ledger = (setup.open)().await;
    assert_eq!(ledger.machine(&machine.id).await, Ok(Some(machine)));
    assert_eq!(ledger.version(&version.id).await, Ok(Some(version)));
    assert_eq!(ledger.update(&update.id).await, Ok(Some(update)));
    assert_eq!(ledger.approval(&yes.build).await, Ok(Some(yes)));
    assert_eq!(ledger.operation(&plan.id).await, Ok(Some(plan.clone())));
    assert_eq!(ledger.open_operations().await, Ok(vec![plan]));
}

/// Nobody can say of it whether the AI wrote the version again. It is stored as it was, letter for letter.
async fn a_row_from_before_we_wrote_down_how_is_still_read(setup: Setup) {
    let mut old = json!(an_update());
    let built = &mut old["versions"]["steps"]["tries"]["last"]["built"];
    let how = built.as_object_mut().unwrap().remove("how");
    assert_eq!(how, Some(json!("rebuilt")));
    let row: UpdateRecord = serde_json::from_value(old.clone()).unwrap();
    let ledger = (setup.open)().await;
    ledger.save_update(&row).await.unwrap();
    drop(ledger);

    let ledger = (setup.open)().await;
    let read = ledger.update(&row.id).await.unwrap().unwrap();
    assert_eq!(json!(read), old);
    let steps = read.versions.get(&version("steps")).unwrap();
    let last = &steps.tries.as_ref().unwrap().last;
    let nobody_knows = matches!(last, Try::Built(new) if new.how.is_none());
    assert!(nobody_knows, "{last:?}");
}

async fn a_row_from_before_we_counted_lost_switches_is_still_read(setup: Setup) {
    let mut old = json!(an_update());
    let count = old.as_object_mut().unwrap().remove("lost_switches");
    assert_eq!(count, Some(json!(2)));
    let row: UpdateRecord = serde_json::from_value(old.clone()).unwrap();
    assert_eq!(row.lost_switches, 0);
    let ledger = (setup.open)().await;
    ledger.save_update(&row).await.unwrap();
    drop(ledger);
    let ledger = (setup.open)().await;
    let read = ledger.update(&row.id).await.unwrap().unwrap();
    assert_eq!(json!(read), old);
}

/// It is stored as it was, letter for letter. What people had in the copy is unknown then.
async fn a_row_from_before_there_was_a_second_copy_is_still_read(setup: Setup) {
    let mut old = json!(an_update());
    let update = old.as_object_mut().unwrap();
    assert!(update.remove("later_copies").is_some());
    assert!(update.remove("without_the_owner").is_some());
    let built = &mut old["versions"]["steps"]["tries"]["last"]["built"];
    let had = built.as_object_mut().unwrap().remove("had_in_the_copy");
    assert!(had.is_some());
    let row: UpdateRecord = serde_json::from_value(old.clone()).unwrap();
    assert_eq!((row.later_copies, row.without_the_owner), (0, false));
    let ledger = (setup.open)().await;
    ledger.save_update(&row).await.unwrap();
    drop(ledger);
    let ledger = (setup.open)().await;
    let read = ledger.update(&row.id).await.unwrap().unwrap();
    assert_eq!(json!(read), old);
}

/// Without the new text, the version would be tested from then on with a label that its app does not have.
async fn a_check_with_a_new_label_comes_back_as_it_was(setup: Setup) {
    let mut row = built("steps");
    let build = row.build.as_mut().unwrap();
    build.check = renamed(&looks_for(&build.check, "Colour"), "Colour", "Shade");
    let ledger = (setup.open)().await;
    ledger.save_version(&row).await.unwrap();
    drop(ledger);

    let ledger = (setup.open)().await;
    let read = ledger.version(&row.id).await.unwrap().unwrap();
    assert_eq!(read, row);
    let labels = json!(read.build.unwrap().check.labels());
    assert_eq!(labels, json!({ "Colour": "Shade" }));
}

/// As such a row was written, without a word about labels. It gets none by being read, so its hash stays right too.
async fn a_build_from_before_a_label_could_change_is_read_as_it_is(setup: Setup) {
    let mut old = json!(asked("steps"));
    old["build"] = json!({
        "hash": Hash::of(b"steps"),
        "release": "release-1",
        "change": [{ "kind": "new", "file": "pages/steps.php", "content": "Steps\n" }],
        "files": { "pages/steps.php": Hash::of(b"Steps\n") },
        "check": {
            "version": 1,
            "names": { "links": ["Steps"], "headings": [], "labels": ["Done"], "records": [] },
            "scenes": [{ "as": "pupil-1", "steps": [
                { "open": "/steps" },
                { "expect_field": { "label": "Colour", "value": "" } },
            ] }],
        },
        "clean_point": "point-1",
        "made_by": { "model": "a-model", "prompt_version": "1" },
    });
    let row: VersionRecord = serde_json::from_value(old.clone()).unwrap();
    let ledger = (setup.open)().await;
    ledger.save_version(&row).await.unwrap();
    drop(ledger);

    let ledger = (setup.open)().await;
    let read = ledger.version(&row.id).await.unwrap().unwrap();
    assert_eq!(json!(read), old);
    let check = read.build.unwrap().check;
    assert_eq!(json!(check.to_run()), old["build"]["check"]);
}

fn a_base(id: &str, letter: &str) -> Base {
    let image = format!("class-app@sha256:{}", letter.repeat(64));
    let reference = ImageRef::new(image).unwrap();
    Base {
        release: release(id),
        app: AppSource::Image { reference },
        point: point(&format!("point-{letter}")),
        school: point(&format!("school-{letter}")),
    }
}

async fn two_releases_have_a_base_each(setup: Setup) {
    let ledger = (setup.open)().await;
    let (one, two) = (a_base("release-1", "a"), a_base("release-2", "b"));
    assert_eq!(ledger.base(&one.release).await, Ok(None));
    ledger.save_base(&one).await.unwrap();
    ledger.save_base(&two).await.unwrap();
    drop(ledger);
    let ledger = (setup.open)().await;
    let both = Ok(vec![one.clone(), two.clone()]);
    assert_eq!(ledger.bases().await, both);
    assert_eq!(ledger.base(&two.release).await, Ok(Some(two.clone())));
    for _ in 0..2 {
        ledger.remove_base(&one.release).await.unwrap();
        assert_eq!(ledger.base(&one.release).await, Ok(None));
        assert_eq!(ledger.bases().await, Ok(vec![two.clone()]));
    }
}

async fn a_yes_can_be_taken_back_and_given_again(setup: Setup) {
    let ledger = (setup.open)().await;
    let first = a_yes(1);
    ledger.approve(&first).await.unwrap();
    ledger.take_back(&first.build, at(5)).await.unwrap();
    let taken_back = Approval {
        taken_back: Some(at(5)),
        ..first.clone()
    };
    assert_eq!(ledger.approval(&first.build).await, Ok(Some(taken_back)));

    let again = a_yes(9);
    ledger.approve(&again).await.unwrap();
    assert_eq!(ledger.approval(&first.build).await, Ok(Some(again)));
    // A yes is for one build only.
    let other = BuildHash(Hash::of(b"another build"));
    assert_eq!(ledger.approval(&other).await, Ok(None));
}

async fn a_plan_is_added_once(setup: Setup) {
    let ledger = (setup.open)().await;
    let first = plan("op");
    ledger.add_operation(&first).await.unwrap();
    let other = Operation {
        steps: vec![],
        ..first.clone()
    };
    let again = ledger.add_operation(&other).await;
    assert_eq!(again, Err(LedgerError::AlreadyThere));
    assert_eq!(ledger.operation(&first.id).await, Ok(Some(first)));
}

async fn a_step_changes_alone(setup: Setup) {
    let ledger = (setup.open)().await;
    let (mut one, two) = (plan("one"), plan("two"));
    ledger.add_operation(&one).await.unwrap();
    ledger.add_operation(&two).await.unwrap();
    for state in [StepState::Started, StepState::Undone] {
        ledger.set_step(&one.id, 1, &state).await.unwrap();
        one.steps[1].state = state;
        assert_eq!(ledger.operation(&one.id).await, Ok(Some(one.clone())));
    }
    ledger
        .set_state(&one.id, OperationState::Undoing)
        .await
        .unwrap();
    one.state = OperationState::Undoing;
    assert_eq!(ledger.operation(&one.id).await, Ok(Some(one.clone())));
    assert_eq!(ledger.operation(&two.id).await, Ok(Some(two)));

    let no_such_step = ledger.set_step(&one.id, 3, &StepState::Started).await;
    assert_eq!(no_such_step, Err(LedgerError::Missing));
}

async fn open_work_is_listed_oldest_first(setup: Setup) {
    let ledger = (setup.open)().await;
    // The names sort the other way round.
    for id in ["e", "d", "c", "b", "a"] {
        ledger.add_operation(&plan(id)).await.unwrap();
    }
    for (id, state) in [
        ("d", OperationState::Done),
        ("c", OperationState::Undoing),
        ("b", OperationState::Undone),
    ] {
        ledger.set_state(&operation(id), state).await.unwrap();
    }
    let open = ledger.open_operations().await.unwrap().into_iter();
    let ids: Vec<_> = open.map(|one| one.id).collect();
    assert_eq!(ids, [operation("e"), operation("c"), operation("a")]);
}

async fn versions_are_listed_oldest_first(setup: Setup) {
    let ledger = (setup.open)().await;
    // The names sort the other way round.
    for id in ["c", "b", "a"] {
        ledger.save_version(&asked(id)).await.unwrap();
    }
    // It has changed, but it is as old as before.
    ledger.save_version(&built("c")).await.unwrap();
    drop(ledger);
    let ledger = (setup.open)().await;
    let versions = Ok(vec![built("c"), asked("b"), asked("a")]);
    assert_eq!(ledger.versions().await, versions);
}

async fn where_a_version_stands_changes_alone_and_only_from_what_we_saw(setup: Setup) {
    let ledger = (setup.open)().await;
    let id = version("steps");
    let (waits, shared) = (Sharing::WaitingForOwner, Sharing::Shared);
    let no_row = ledger.set_sharing(&id, waits, shared).await;
    assert_eq!(no_row, Err(LedgerError::Missing));

    let mut row = built("steps");
    row.cannot_start = true;
    row.sharing = waits;
    ledger.save_version(&row).await.unwrap();
    ledger.save_version(&built("plan")).await.unwrap();
    let changed = ledger
        .set_sharing(&id, Sharing::Candidate, Sharing::InFactory)
        .await;
    assert_eq!(changed, Err(LedgerError::Changed));
    assert_eq!(ledger.version(&id).await, Ok(Some(row.clone())));
    // The second time, nobody has heard the first answer.
    for _ in 0..2 {
        ledger.set_sharing(&id, waits, shared).await.unwrap();
    }
    drop(ledger);
    let ledger = (setup.open)().await;
    row.sharing = shared;
    assert_eq!(ledger.versions().await, Ok(vec![row, built("plan")]));
}

/// The row is read, `set_sharing` comes in between, and then the whole row is replaced.
async fn a_change_of_sharing_is_not_lost_to_an_older_row(setup: Setup) {
    let ledger = (setup.open)().await;
    let mut row = built("steps");
    row.sharing = Sharing::WaitingForOwner;
    ledger.replace_version(None, &row).await.unwrap();
    let read = row.clone();
    let answer = ledger.set_sharing(&row.id, row.sharing, Sharing::Shared);
    answer.await.unwrap();
    row.sharing = Sharing::Shared;

    let marked = |now: &VersionRecord| {
        let mut now = now.clone();
        now.cannot_start = true;
        Some(now)
    };
    let old = marked(&read).unwrap();
    let answer = ledger.replace_version(Some(&read), &old).await;
    assert_eq!(answer, Err(LedgerError::Changed));
    assert_eq!(ledger.version(&row.id).await, Ok(Some(row.clone())));

    let changed = change_version(&*ledger, read, marked).await;
    assert_eq!(changed, Ok(Change::Stored));
    row.cannot_start = true;
    assert_eq!(ledger.version(&row.id).await, Ok(Some(row)));
}

fn a_shared_wish(id: &str) -> SharedWish {
    let named = |id: &str, author: &str| NamedWish {
        version: version(id),
        family: family(id),
        build: BuildHash(Hash::of(id.as_bytes())),
        author: person(author),
    };
    SharedWish {
        family: family(id),
        wishes: vec![named("another", "pupil-2"), named(id, "pupil-1")],
        joined: [person("pupil-3")].into(),
        factory: None,
        open: None,
    }
}

async fn a_family_has_one_shared_wish(setup: Setup) {
    let ledger = (setup.open)().await;
    assert_eq!(ledger.shared_wishes().await, Ok(vec![]));
    assert_eq!(ledger.shared_wish(&family("steps")).await, Ok(None));
    // The names sort the other way round.
    let (first, second) = (a_shared_wish("steps"), a_shared_wish("plan"));
    ledger.add_shared_wish(&first).await.unwrap();
    ledger.add_shared_wish(&second).await.unwrap();
    let other = SharedWish {
        joined: [].into(),
        ..first.clone()
    };
    let again = ledger.add_shared_wish(&other).await;
    assert_eq!(again, Err(LedgerError::AlreadyThere));
    drop(ledger);
    let ledger = (setup.open)().await;
    let one = ledger.shared_wish(&family("steps")).await;
    assert_eq!(one, Ok(Some(first.clone())));
    assert_eq!(ledger.shared_wishes().await, Ok(vec![first, second]));
}

async fn a_report_and_a_yes_leave_the_rest_of_a_shared_wish_alone(setup: Setup) {
    let ledger = (setup.open)().await;
    let (mut wish, other) = (a_shared_wish("steps"), a_shared_wish("plan"));
    let report = |outcome| FactoryReport {
        build: BuildHash(Hash::of(b"steps")),
        found: [(FactoryPart::Marker, outcome)].into(),
    };
    let nobody = ledger.add_joined(&wish.family, &person("ana")).await;
    assert_eq!(nobody, Err(LedgerError::Missing));
    let nothing = report(Outcome::Passed);
    let nothing = ledger.set_factory_report(&wish.family, &nothing).await;
    assert_eq!(nothing, Err(LedgerError::Missing));

    ledger.add_shared_wish(&wish).await.unwrap();
    ledger.add_shared_wish(&other).await.unwrap();
    for outcome in [Outcome::Unsure, Outcome::Passed] {
        let report = report(outcome);
        let set = ledger.set_factory_report(&wish.family, &report).await;
        set.unwrap();
        wish.factory = Some(report);
        for _ in 0..2 {
            let name = person(&format!("{outcome:?}").to_lowercase());
            ledger.add_joined(&wish.family, &name).await.unwrap();
            wish.joined.insert(name);
        }
    }
    drop(ledger);
    let ledger = (setup.open)().await;
    assert_eq!(ledger.shared_wishes().await, Ok(vec![wish, other]));
}

/// Two people press at the same moment. The second one has not seen what the first one did, so nothing happens.
async fn who_may_use_a_wish_changes_alone_and_only_from_what_we_saw(setup: Setup) {
    let ledger = (setup.open)().await;
    let (mut wish, other) = (a_shared_wish("steps"), a_shared_wish("plan"));
    let offered = OpenToOthers {
        offered: Some(at(1)),
        ..OpenToOthers::default()
    };
    let nobody = ledger.change_open(&wish.family, None, &offered).await;
    assert_eq!(nobody, Err(LedgerError::Missing));
    ledger.add_shared_wish(&wish).await.unwrap();
    ledger.add_shared_wish(&other).await.unwrap();

    let opened = OpenToOthers {
        approved: Some(OwnersYes {
            build: BuildHash(Hash::of(b"steps")),
            by: person("teacher-1"),
            at: at(2),
        }),
        ..offered.clone()
    };
    let taken_back = OpenToOthers {
        taken_back: Some(OwnersNo {
            by: person("teacher-2"),
            at: at(3),
        }),
        ..opened.clone()
    };
    let (mut was, never) = (None, OpenToOthers::default());
    for now in [&offered, &opened, &taken_back] {
        let late = ledger.change_open(&wish.family, Some(&never), now).await;
        assert_eq!(late, Err(LedgerError::Changed));
        ledger.change_open(&wish.family, was, now).await.unwrap();
        // The same click again has read what isn't there any more.
        let again = ledger.change_open(&wish.family, was, now).await;
        assert_eq!(again, Err(LedgerError::Changed));
        was = Some(now);
        wish.open = Some(now.clone());
        let name = person("somebody");
        ledger.add_joined(&wish.family, &name).await.unwrap();
        wish.joined.insert(name);
    }
    drop(ledger);
    let ledger = (setup.open)().await;
    assert_eq!(ledger.shared_wishes().await, Ok(vec![wish, other]));
}

/// The last one that is done has made its release live.
async fn updates_are_listed_oldest_first(setup: Setup) {
    let ledger = (setup.open)().await;
    let update = |id: &str, state| UpdateRecord {
        id: update(id),
        state,
        ..an_update()
    };
    // The names sort the other way round.
    for id in ["c", "b", "a"] {
        let new = update(id, UpdateState::Planned);
        ledger.save_update(&new).await.unwrap();
    }
    // It has changed, but it is as old as before.
    let done = update("c", UpdateState::Done);
    ledger.save_update(&done).await.unwrap();
    drop(ledger);
    let ledger = (setup.open)().await;
    let [b, a] = ["b", "a"].map(|id| update(id, UpdateState::Planned));
    assert_eq!(ledger.updates().await, Ok(vec![done, b, a]));
}
