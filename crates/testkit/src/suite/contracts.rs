//! The suite for a store that has two contracts for one database (spec 02, "An older contract on newer
//! data"). It uses the setup of `suite::live`, and runs beside it.

use super::cases;
use super::live::Setup;
use crate::build::{
    Visitor, at, contract_2, epoch, extra, family, operation, person, put, release, row,
    school_time, step, version, wish,
};
use serde_json::{Value, json};
use yours_core::access::Refusal;
use yours_core::formats::class_app_v1::{self as v1, ExtraRef, NewSubmission, Read};
use yours_core::formats::class_app_v2 as v2;
use yours_core::ids::{ClassId, Epoch};
use yours_core::ports::live::{AccessChange, DataError, Saved, Switch};
use yours_core::serves::World;
use yours_core::text::Text;
use yours_core::time::TextTime;

/// What the real side tests by itself.
pub const NOT_PROVEN: [&str; 3] = [
    "a crash at any place of the change leaves the old data whole, and it can be made again",
    "every row of every table is the same after the change",
    "the same save at once through both contracts counts once",
];

/// Runs every case.
pub async fn run(make: impl AsyncFn() -> Setup) {
    cases! { make;
        before_the_change_there_is_only_contract_1
        the_change_loses_nothing
        contract_2_shows_the_same_rows_under_its_names
        what_one_contract_saves_the_other_one_shows
        only_the_pupil_and_the_teacher_see_a_private_message
        a_private_message_is_not_counted_for_others
        only_a_pupil_can_write_a_private_message
        one_save_through_both_contracts_counts_once
        an_answer_from_before_the_change_is_given_again
        small_records_survive_and_belong_to_both_contracts
        the_limit_on_small_records_is_one_for_both
        every_check_holds_in_contract_2
        a_trial_saves_only_its_own_records_in_contract_2
        another_world_is_not_changed
    }
}

const EVERYONE: [&str; 10] = [
    "teacher-1",
    "teacher-2",
    "pupil-1",
    "pupil-2",
    "pupil-3",
    "pupil-4",
    "pupil-5",
    "pupil-6",
    "parent-1",
    "parent-2",
];
const MESSAGES: Read = Read::Messages { about_pupil: None };
const SUBMISSIONS: Read = Read::Submissions {
    assignment: None,
    pupil: None,
};
const ASSIGNMENTS: Read = Read::Assignments { class: None };

/// Each kind of list, with and without its filters.
fn reads() -> Vec<Read> {
    let pupil = |name| Some(person(name));
    let class = |id| Read::Assignments {
        class: ClassId::new(id).ok(),
    };
    let about = |name| Read::Messages {
        about_pupil: pupil(name),
    };
    let work = Read::Submissions {
        assignment: Some(row(2)),
        pupil: pupil("pupil-1"),
    };
    vec![
        Read::Me,
        ASSIGNMENTS,
        class("class-7a"),
        class("class-7b"),
        SUBMISSIONS,
        work,
        MESSAGES,
        about("pupil-1"),
        about("pupil-5"),
    ]
}

/// On the main app of release 2, after the switch.
pub(super) fn moved(name: &str) -> Visitor {
    Visitor {
        epoch: epoch(2),
        release: release("release-2"),
        ..Visitor::new(name)
    }
}

/// A save in both contracts.
#[derive(Debug, Clone)]
struct Both {
    old: v1::Write,
    new: v2::Write,
}

fn both(new: v2::Write) -> Both {
    Both {
        old: new.in_v1(),
        new,
    }
}

fn message(to: &str, about: &str, text: &str, teacher_only: bool) -> v2::Write {
    v2::Write::CreateMessage(v2::NewMessage {
        to: person(to),
        about_pupil: person(about),
        text: Text::new(text).unwrap(),
        teacher_only,
    })
}

fn assignment(class: &str, due_at: u64) -> v2::Write {
    v2::Write::ScheduleAssignment(v2::NewAssignment {
        class: ClassId::new(class).unwrap(),
        title: Text::new("A new task").unwrap(),
        instructions: Text::new("Write one sentence.").unwrap(),
        due_at: TextTime(at(due_at)),
    })
}

fn hand_in(assignment: u64) -> v2::Write {
    v2::Write::CreateSubmission(NewSubmission {
        assignment: row(assignment),
        work: Text::new("My work").unwrap(),
    })
}

fn put_v2(family: &str, key: &str, value: Value) -> v2::Write {
    let v1::Write::PutExtra(extra, value) = put(family, key, value) else {
        unreachable!("it is a small record")
    };
    v2::Write::PutExtra(extra, value)
}

/// What contract 2 has to show for an answer of contract 1, if nothing is private.
fn in_v2(mut answer: Value) -> Value {
    if let Some(items) = answer.get_mut("items") {
        for item in items.as_array_mut().unwrap() {
            *item = row_in_v2(item.take());
        }
    }
    answer
}

fn row_in_v2(mut row: Value) -> Value {
    let fields = row.as_object_mut().unwrap();
    if let Some(time) = fields.remove("deadline") {
        fields.insert("due_at".to_owned(), time);
    }
    if fields.contains_key("sent_at") {
        fields.insert("teacher_only".to_owned(), false.into());
    }
    row
}

fn refused<T>(refusal: Refusal) -> Result<T, DataError> {
    Err(DataError::Refused(refusal))
}

fn new(saved: Result<Saved, DataError>) -> Value {
    match saved {
        Ok(Saved::Now(answer)) => answer,
        other => panic!("not saved now: {other:?}"),
    }
}

impl Setup {
    async fn v1(&self, who: &Visitor, read: &Read) -> Result<Value, DataError> {
        self.store.read(&who.arrive(), read, who.now).await
    }

    async fn v2(&self, who: &Visitor, read: &Read) -> Result<Value, DataError> {
        self.store.read_v2(&who.arrive(), read, who.now).await
    }

    async fn save_v1(&self, who: &Visitor, n: u16, write: &v1::Write) -> Result<Saved, DataError> {
        let from = who.arrive();
        self.store.save(&from, step(n), write, who.now).await
    }

    async fn save_v2(&self, who: &Visitor, n: u16, write: &v2::Write) -> Result<Saved, DataError> {
        let from = who.arrive();
        self.store.save_v2(&from, step(n), write, who.now).await
    }

    /// Everything that everybody sees, through both contracts. `who` says how they come.
    async fn all(&self, who: fn(&str) -> Visitor) -> Vec<(Value, Result<Value, DataError>)> {
        let mut all = Vec::new();
        for name in EVERYONE {
            for read in reads() {
                let who = who(name);
                all.push((
                    self.v1(&who, &read).await.unwrap(),
                    self.v2(&who, &read).await,
                ));
            }
        }
        all
    }

    async fn change_data(&self) {
        let world = World::Live;
        self.state.close_gate(&world).await.unwrap();
        let change = [contract_2()];
        self.state.migrate(&world, &change).await.unwrap();
    }

    /// The whole move to release 2. Everybody keeps their version.
    pub(super) async fn moves(&self) {
        self.change_data().await;
        self.switches().await;
    }

    async fn switches(&self) {
        let everyone = self.store.everyone(&World::Live).await.unwrap();
        let everyone = everyone.into_iter();
        let switch = Switch {
            operation: operation("the-switch"),
            from: release("release-1"),
            to: release("release-2"),
            people: everyone
                .map(|(id, row)| (id, row.version().clone()))
                .collect(),
        };
        self.state.switch(&World::Live, &switch).await.unwrap();
        self.state.open_gate(&World::Live).await.unwrap();
    }

    async fn access(&self, name: &str, change: AccessChange) -> Epoch {
        let (world, person) = (World::Live, person(name));
        let store = &self.store;
        let row = store.change_access(&world, &person, &change, school_time());
        row.await.unwrap().last_epoch()
    }
}

async fn before_the_change_there_is_only_contract_1(setup: Setup) {
    let ana = Visitor::new("pupil-1");
    for read in reads() {
        let answer = setup.v2(&ana, &read).await;
        assert_eq!(answer, refused(Refusal::OperationNotAllowed), "{read:?}");
    }
    let hello = message("teacher-1", "pupil-1", "Hello", false);
    let before = setup.v1(&ana, &MESSAGES).await.unwrap();
    let saved = setup.save_v2(&ana, 1, &hello).await;
    assert_eq!(saved, refused(Refusal::OperationNotAllowed));
    assert_eq!(setup.v1(&ana, &MESSAGES).await.unwrap(), before);
    // Its name is still free.
    new(setup.save_v1(&ana, 1, &hello.in_v1()).await);
}

/// Also in the moment between the change and the switch, when release 1 is still the live one.
async fn the_change_loses_nothing(setup: Setup) {
    let before: Vec<_> = setup.all(Visitor::new).await;
    let before: Vec<_> = before.into_iter().map(|(old, _)| old).collect();
    setup.change_data().await;
    for (now, then) in setup.all(Visitor::new).await.iter().zip(&before) {
        assert_eq!(now.0, *then);
    }
    setup.switches().await;
    for (now, then) in setup.all(moved).await.iter().zip(&before) {
        assert_eq!(now.0, *then);
    }
}

async fn contract_2_shows_the_same_rows_under_its_names(setup: Setup) {
    setup.moves().await;
    for (old, new) in setup.all(moved).await {
        assert_eq!(new.unwrap(), in_v2(old));
    }
    let list = setup.v2(&moved("teacher-1"), &ASSIGNMENTS).await.unwrap();
    let first = list["items"][0].as_object().unwrap();
    assert_eq!(first["due_at"], "2026-12-14T16:00:00Z");
    assert!(!first.contains_key("deadline"));
    let list = setup.v2(&moved("teacher-1"), &MESSAGES).await.unwrap();
    assert_eq!(list["items"][0]["teacher_only"], json!(false));
}

/// The answer of a save is the row as a list of the same contract shows it.
async fn what_one_contract_saves_the_other_one_shows(setup: Setup) {
    setup.moves().await;
    let tomorrow = school_time().plus(86_400).seconds();
    let cases = [
        (
            "teacher-1",
            assignment("class-7b", tomorrow),
            ASSIGNMENTS,
            9,
        ),
        ("pupil-1", hand_in(5), SUBMISSIONS, 14),
        (
            "pupil-1",
            message("teacher-1", "pupil-1", "Hello", false),
            MESSAGES,
            7,
        ),
    ];
    for (name, write, list, id) in cases {
        let who = moved(name);
        let write = both(write);
        let old = new(setup
            .save_v1(&who.clone().sends(&format!("old {id}")), 1, &write.old)
            .await);
        // The numbers go on where release 1 stopped.
        assert_eq!(old["id"], id, "{list:?}");
        let mut saved = vec![(old.clone(), row_in_v2(old))];
        // Only one hand-in for each task.
        let is_hand_in = matches!(write.new, v2::Write::CreateSubmission(_));
        let next = if is_hand_in {
            hand_in(6)
        } else {
            write.new.clone()
        };
        let new = new(setup
            .save_v2(&who.clone().sends(&format!("new {id}")), 1, &next)
            .await);
        assert_eq!(new["id"], id + 1, "{list:?}");
        let mut in_v1 = new.clone();
        let fields = in_v1.as_object_mut().unwrap();
        fields.remove("teacher_only");
        if let Some(time) = fields.remove("due_at") {
            fields.insert("deadline".to_owned(), time);
        }
        assert_eq!(row_in_v2(in_v1.clone()), new);
        saved.push((in_v1, new));
        let (v1, v2) = (
            setup.v1(&who, &list).await.unwrap(),
            setup.v2(&who, &list).await.unwrap(),
        );
        for (old, new) in saved {
            assert!(v1["items"].as_array().unwrap().contains(&old), "{old}");
            assert!(v2["items"].as_array().unwrap().contains(&new), "{new}");
        }
    }
}

/// For everybody else, each answer is the one from before: no row, no gap, no other error.
async fn only_the_pupil_and_the_teacher_see_a_private_message(setup: Setup) {
    setup.moves().await;
    let before = setup.all(moved).await;
    let note = message("teacher-1", "pupil-5", "a private note", true);
    let saved = new(setup.save_v2(&moved("pupil-5"), 1, &note).await);
    assert_eq!(saved["teacher_only"], json!(true));
    let after = setup.all(moved).await;

    let mut asked = EVERYONE
        .iter()
        .flat_map(|name| reads().into_iter().map(move |read| (*name, read)));
    for (then, now) in before.into_iter().zip(after) {
        let (name, read) = asked.next().unwrap();
        let what = format!("{name}: {read:?}");
        let of_pupil = Read::Messages {
            about_pupil: Some(person("pupil-5")),
        };
        let is_shown = read == MESSAGES || read == of_pupil;
        if !is_shown || !["pupil-5", "teacher-1"].contains(&name) {
            assert_eq!(now, then, "{what}");
            continue;
        }
        let mut in_v1 = saved.clone();
        in_v1.as_object_mut().unwrap().remove("teacher_only");
        for (then, now, row) in [
            (then.0, now.0, &in_v1),
            (then.1.unwrap(), now.1.unwrap(), &saved),
        ] {
            let mut rows = then["items"].as_array().unwrap().clone();
            rows.push(row.clone());
            assert_eq!(now["items"], json!(rows), "{what}");
        }
    }
}

/// A list has the newest 1,000 rows with 400 KiB of text. What a person may not see must not push
/// anything out of theirs.
async fn a_private_message_is_not_counted_for_others(setup: Setup) {
    setup.moves().await;
    let day = |day: u64| school_time().plus(day * 86_400);
    let (ana, parent) = (moved("pupil-1"), moved("parent-1").at(day(40)));
    let send = async |form: &str, day, write: &v2::Write| {
        let who = ana.clone().sends(form).at(day);
        let answer = new(setup.save_v2(&who, 1, write).await);
        answer["id"].as_u64().unwrap()
    };
    let shown = async |who: &Visitor| {
        let old = setup.v1(who, &MESSAGES).await.unwrap();
        let new = setup.v2(who, &MESSAGES).await.unwrap();
        assert_eq!(
            new["items"].as_array().map(Vec::len),
            old["items"].as_array().map(Vec::len)
        );
        let rows = new["items"].as_array().unwrap().iter();
        rows.map(|row| row["id"].as_u64().unwrap())
            .collect::<Vec<_>>()
    };
    let hello = message("teacher-1", "pupil-1", "Hello", false);
    // The parent has 4 messages in the seed.
    for number in 0..996 {
        send(&format!("hello {number}"), day(number / 50), &hello).await;
    }
    let before = shown(&parent).await;
    assert_eq!((before.len(), before[0]), (1000, 4));

    let secret = message("teacher-1", "pupil-1", "a private note", true);
    send("secret", day(20), &secret).await;
    let long = "\u{1f600}".repeat(8192);
    let long = message("teacher-1", "pupil-1", &long, true);
    let mut secrets = Vec::new();
    for number in 0..13 {
        secrets.push(send(&format!("long {number}"), day(21 + number / 2), &long).await);
    }
    assert_eq!(shown(&parent).await, before);
    // 12 of them are 384 KiB.
    assert_eq!(shown(&ana.clone().at(day(40))).await, secrets[1..]);

    // One more that they may see pushes out the oldest that they see.
    let last = send("last", day(39), &hello).await;
    let mut after = before[1..].to_vec();
    after.push(last);
    assert_eq!(shown(&parent).await, after);
}

async fn only_a_pupil_can_write_a_private_message(setup: Setup) {
    setup.moves().await;
    let before = setup.all(moved).await;
    for (name, to, about) in [
        ("teacher-1", "pupil-1", "pupil-1"),
        ("teacher-1", "parent-1", "pupil-1"),
        ("parent-1", "teacher-1", "pupil-1"),
        ("pupil-1", "teacher-2", "pupil-1"),
        ("pupil-1", "teacher-1", "pupil-2"),
        ("pupil-1", "pupil-2", "pupil-1"),
    ] {
        let note = message(to, about, "a private note", true);
        let saved = setup.save_v2(&moved(name), 1, &note).await;
        assert_eq!(saved, refused(Refusal::AppRule), "{name} to {to}");
    }
    assert_eq!(setup.all(moved).await, before);
}

/// Its old answer would have the fields of the other contract, so it is refused, and nothing changes.
async fn one_save_through_both_contracts_counts_once(setup: Setup) {
    setup.moves().await;
    let version_epoch = setup
        .access("pupil-1", AccessChange::MoveTo(wish("steps")))
        .await;
    let ana = Visitor {
        release: release("release-2"),
        ..Visitor::new("pupil-1").on("steps", "family-steps", version_epoch)
    };
    let tomorrow = school_time().plus(86_400).seconds();
    let record = || extra("family-steps", "a");
    let writes = [
        (moved("teacher-1"), assignment("class-7a", tomorrow)),
        (ana.clone(), hand_in(5)),
        (ana.clone(), message("teacher-1", "pupil-1", "Hello", false)),
        (ana.clone(), put_v2("family-steps", "a", json!(1))),
        (ana, v2::Write::DeleteExtra(record())),
    ];
    for (number, (who, write)) in writes.into_iter().enumerate() {
        let write = both(write);
        for is_old_first in [true, false] {
            // The second round needs a task that is not handed in yet.
            let is_hand_in = matches!(write.new, v2::Write::CreateSubmission(_));
            let write = if is_hand_in && !is_old_first {
                both(hand_in(6))
            } else {
                write.clone()
            };
            let who = who.clone().sends(&format!("{number} {is_old_first}"));
            let first = if is_old_first {
                setup.save_v1(&who, 1, &write.old).await
            } else {
                setup.save_v2(&who, 1, &write.new).await
            };
            let answer = new(first);
            let saved = setup.all_of(&who).await;
            let (old, new) = (
                setup.save_v1(&who, 1, &write.old).await,
                setup.save_v2(&who, 1, &write.new).await,
            );
            let (same, other) = if is_old_first { (old, new) } else { (new, old) };
            assert_eq!(same, Ok(Saved::Before(answer)), "{write:?}");
            assert_eq!(other, Err(DataError::OtherContent), "{write:?}");
            assert_eq!(setup.all_of(&who).await, saved, "{write:?}");
        }
    }

    // What the message promises is part of its content too.
    let pupil = moved("pupil-2");
    let hello = |teacher_only| message("teacher-1", "pupil-2", "Hello", teacher_only);
    new(setup.save_v2(&pupil, 1, &hello(true)).await);
    let shown = setup.save_v2(&pupil, 1, &hello(false)).await;
    assert_eq!(shown, Err(DataError::OtherContent));
}

impl Setup {
    /// What this person sees, with the small record of the test above.
    async fn all_of(&self, who: &Visitor) -> Vec<Value> {
        let mut all = Vec::new();
        for read in reads() {
            all.push(self.v2(who, &read).await.unwrap());
        }
        if who.wishes.own.is_some() {
            let record = Read::Extra(extra("family-steps", "a"));
            all.push(self.v2(who, &record).await.unwrap());
        }
        all
    }
}

async fn an_answer_from_before_the_change_is_given_again(setup: Setup) {
    let teacher = Visitor::new("teacher-1");
    let tomorrow = school_time().plus(86_400).seconds();
    let write = both(assignment("class-7a", tomorrow));
    let answer = new(setup.save_v1(&teacher, 1, &write.old).await);
    setup.moves().await;
    let teacher = moved("teacher-1");
    let again = setup.save_v1(&teacher, 1, &write.old).await;
    assert_eq!(again, Ok(Saved::Before(answer.clone())));
    assert!(answer.get("deadline").is_some());
    let other = setup.save_v2(&teacher, 1, &write.new).await;
    assert_eq!(other, Err(DataError::OtherContent));
}

/// The accepted ones of every family, those of a running trial until the switch ends it, and what each
/// contract does to them afterwards.
async fn small_records_survive_and_belong_to_both_contracts(setup: Setup) {
    let records = [
        ("family-steps", "done", json!({ "done": [1, null, "é"] })),
        ("family-other", "nothing", Value::Null),
    ];
    let own = |epoch| {
        let who = Visitor::new("pupil-1").on("steps", "family-steps", epoch);
        who.built_on("family-other")
    };
    let steps = setup
        .access("pupil-1", AccessChange::MoveTo(wish("steps")))
        .await;
    for (number, (family, key, value)) in (1..).zip(&records) {
        let write = put(family, key, value.clone());
        new(setup.save_v1(&own(steps), number, &write).await);
    }
    let until = school_time().plus(3600);
    let start = AccessChange::StartTrial {
        version: version("tried"),
        until,
        copies: None,
    };
    let trial = setup.access("pupil-1", start).await;
    let trying = Visitor::new("pupil-1").on("tried", "family-steps", trial);
    let write = put("family-steps", "done", json!("tried"));
    new(setup
        .save_v1(&trying.clone().sends("trial"), 1, &write)
        .await);

    setup.change_data().await;
    let done = extra("family-steps", "done");
    setup
        .assert_record(&trying, &done, Some(&json!("tried")))
        .await;
    setup.switches().await;

    let after = trial.next().unwrap();
    let own = Visitor {
        release: release("release-2"),
        ..own(after)
    };
    for (family, key, value) in &records {
        let record = extra(family, key);
        setup.assert_record(&own, &record, Some(value)).await;
        let accepted = setup.store.record(&World::Live, &own.person, &record).await;
        assert_eq!(accepted.unwrap().as_ref(), Some(value));
    }
    // From the seed.
    let seed = extra("family-steps", "assignment-5.step-1");
    let done_before = json!({ "done": true });
    setup.assert_record(&own, &seed, Some(&done_before)).await;

    setup.assert_both_change_records(&own.sends("after")).await;
}

impl Setup {
    /// Each contract changes a record, and both show it.
    async fn assert_both_change_records(&self, own: &Visitor) {
        new(self
            .save_v1(own, 1, &put("family-steps", "a", json!(1)))
            .await);
        self.assert_record(own, &extra("family-steps", "a"), Some(&json!(1)))
            .await;
        let answer = new(self
            .save_v2(own, 2, &put_v2("family-steps", "a", json!(2)))
            .await);
        assert_eq!(answer, json!({ "value": 2 }));
        self.assert_record(own, &extra("family-steps", "a"), Some(&json!(2)))
            .await;
        let delete = v2::Write::DeleteExtra(extra("family-steps", "a"));
        assert_eq!(new(self.save_v2(own, 3, &delete).await), Value::Null);
        self.assert_record(own, &extra("family-steps", "a"), None)
            .await;
    }

    /// Both contracts say the same about it.
    async fn assert_record(&self, who: &Visitor, record: &ExtraRef, expected: Option<&Value>) {
        let read = Read::Extra(record.clone());
        let expected = match expected {
            Some(value) => json!({ "found": true, "value": value }),
            None => json!({ "found": false }),
        };
        for answer in [self.v1(who, &read).await, self.v2(who, &read).await] {
            assert_eq!(answer, Ok(expected.clone()), "{record:?}");
        }
    }
}

async fn the_limit_on_small_records_is_one_for_both(setup: Setup) {
    setup.moves().await;
    let own = setup
        .access("pupil-3", AccessChange::MoveTo(wish("steps")))
        .await;
    let who = Visitor {
        release: release("release-2"),
        ..Visitor::new("pupil-3").on("steps", "family-steps", own)
    };
    for number in 1..=1000 {
        let key = format!("key-{number}");
        let saved = if number % 2 == 0 {
            let write = put("family-steps", &key, json!(1));
            setup.save_v1(&who, number, &write).await
        } else {
            let write = put_v2("family-steps", &key, json!(1));
            setup.save_v2(&who, number, &write).await
        };
        new(saved);
    }
    let more = who.sends("more");
    let one_more = put_v2("family-steps", "one-more", json!(1));
    let (old, too_many) = (one_more.in_v1(), refused(Refusal::AppRule));
    assert_eq!(setup.save_v1(&more, 1, &old).await, too_many);
    assert_eq!(setup.save_v2(&more, 1, &one_more).await, too_many);
    let change = put_v2("family-steps", "key-1", json!(2));
    new(setup.save_v2(&more, 1, &change).await);
}

/// The lines 5 and 7 of the decision, and the gate. They are the same ones, whichever contract asks.
async fn every_check_holds_in_contract_2(setup: Setup) {
    setup.moves().await;
    let hello = message("teacher-1", "pupil-1", "Hello", false);
    let now = school_time().seconds();

    let old_release = Visitor {
        epoch: epoch(2),
        ..Visitor::new("pupil-1")
    };
    let old_epoch = Visitor {
        epoch: epoch(1),
        ..moved("pupil-1")
    };
    for (who, why) in [
        (old_release, Refusal::OldRelease),
        (old_epoch, Refusal::NotCurrent),
    ] {
        assert_eq!(setup.v2(&who, &Read::Me).await, refused(why));
        assert_eq!(setup.save_v2(&who, 1, &hello).await, refused(why));
    }

    for (name, write) in [
        ("pupil-1", hand_in(7)),
        ("pupil-1", hand_in(1)),
        ("teacher-1", hand_in(5)),
        ("teacher-2", assignment("class-7a", now + 60)),
        ("pupil-1", assignment("class-7a", now + 60)),
        ("teacher-1", assignment("class-7a", now)),
        ("pupil-1", message("teacher-2", "pupil-1", "Hello", false)),
        ("parent-1", message("teacher-1", "pupil-1", "Hello", false)),
        ("teacher-1", message("parent-2", "pupil-1", "Hello", false)),
    ] {
        let saved = setup.save_v2(&moved(name), 1, &write).await;
        assert_eq!(saved, refused(Refusal::AppRule), "{name}: {write:?}");
    }

    setup.state.close_gate(&World::Live).await.unwrap();
    let saved = setup.save_v2(&moved("pupil-1"), 1, &hello).await;
    assert_eq!(saved, Err(DataError::GateClosed));
    assert!(setup.v2(&moved("pupil-1"), &MESSAGES).await.is_ok());
}

/// Line 6, for a trial and for the wishes of a version.
async fn a_trial_saves_only_its_own_records_in_contract_2(setup: Setup) {
    setup.moves().await;
    let hello = message("teacher-1", "pupil-1", "Hello", false);
    let start = AccessChange::StartTrial {
        version: version("tried"),
        until: school_time().plus(3600),
        copies: None,
    };
    let trial = setup.access("pupil-1", start).await;
    let trying = Visitor {
        release: release("release-2"),
        ..Visitor::new("pupil-1").on("tried", "family-new", trial)
    };
    let trying = trying.built_on("family-steps");
    let may_not = refused(Refusal::TrialMayNotSave);
    assert_eq!(setup.save_v2(&trying, 1, &hello).await, may_not);
    let inherited = put_v2("family-steps", "a", json!(1));
    assert_eq!(setup.save_v2(&trying, 1, &inherited).await, may_not);
    let other = put_v2("family-other", "a", json!(1));
    let of_another = refused(Refusal::OtherWish);
    assert_eq!(setup.save_v2(&trying, 1, &other).await, of_another);
    let read = Read::Extra(extra("family-other", "a"));
    assert_eq!(setup.v2(&trying, &read).await, refused(Refusal::OtherWish));
    new(setup
        .save_v2(&trying, 1, &put_v2("family-new", "a", json!(1)))
        .await);
    let record = ExtraRef {
        family: family("family-new"),
        key: extra("family-new", "a").key,
    };
    let accepted = setup.store.record(&World::Live, &trying.person, &record);
    assert_eq!(accepted.await, Ok(None), "it is only of the trial");
}

async fn another_world_is_not_changed(setup: Setup) {
    setup.moves().await;
    let ana = Visitor::new("pupil-1").in_world(&setup.test_world);
    let list = setup.v1(&ana, &ASSIGNMENTS).await.unwrap();
    assert!(list["items"][0].get("deadline").is_some());
    let answer = setup.v2(&ana, &ASSIGNMENTS).await;
    assert_eq!(answer, refused(Refusal::OperationNotAllowed));
}
