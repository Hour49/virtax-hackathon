//! The recording of a watched page, which a visit to a test world asks for.
#![allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic)]
mod support;

use serde_json::{Value, json};
use std::collections::BTreeMap;
use support::*;
use yours_access::{Access, Error, Operation, Output, Watched};
use yours_core::access::Refusal;
use yours_core::formats::class_app_v1::Read;
use yours_core::formats::class_app_v2::Write;
use yours_core::formats::release::{ContractName, FieldName, OperationKind, OperationName};
use yours_core::ids::{ClassId, Hash, PersonId};
use yours_core::ports::live::{AccessChange, LiveStore, ReleaseState};
use yours_core::ports::system::Clock;
use yours_core::ports::versions::DataOperation;
use yours_core::serves::{AppVersion, World};
use yours_testkit::build::*;
use yours_testkit::run;

/// The page of the rig is open and watched.
fn watched(rig: &Rig, most: usize) -> Access {
    let (ledger, live) = (rig.ledger.clone(), rig.live.clone());
    let access = Access::new(key(), rig.clock.clone(), ledger, live, vec![]);
    access.open_watched(rig.pages[0].clone(), most).unwrap();
    access
}

fn ask(access: &Access, rig: &Rig, read: Read) -> Result<Output, Error> {
    let operation = Operation::Read(read);
    run(access.execute(&rig.caller, rig.wire.as_ref(), &operation))
}

fn end(access: &Access, rig: &Rig) -> Option<Watched> {
    access.end_watched(&rig.pass.request)
}

fn allowed(watched: &Watched) -> Vec<bool> {
    watched.operations.iter().map(|one| one.allowed).collect()
}

#[test]
fn the_recording_ends_with_its_page() {
    let rig = Rig::current();
    let access = watched(&rig, 10);
    ask(&access, &rig, Read::Me).unwrap();
    assert_eq!(allowed(&end(&access, &rig).unwrap()), [true]);
    assert_eq!(end(&access, &rig), None);
    ask(&access, &rig, Read::Me).unwrap_err();
    assert_eq!(end(&access, &rig), None);
}

/// "Nobody wrote anything down" is not the same as "it asked for nothing".
#[test]
fn a_page_that_nobody_watches_has_no_recording() {
    let rig = Rig::current();
    let live = rig.live.clone();
    let pages = rig.pages.clone();
    let access = Access::new(key(), rig.clock.clone(), rig.ledger.clone(), live, pages);
    ask(&access, &rig, Read::Me).unwrap();
    assert_eq!(end(&access, &rig), None);
}

#[test]
fn a_full_list_says_so_and_the_app_notices_nothing() {
    let rig = Rig::current();
    let access = watched(&rig, 1);
    ask(&access, &rig, Read::Me).unwrap();
    ask(&access, &rig, Read::Me).unwrap();
    let watched = end(&access, &rig).unwrap();
    assert!(watched.too_many && watched.failure.is_none());
    assert_eq!(watched.operations.len(), 1);
}

/// The limit of requests at once refuses it before anything else looks at it.
#[test]
fn a_request_over_the_limit_at_once_is_written_down_too() {
    let rig = Rig::current();
    let access = watched(&rig, 10).with_most_running(0);
    let refused = ask(&access, &rig, Read::Me);
    assert_eq!(refused, Err(Error::TooManyRequests));
    let watched = end(&access, &rig).unwrap();
    assert_eq!(allowed(&watched), [false]);
    assert_eq!(watched.failure, None);
}

/// It worked when the page was opened, so the version can do nothing about it.
#[test]
fn a_right_that_ends_during_the_page_is_our_failure_and_another_wish_is_not() {
    let rig = Rig::current();
    let access = watched(&rig, 10);
    let others = Read::Extra(extra("another-wish", "a"));
    let refused = |why| Err(Error::Refused(why));
    assert_eq!(ask(&access, &rig, others), refused(Refusal::OtherWish));
    let back = AccessChange::MoveTo(AppVersion::Main);
    let (person, now) = (&rig.pass.person, rig.clock.now());
    run(rig.live.change_access(&World::Live, person, &back, now)).unwrap();
    assert_eq!(ask(&access, &rig, Read::Me), refused(Refusal::NotCurrent));
    let watched = end(&access, &rig).unwrap();
    assert_eq!(watched.failure, Some(Error::Refused(Refusal::NotCurrent)));
    assert_eq!(allowed(&watched), [false, false]);

    let access = self::watched(&Rig::current(), 10);
    let rig = Rig::current();
    let others = Read::Extra(extra("another-wish", "a"));
    ask(&access, &rig, others).unwrap_err();
    assert_eq!(end(&access, &rig).unwrap().failure, None);
}

/// It has our signature and the ID of the open page, and is still not the pass that the page got.
#[test]
fn another_pass_with_the_same_page_puts_nothing_into_the_list() {
    let mut rig = Rig::current();
    let access = watched(&rig, 10);
    let mut other = rig.pass.clone();
    other.person = person("pupil-2");
    rig.wire = Some(signed(&claims(&other)));
    ask(&access, &rig, Read::Me).unwrap_err();
    assert_eq!(end(&access, &rig).unwrap().operations, []);
}

/// Each field by itself.
fn hashes(fields: &Value) -> BTreeMap<FieldName, Hash> {
    let fields = fields.as_object().unwrap().iter();
    let hash = |value: &Value| Hash::of(value.to_string().as_bytes());
    let fields = fields.map(|(name, value)| (FieldName::new(name.as_str()).unwrap(), hash(value)));
    fields.collect()
}

/// A request, and what has to be written down about it: name, whose, fields, and whether it is allowed.
type Asked = (Operation, &'static str, Vec<PersonId>, Value, bool);

fn reads_of_contract_2() -> [Asked; 4] {
    let own = || vec![person("pupil-1")];
    let class = serde_json::from_value(json!("class-7a")).unwrap();
    let record = json!({ "family": "version-steps", "key": "tick" });
    [
        (Read::Me, "me.get", own(), json!({})),
        (
            Read::Assignments { class: Some(class) },
            "assignments.list",
            vec![],
            json!({ "class": "class-7a" }),
        ),
        (
            Read::Messages { about_pupil: None },
            "messages.list",
            own(),
            json!({}),
        ),
        (
            Read::Extra(extra("version-steps", "tick")),
            "extras.get",
            own(),
            record,
        ),
    ]
    .map(|(read, name, about, fields)| (Operation::ReadV2(read), name, about, fields, true))
}

fn saves_of_contract_2() -> Vec<Asked> {
    let own = || vec![person("pupil-1")];
    let tick = || extra("version-steps", "tick");
    let task = json!({
        "class": "class-7a", "title": "t", "instructions": "i", "due_at": "2026-12-30T12:00:00Z"
    });
    let note = json!({
        "to": "teacher-1", "about_pupil": "pupil-1", "text": "a note", "teacher_only": true
    });
    let work = json!({ "assignment": 5, "work": "My work" });
    let record = json!({ "family": "version-steps", "key": "tick" });
    let mut kept = record.clone();
    kept["value"] = json!([1, null]);
    let writes = [
        // A pupil may not do that.
        (
            Write::ScheduleAssignment(serde_json::from_value(task.clone()).unwrap()),
            "assignments.schedule",
            vec![],
            task,
            false,
        ),
        (
            Write::CreateMessage(serde_json::from_value(note.clone()).unwrap()),
            "messages.create",
            own(),
            note,
            true,
        ),
        (
            Write::CreateSubmission(serde_json::from_value(work.clone()).unwrap()),
            "submissions.create",
            own(),
            work,
            true,
        ),
        (
            Write::PutExtra(
                tick(),
                serde_json::from_value(kept["value"].clone()).unwrap(),
            ),
            "extras.put",
            own(),
            kept,
            true,
        ),
        (
            Write::DeleteExtra(tick()),
            "extras.delete",
            own(),
            record,
            true,
        ),
    ];
    let numbered = (1..).zip(writes);
    let saves = numbered.map(|(number, (write, name, about, fields, allowed))| {
        (save_v2(number, write), name, about, fields, allowed)
    });
    saves.collect()
}

fn save_v2(number: u16, write: Write) -> Operation {
    Operation::SaveV2 {
        step: step(number),
        form: form(),
        write,
    }
}

/// Everything of contract 2 under its own names, also what was asked for before there was one. The content
/// has the fields of contract 2, so a private message is another one than an ordinary one.
#[test]
fn what_a_page_asks_in_contract_2_is_written_down_with_its_contract() {
    let rig = Rig::current();
    let access = watched(&rig, 20);
    let send = |asked: &Operation| run(access.execute(&rig.caller, rig.wire.as_ref(), asked));
    let early = send(&Operation::ReadV2(Read::Me));
    assert_eq!(early, Err(Error::Refused(Refusal::OperationNotAllowed)));
    run(rig.live.migrate(&World::Live, &[contract_2()])).unwrap();
    let mut right = Vec::new();
    for (asked, name, about, fields, allowed) in reads_of_contract_2()
        .into_iter()
        .chain(saves_of_contract_2())
    {
        assert_eq!(send(&asked).is_ok(), allowed, "{name}");
        right.push(DataOperation {
            contract: ContractName::new("class-app-v2").unwrap(),
            operation: OperationName::new(name).unwrap(),
            kind: if matches!(asked, Operation::ReadV2(_)) {
                OperationKind::Read
            } else {
                OperationKind::Write
            },
            about,
            classes: fields["class"]
                .as_str()
                .map(|id| ClassId::new(id).unwrap())
                .into_iter()
                .collect(),
            content: hashes(&fields),
            allowed,
        });
    }
    let early = DataOperation {
        allowed: false,
        ..right[0].clone()
    };
    right.insert(0, early);
    let watched = end(&access, &rig).unwrap();
    assert_eq!(watched.operations, right);
    assert_eq!(watched.failure, None);
}
