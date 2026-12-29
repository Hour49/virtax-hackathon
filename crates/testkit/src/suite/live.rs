//! The suite for `LiveStore` and `ReleaseState`, which are two sides of one database.

use super::cases;
use crate::build::{
    Visitor, action, at, epoch, extra, family, operation, person, put, release, row, school_time,
    step, version, wish,
};
use crate::school::School;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::future::{Future, poll_fn};
use std::sync::Arc;
use std::task::Poll;
use yours_core::access::{AccessError, PersonAccess, Refusal, Role};
use yours_core::formats::class_app_v1::{NewAssignment, NewMessage, NewSubmission, Read, Write};
use yours_core::ids::{ClassId, JobId, PersonId, TestWorldId};
use yours_core::ports::live::{
    AccessChange, ChangeError, CopyRecords, DataError, Gate, Job, LiveStore, Names, ReleaseState,
    Saved, Session, Switch, SwitchError,
};
use yours_core::secret::Secret;
use yours_core::serves::{AppVersion, World};
use yours_core::text::Text;
use yours_core::time::TextTime;

/// What the real side tests on a real Postgres, with two connections at the same moment.
pub const NOT_PROVEN: [&str; 6] = [
    "two equal saves at once count once",
    "a save and a switch at once: the save counts before the switch, or is refused",
    "closing the gate waits for running saves, also while new ones keep coming",
    "closing the gate gives up after its time limit and leaves the gate open",
    "`live` waits for a switch whose commit is still on its way",
    "a closed gate and a saved answer survive a crash of the database",
];

/// Somebody who is only in the school of the test world.
pub const ONLY_IN_THE_TEST_WORLD: (&str, &str) = ("pupil-7", "Zoe Quill");

/// Two databases with the invented school: the live one and one of a test world, which has one person more. `release-1`
/// is live, the gates are open, and everyone is on the main app with epoch 1.
pub struct Setup {
    pub store: Arc<dyn LiveStore>,
    pub state: Arc<dyn ReleaseState>,
    pub names: Arc<dyn Names>,
    pub test_world: World,
}

/// Runs every case.
pub async fn run(make: impl AsyncFn() -> Setup) {
    cases! { make;
        each_person_reads_only_what_they_may
        me_is_what_the_contract_shows
        everyone_has_a_role_and_a_stranger_has_none
        a_save_can_be_read_and_has_an_answer
        the_app_rules_refuse_a_save
        the_same_save_counts_once
        the_same_save_with_other_content_is_refused
        two_saves_of_one_page_both_count
        a_refused_save_leaves_its_name_free
        a_closed_gate_stops_saves_and_not_reads
        only_the_current_version_and_epoch_may_save
        small_records_belong_to_one_person_and_wish
        the_keys_of_the_accepted_records_are_known
        a_person_has_at_most_1000_records_of_a_wish
        a_trial_keeps_its_records_apart
        yes_makes_the_records_of_the_trial_count
        no_forgets_the_records_of_the_trial
        a_trial_ends_when_its_time_is_up
        joining_copies_the_records
        what_changes_in_the_old_version_during_the_trial_comes_along
        a_no_to_joining_copies_nothing
        a_copied_record_wins_over_an_old_one_and_not_over_the_trial
        a_yes_with_too_many_records_changes_nothing
        joining_with_too_many_records_changes_nothing
        a_running_trial_of_another_version_stays
        access_changes_only_as_it_may
        a_switch_moves_everyone_at_once
        a_switch_that_does_not_fit_changes_nothing
        worlds_do_not_see_each_other
        sessions_end
        a_person_has_at_most_10000_sessions
        jobs_wait_until_they_are_finished
        each_world_knows_its_own_people
    }
}

impl Setup {
    async fn read(&self, who: &Visitor, read: Read) -> Result<Value, DataError> {
        self.store.read(&who.arrive(), &read, who.now).await
    }

    /// The first save of the page.
    async fn save(&self, who: &Visitor, write: &Write) -> Result<Saved, DataError> {
        self.save_as(who, 1, write).await
    }

    async fn save_as(&self, who: &Visitor, number: u16, write: &Write) -> Result<Saved, DataError> {
        let from = who.arrive();
        self.store.save(&from, step(number), write, who.now).await
    }

    /// The value of a small record, as this person's app sees it.
    async fn sees(&self, who: &Visitor, family: &str, key: &str) -> Option<Value> {
        let read = Read::Extra(extra(family, key));
        let answer = self.read(who, read).await.unwrap();
        let found = answer["found"].as_bool().unwrap();
        assert_eq!(answer.get("value").is_some(), found);
        answer.get("value").cloned()
    }

    async fn change(&self, name: &str, change: AccessChange) -> Result<PersonAccess, ChangeError> {
        let (world, person) = (World::Live, person(name));
        let now = school_time();
        self.store
            .change_access(&world, &person, &change, now)
            .await
    }

    async fn start_trial(&self, name: &str, id: &str) -> PersonAccess {
        let until = school_time().plus(3600);
        let version = version(id);
        let start = AccessChange::StartTrial {
            version,
            until,
            copies: None,
        };
        self.change(name, start).await.unwrap()
    }

    /// `shared` on trial, for somebody who uses `steps`. Their records come along.
    async fn join(&self, name: &str) -> PersonAccess {
        let start = AccessChange::StartTrial {
            version: version("shared"),
            until: school_time().plus(3600),
            copies: Some(CopyRecords {
                from: family("family-steps"),
                to: family("family-shared"),
            }),
        };
        self.change(name, start).await.unwrap()
    }

    /// The plan of a switch from `release-1` to `release-2` that changes nobody's version.
    async fn plan(&self) -> Switch {
        let everyone = self.store.everyone(&World::Live).await.unwrap();
        let people = everyone.into_iter();
        Switch {
            operation: operation("the-switch"),
            from: release("release-1"),
            to: release("release-2"),
            people: people
                .map(|(id, access)| (id, access.version().clone()))
                .collect(),
        }
    }
}

fn hand_in(assignment: u64, work: &str) -> Write {
    Write::CreateSubmission(NewSubmission {
        assignment: row(assignment),
        work: Text::new(work).unwrap(),
    })
}

fn message(to: &str, about: &str) -> Write {
    Write::CreateMessage(NewMessage {
        to: person(to),
        about_pupil: person(about),
        text: Text::new("Hello").unwrap(),
    })
}

fn assignment(class: &str, deadline: u64) -> Write {
    Write::CreateAssignment(NewAssignment {
        class: ClassId::new(class).unwrap(),
        title: Text::new("A new task").unwrap(),
        instructions: Text::new("Write one sentence.").unwrap(),
        deadline: TextTime(at(deadline)),
    })
}

fn refused<T>(refusal: Refusal) -> Result<T, DataError> {
    Err(DataError::Refused(refusal))
}

fn ids(answer: &Value) -> Vec<u64> {
    let items = answer["items"].as_array().unwrap().iter();
    items.map(|item| item["id"].as_u64().unwrap()).collect()
}

type Ids = &'static [u64];

const ASSIGNMENTS: Read = Read::Assignments { class: None };
const SUBMISSIONS: Read = Read::Submissions {
    assignment: None,
    pupil: None,
};
const MESSAGES: Read = Read::Messages { about_pupil: None };

async fn each_person_reads_only_what_they_may(setup: Setup) {
    let cases: [(&str, Ids, Ids, Ids); 6] = [
        ("pupil-1", &[1, 2, 3, 4, 5, 6], &[1, 2], &[1]),
        ("pupil-5", &[7, 8], &[12], &[4, 5, 6]),
        (
            "parent-1",
            &[1, 2, 3, 7, 4, 5, 6, 8],
            &[1, 2, 12],
            &[4, 5, 6, 1],
        ),
        ("parent-2", &[1, 2, 3, 4, 5, 6], &[5, 6, 7], &[3]),
        ("teacher-2", &[7, 8], &[12, 13], &[4, 6]),
        (
            "teacher-1",
            &[1, 2, 3, 7, 4, 5, 6, 8],
            &[1, 5, 8, 2, 3, 6, 9, 7, 10, 4, 11, 12, 13],
            &[5, 1, 2, 3],
        ),
    ];
    for (name, assignments, submissions, messages) in cases {
        let who = Visitor::new(name);
        for (read, expected) in [
            (ASSIGNMENTS, assignments),
            (SUBMISSIONS, submissions),
            (MESSAGES, messages),
        ] {
            let answer = setup.read(&who, read.clone()).await.unwrap();
            assert_eq!(ids(&answer), expected, "{name}: {read:?}");
        }
    }

    // A filter makes the list shorter, and never opens anything.
    let pupil = Visitor::new("pupil-1");
    let of = |pupil: &str| Read::Submissions {
        assignment: Some(row(1)),
        pupil: Some(person(pupil)),
    };
    assert_eq!(ids(&setup.read(&pupil, of("pupil-1")).await.unwrap()), [1]);
    assert_eq!(
        ids(&setup.read(&pupil, of("pupil-3")).await.unwrap()),
        [0; 0]
    );
    let class = ClassId::new("class-7b").ok();
    let other_class = setup.read(&pupil, Read::Assignments { class }).await;
    assert_eq!(ids(&other_class.unwrap()), [0; 0]);
    let about_pupil = Some(person("pupil-5"));
    let about = setup.read(&pupil, Read::Messages { about_pupil }).await;
    assert_eq!(ids(&about.unwrap()), [0; 0]);
}

async fn me_is_what_the_contract_shows(setup: Setup) {
    let examples = [
        (
            "teacher-1",
            include_str!("../../../../contracts/class-app-v1/examples/valid-me-get-response.json"),
        ),
        (
            "pupil-5",
            include_str!(
                "../../../../contracts/class-app-v1/examples/valid-pupil-two-teachers.json"
            ),
        ),
    ];
    for (name, example) in examples {
        let example: Value = serde_json::from_str(example).unwrap();
        let me = setup.read(&Visitor::new(name), Read::Me).await.unwrap();
        assert_eq!(me, example["body"], "{name}");
    }
    let parent = setup
        .read(&Visitor::new("parent-1"), Read::Me)
        .await
        .unwrap();
    let children: Vec<_> = parent["children"].as_array().unwrap().iter().collect();
    let children: Vec<_> = children.iter().map(|child| &child["id"]).collect();
    assert_eq!(children, ["pupil-1", "pupil-5"]);
    assert_eq!(parent["contacts"], json!([]), "parents only read");
    let roster = &parent["classes"][0]["pupils"];
    assert_eq!(roster.as_array().unwrap().len(), 1, "only their own child");
}

async fn everyone_has_a_role_and_a_stranger_has_none(setup: Setup) {
    for world in [&World::Live, &setup.test_world] {
        for (name, role) in [
            ("pupil-1", Some(Role::Pupil)),
            ("teacher-1", Some(Role::Teacher)),
            ("parent-1", Some(Role::Parent)),
            ("nobody", None),
        ] {
            let found = setup.store.role(world, &person(name)).await;
            assert_eq!(found, Ok(role), "{name} in {world:?}");
        }
    }
}

async fn a_save_can_be_read_and_has_an_answer(setup: Setup) {
    let pupil = Visitor::new("pupil-1");
    let saved = setup.save(&pupil, &hand_in(5, "My work")).await;
    let expected = json!({
        "id": 14,
        "assignment": 5,
        "pupil": "pupil-1",
        "work": "My work",
        "submitted_at": "2026-12-23T12:00:00Z",
    });
    assert_eq!(saved, Ok(Saved::Now(expected.clone())));
    let list = setup.read(&pupil, SUBMISSIONS).await.unwrap();
    assert_eq!(list["items"][2], expected);

    let teacher = Visitor::new("teacher-1");
    let tomorrow = school_time().plus(86_400).seconds();
    let Ok(Saved::Now(task)) = setup
        .save(&teacher, &assignment("class-7b", tomorrow))
        .await
    else {
        panic!("not saved")
    };
    assert_eq!(
        (&task["id"], &task["created_by"]),
        (&json!(9), &json!("teacher-1"))
    );
    assert_eq!(task["deadline"], "2026-12-24T12:00:00Z");

    let Ok(Saved::Now(sent)) = setup
        .save(&pupil.sends("b"), &message("teacher-1", "pupil-1"))
        .await
    else {
        panic!("not saved")
    };
    assert_eq!((&sent["id"], &sent["from"]), (&json!(7), &json!("pupil-1")));
}

async fn the_app_rules_refuse_a_save(setup: Setup) {
    let now = school_time().seconds();
    let cases = [
        ("pupil-1", hand_in(7, "another class")),
        ("pupil-1", hand_in(99, "no such task")),
        ("pupil-1", hand_in(1, "handed in already")),
        ("teacher-1", hand_in(5, "a teacher")),
        ("parent-1", hand_in(5, "a parent")),
        ("teacher-2", assignment("class-7a", now + 60)),
        ("pupil-1", assignment("class-7a", now + 60)),
        ("teacher-1", assignment("class-7a", now)),
        ("teacher-1", assignment("no-class", now + 60)),
        ("pupil-1", message("teacher-2", "pupil-1")),
        ("pupil-1", message("pupil-2", "pupil-1")),
        ("pupil-1", message("teacher-1", "pupil-2")),
        ("teacher-2", message("pupil-1", "pupil-1")),
        ("teacher-1", message("parent-2", "pupil-1")),
        ("teacher-1", message("teacher-2", "pupil-5")),
        ("parent-1", message("teacher-1", "pupil-1")),
    ];
    for (name, write) in cases {
        let who = Visitor::new(name);
        let saved = setup.save(&who, &write).await;
        assert_eq!(saved, refused(Refusal::AppRule), "{name}: {write:?}");
    }
    for (name, form, write) in [
        ("pupil-5", "a", message("teacher-2", "pupil-5")),
        ("teacher-1", "b", message("parent-1", "pupil-1")),
        ("teacher-1", "c", message("pupil-5", "pupil-5")),
    ] {
        let saved = setup.save(&Visitor::new(name).sends(form), &write).await;
        assert!(matches!(saved, Ok(Saved::Now(_))), "{name}: {saved:?}");
    }
}

async fn the_same_save_counts_once(setup: Setup) {
    let pupil = Visitor::new("pupil-1");
    // The second one must not run into "one hand-in for each task".
    let Ok(Saved::Now(answer)) = setup.save(&pupil, &hand_in(5, "My work")).await else {
        panic!("not saved")
    };
    let later = pupil.clone().at(school_time().plus(30));
    let again = setup.save(&later, &hand_in(5, "My work")).await;
    assert_eq!(again, Ok(Saved::Before(answer)));
    assert_eq!(
        ids(&setup.read(&pupil, SUBMISSIONS).await.unwrap()).len(),
        3
    );

    let hello = message("teacher-1", "pupil-1");
    let letter = pupil.clone().sends("letter");
    setup.save(&letter, &hello).await.unwrap();
    let again = setup.save(&letter, &hello).await;
    assert!(matches!(again, Ok(Saved::Before(_))));
    // The same form of another person is another save.
    let other = Visitor::new("pupil-2").sends("letter");
    let saved = setup.save(&other, &message("teacher-1", "pupil-2")).await;
    assert!(matches!(saved, Ok(Saved::Now(_))));
    let all = setup
        .read(&Visitor::new("teacher-1"), MESSAGES)
        .await
        .unwrap();
    assert_eq!(ids(&all).len(), 4 + 2);
}

async fn the_same_save_with_other_content_is_refused(setup: Setup) {
    let pupil = Visitor::new("pupil-1");
    setup.save(&pupil, &hand_in(5, "My work")).await.unwrap();
    for other in [
        hand_in(5, "Other work"),
        hand_in(6, "My work"),
        message("teacher-1", "pupil-1"),
    ] {
        assert_eq!(
            setup.save(&pupil, &other).await,
            Err(DataError::OtherContent)
        );
    }
    let list = setup.read(&pupil, SUBMISSIONS).await.unwrap();
    assert_eq!(list["items"][2]["work"], "My work");
    assert_eq!(ids(&list).len(), 3);
}

async fn two_saves_of_one_page_both_count(setup: Setup) {
    let pupil = Visitor::new("pupil-1");
    let hello = message("teacher-1", "pupil-1");
    for number in [1, 2] {
        let saved = setup.save_as(&pupil, number, &hello).await;
        assert!(matches!(saved, Ok(Saved::Now(_))), "{number}");
    }
    assert_eq!(ids(&setup.read(&pupil, MESSAGES).await.unwrap()).len(), 3);
}

async fn a_refused_save_leaves_its_name_free(setup: Setup) {
    let pupil = Visitor::new("pupil-1");
    let wrong = setup.save(&pupil, &hand_in(7, "another class")).await;
    assert_eq!(wrong, refused(Refusal::AppRule));
    let right = setup.save(&pupil, &hand_in(5, "My work")).await;
    assert!(matches!(right, Ok(Saved::Now(_))), "{right:?}");
}

async fn a_closed_gate_stops_saves_and_not_reads(setup: Setup) {
    let (state, live) = (&setup.state, World::Live);
    let pupil = Visitor::new("pupil-1");
    setup.save(&pupil, &hand_in(5, "My work")).await.unwrap();
    assert_eq!(state.gate(&live).await, Ok(Gate::Open));
    state.close_gate(&live).await.unwrap();
    assert_eq!(state.gate(&live).await, Ok(Gate::Closed));

    // Not even the old answer of a repeated save.
    for work in [hand_in(5, "My work"), hand_in(6, "More work")] {
        assert_eq!(setup.save(&pupil, &work).await, Err(DataError::GateClosed));
    }
    let until = school_time().plus(60);
    let version = version("steps");
    let trial = setup
        .change(
            "pupil-1",
            AccessChange::StartTrial {
                version,
                until,
                copies: None,
            },
        )
        .await;
    assert_eq!(trial, Err(ChangeError::GateClosed));
    assert_eq!(
        ids(&setup.read(&pupil, SUBMISSIONS).await.unwrap()).len(),
        3
    );

    state.close_gate(&live).await.unwrap();
    state.open_gate(&live).await.unwrap();
    let again = setup.save(&pupil, &hand_in(5, "My work")).await;
    assert!(matches!(again, Ok(Saved::Before(_))));
}

async fn only_the_current_version_and_epoch_may_save(setup: Setup) {
    let old = Visitor::new("pupil-1");
    setup.save(&old, &hand_in(5, "My work")).await.unwrap();
    let moved = setup
        .change("pupil-1", AccessChange::MoveTo(wish("steps")))
        .await;
    assert_eq!(moved.unwrap().epoch(), epoch(2));

    let new = old.clone().on("steps", "family-steps", epoch(2));
    let main = Visitor {
        epoch: epoch(2),
        ..old.clone()
    };
    let other_release = Visitor {
        release: release("release-2"),
        ..new.clone()
    };
    let stranger = Visitor::new("nobody");
    for (who, refusal) in [
        // Also when the save is one that counted before.
        (&old, Refusal::NotCurrent),
        (&other_release, Refusal::OldRelease),
        (&stranger, Refusal::NotCurrent),
    ] {
        assert_eq!(
            setup.save(who, &hand_in(5, "My work")).await,
            refused(refusal)
        );
        assert_eq!(setup.read(who, Read::Me).await, refused(refusal));
    }
    for (who, form) in [(new, "b"), (main, "c")] {
        let saved = setup
            .save(&who.sends(form), &message("teacher-1", "pupil-1"))
            .await;
        assert!(matches!(saved, Ok(Saved::Now(_))), "{saved:?}");
    }
}

async fn small_records_belong_to_one_person_and_wish(setup: Setup) {
    const KEY: &str = "assignment-5.step-1";
    for name in ["pupil-1", "pupil-2"] {
        setup
            .change(name, AccessChange::MoveTo(wish("steps")))
            .await
            .unwrap();
    }
    let ana = Visitor::new("pupil-1").on("steps", "family-steps", epoch(2));
    let dorian = Visitor::new("pupil-2").on("steps", "family-steps", epoch(2));
    let done = |done: bool| Some(json!({ "done": done }));
    assert_eq!(setup.sees(&ana, "family-steps", KEY).await, done(true));
    assert_eq!(setup.sees(&dorian, "family-steps", KEY).await, done(false));

    let saved = setup.save(&ana, &put("family-steps", KEY, json!(7))).await;
    assert_eq!(saved, Ok(Saved::Now(json!({ "value": 7 }))));
    assert_eq!(setup.sees(&ana, "family-steps", KEY).await, Some(json!(7)));
    assert_eq!(setup.sees(&dorian, "family-steps", KEY).await, done(false));

    let delete = Write::DeleteExtra(extra("family-steps", KEY));
    for form in ["delete", "delete again"] {
        let saved = setup.save(&ana.clone().sends(form), &delete).await;
        assert_eq!(saved, Ok(Saved::Now(Value::Null)));
    }
    assert_eq!(setup.sees(&ana, "family-steps", KEY).await, None);

    // The main app has no wish, and the version not this one.
    let main = Visitor {
        epoch: epoch(2),
        ..Visitor::new("pupil-1")
    };
    let other = Read::Extra(extra("family-other", KEY));
    assert_eq!(setup.read(&ana, other).await, refused(Refusal::OtherWish));
    for who in [ana.sends("x"), main.sends("y")] {
        let saved = setup.save(&who, &put("family-other", KEY, json!(1))).await;
        assert_eq!(saved, refused(Refusal::OtherWish));
    }
}

async fn a_person_has_at_most_1000_records_of_a_wish(setup: Setup) {
    setup
        .change("pupil-3", AccessChange::MoveTo(wish("steps")))
        .await
        .unwrap();
    let who = Visitor::new("pupil-3").on("steps", "family-steps", epoch(2));
    for number in 1..=1000 {
        let write = put("family-steps", &format!("key-{number}"), json!(1));
        setup.save_as(&who, number, &write).await.unwrap();
    }
    let who = who.sends("another form");
    let full = setup
        .save_as(&who, 1, &put("family-steps", "one-more", json!(1)))
        .await;
    assert_eq!(full, refused(Refusal::AppRule));
    let replaced = setup
        .save_as(&who, 2, &put("family-steps", "key-1", json!(2)))
        .await;
    assert!(matches!(replaced, Ok(Saved::Now(_))));
}

/// Ana has two accepted records. Her trial of a rebuilt version changes one, deletes the other, and
/// makes a third.
async fn trial_with_records(setup: &Setup) -> (Visitor, Visitor) {
    setup
        .change("pupil-1", AccessChange::MoveTo(wish("steps")))
        .await
        .unwrap();
    let current = Visitor::new("pupil-1").on("steps", "family-steps", epoch(2));
    setup
        .save_as(&current, 1, &put("family-steps", "a", json!("old")))
        .await
        .unwrap();
    setup
        .save_as(&current, 2, &put("family-steps", "b", json!("old")))
        .await
        .unwrap();

    let access = setup.start_trial("pupil-1", "steps-2").await;
    assert_eq!(
        (access.version(), access.epoch()),
        (&wish("steps"), epoch(2))
    );
    let trial = Visitor::new("pupil-1")
        .on("steps-2", "family-steps", epoch(3))
        .built_on("family-below")
        .sends("in the trial");
    assert_eq!(
        records(setup, &trial).await,
        both("old"),
        "it starts with the accepted ones"
    );
    let delete = Write::DeleteExtra(extra("family-steps", "b"));
    setup
        .save_as(&trial, 1, &put("family-steps", "a", json!("new")))
        .await
        .unwrap();
    setup.save_as(&trial, 2, &delete).await.unwrap();
    setup
        .save_as(&trial, 3, &put("family-steps", "c", json!("new")))
        .await
        .unwrap();
    (current, trial)
}

type Three = [Option<Value>; 3];

async fn records(setup: &Setup, who: &Visitor) -> Three {
    [
        setup.sees(who, "family-steps", "a").await,
        setup.sees(who, "family-steps", "b").await,
        setup.sees(who, "family-steps", "c").await,
    ]
}

fn both(value: &str) -> Three {
    [Some(json!(value)), Some(json!(value)), None]
}

fn after_the_trial() -> Three {
    [Some(json!("new")), None, Some(json!("new"))]
}

/// Only of this person, this wish and this world, and without those of a trial.
async fn the_keys_of_the_accepted_records_are_known(setup: Setup) {
    let (_, trial) = trial_with_records(&setup).await;
    let keys = async |world: &World, who: &str, family_id: &str| {
        let (who, family) = (person(who), family(family_id));
        let keys = setup.store.records(world, &who, &family).await.unwrap();
        keys.iter().map(ToString::to_string).collect::<Vec<_>>()
    };
    assert_eq!(records(&setup, &trial).await, after_the_trial());
    let live = World::Live;
    // It is in the invented school, for both pupils.
    const KEY: &str = "assignment-5.step-1";
    let anas = keys(&live, "pupil-1", "family-steps").await;
    assert_eq!(anas, ["a", KEY, "b"]);
    assert_eq!(keys(&live, "pupil-2", "family-steps").await, [KEY]);
    let none = Vec::<String>::new();
    assert_eq!(keys(&live, "pupil-1", "family-below").await, none);
}

async fn a_trial_keeps_its_records_apart(setup: Setup) {
    let (current, trial) = trial_with_records(&setup).await;
    assert_eq!(records(&setup, &trial).await, after_the_trial());
    assert_eq!(records(&setup, &current).await, both("old"));
    let accepted = extra("family-steps", "a");
    let store = &setup.store;
    let record = store
        .record(&World::Live, &person("pupil-1"), &accepted)
        .await;
    assert_eq!(record, Ok(Some(json!("old"))));

    // The current version goes on saving, and the trial does not see its own record change.
    let now = put("family-steps", "a", json!("newer"));
    setup.save_as(&current, 3, &now).await.unwrap();
    assert_eq!(records(&setup, &trial).await, after_the_trial());

    // Real data can be read and not changed, and neither can the records of a wish below.
    let list = setup.read(&trial, SUBMISSIONS).await.unwrap();
    assert_eq!(ids(&list), [1, 2]);
    for write in [
        hand_in(5, "My work"),
        message("teacher-1", "pupil-1"),
        put("family-below", "a", json!(1)),
    ] {
        let saved = setup.save_as(&trial, 9, &write).await;
        assert_eq!(saved, refused(Refusal::TrialMayNotSave), "{write:?}");
    }
}

async fn yes_makes_the_records_of_the_trial_count(setup: Setup) {
    let (current, trial) = trial_with_records(&setup).await;
    let accept = |number| AccessChange::Accept {
        epoch: epoch(number),
    };
    let wrong = setup.change("pupil-1", accept(2)).await;
    assert_eq!(
        wrong,
        Err(ChangeError::NotAllowed(AccessError::NoSuchTrial))
    );
    let yes = setup.change("pupil-1", accept(3)).await.unwrap();
    assert_eq!((yes.version(), yes.epoch()), (&wish("steps-2"), epoch(4)));

    for old in [&current, &trial] {
        assert_eq!(
            setup.read(old, Read::Me).await,
            refused(Refusal::NotCurrent)
        );
    }
    let accepted = Visitor {
        epoch: epoch(4),
        ..trial
    };
    assert_eq!(records(&setup, &accepted).await, after_the_trial());
}

async fn no_forgets_the_records_of_the_trial(setup: Setup) {
    let (current, trial) = trial_with_records(&setup).await;
    let end = AccessChange::EndTrial { epoch: epoch(3) };
    let no = setup.change("pupil-1", end).await.unwrap();
    assert_eq!((no.version(), no.stored_trial()), (&wish("steps"), None));
    assert_eq!(
        setup.read(&trial, Read::Me).await,
        refused(Refusal::NotCurrent)
    );
    assert_eq!(records(&setup, &current).await, both("old"));

    // A new trial of the same version starts clean, also when the one before never got an answer.
    for number in [4, 5] {
        let access = setup.start_trial("pupil-1", "steps-2").await;
        assert_eq!(access.stored_trial().unwrap().epoch, epoch(number));
        let again = Visitor {
            epoch: epoch(number),
            action: action(&format!("trial {number}")),
            ..trial.clone()
        };
        assert_eq!(records(&setup, &again).await, both("old"));
        let write = put("family-steps", "a", json!("new"));
        setup.save(&again, &write).await.unwrap();
    }
}

async fn a_trial_ends_when_its_time_is_up(setup: Setup) {
    let (current, trial) = trial_with_records(&setup).await;
    let late = school_time().plus(3600);
    let trial = trial.at(late);
    let write = put("family-steps", "a", json!("late"));
    assert_eq!(
        setup.save_as(&trial, 9, &write).await,
        refused(Refusal::NotCurrent)
    );
    let accept = AccessChange::Accept { epoch: epoch(3) };
    let (world, ana) = (World::Live, person("pupil-1"));
    let yes = setup.store.change_access(&world, &ana, &accept, late).await;
    assert_eq!(yes, Err(ChangeError::NotAllowed(AccessError::TrialOver)));
    assert_eq!(records(&setup, &current.at(late)).await, both("old"));
}

/// "pupil-1" uses `steps` and tries `shared`, and their ticks come along.
async fn ana_joins(setup: &Setup) -> (Visitor, Visitor) {
    let steps = AccessChange::MoveTo(wish("steps"));
    setup.change("pupil-1", steps).await.unwrap();
    setup.join("pupil-1").await;
    let current = Visitor::new("pupil-1").on("steps", "family-steps", epoch(2));
    let trial = Visitor::new("pupil-1")
        .on("shared", "family-shared", epoch(3))
        .sends("in the trial");
    (current, trial)
}

async fn joining_copies_the_records(setup: Setup) {
    let (_, trial) = ana_joins(&setup).await;
    let tried = put("family-shared", "tried", json!(1));
    setup.save(&trial, &tried).await.unwrap();
    const TICK: &str = "assignment-5.step-1";
    let before = setup.sees(&trial, "family-shared", TICK).await;
    assert!(before.is_some(), "the trial shows what the yes will leave");
    let below = trial.clone().built_on("family-below");
    let elsewhere = setup.sees(&below, "family-below", TICK).await;
    assert_eq!(elsewhere, None, "they count for one wish only");
    // But nothing is copied yet.
    assert_eq!(setup.accepted("pupil-1", "family-shared", TICK).await, None);
    let accept = AccessChange::Accept { epoch: epoch(3) };
    setup.change("pupil-1", accept).await.unwrap();

    for (name, family, key, there) in [
        ("pupil-1", "family-shared", TICK, true),
        ("pupil-1", "family-shared", "tried", true),
        // The old one stays, so that going back loses nothing.
        ("pupil-1", "family-steps", TICK, true),
        ("pupil-1", "family-steps", "tried", false),
        ("pupil-2", "family-shared", TICK, false),
    ] {
        let record = setup.accepted(name, family, key).await;
        assert_eq!(record.is_some(), there, "{name} {family} {key}");
    }
}

/// The trial lasts for days, and the person goes on using their old version.
async fn what_changes_in_the_old_version_during_the_trial_comes_along(setup: Setup) {
    let (current, trial) = ana_joins(&setup).await;
    const TICK: &str = "assignment-5.step-1";
    let is_seen = async |key: &str| setup.sees(&trial, "family-shared", key).await.is_some();
    assert!(is_seen(TICK).await);
    let untick = Write::DeleteExtra(extra("family-steps", TICK));
    setup.save_as(&current, 1, &untick).await.unwrap();
    let tick = put("family-steps", "later", json!(true));
    setup.save_as(&current, 2, &tick).await.unwrap();
    // In the trial they untick what they ticked at home. That counts for the shared version only.
    let both = put("family-steps", "both", json!(true));
    setup.save_as(&current, 3, &both).await.unwrap();
    let untick = Write::DeleteExtra(extra("family-shared", "both"));
    setup.save_as(&trial, 1, &untick).await.unwrap();

    let expected = [(TICK, false), ("later", true), ("both", false)];
    for (key, there) in expected {
        assert_eq!(is_seen(key).await, there, "{key} in the trial");
    }
    let accept = AccessChange::Accept { epoch: epoch(3) };
    setup.change("pupil-1", accept).await.unwrap();
    for (key, there) in expected {
        let record = setup.accepted("pupil-1", "family-shared", key).await;
        assert_eq!(record.is_some(), there, "{key} after the yes");
    }
    let old = setup.accepted("pupil-1", "family-steps", "both").await;
    assert_eq!(old, Some(json!(true)));
}

async fn a_no_to_joining_copies_nothing(setup: Setup) {
    let (current, trial) = ana_joins(&setup).await;
    let tried = put("family-shared", "tried", json!(1));
    setup.save(&trial, &tried).await.unwrap();
    let no = AccessChange::EndTrial { epoch: epoch(3) };
    setup.change("pupil-1", no).await.unwrap();
    const TICK: &str = "assignment-5.step-1";
    for key in [TICK, "tried"] {
        let left = setup.accepted("pupil-1", "family-shared", key).await;
        assert_eq!(left, None, "{key}");
    }
    assert!(setup.sees(&current, "family-steps", TICK).await.is_some());
    // The next trial brings nothing along unless it says so.
    setup.start_trial("pupil-1", "shared").await;
    let again = trial.on("shared", "family-shared", epoch(4));
    assert_eq!(setup.sees(&again, "family-shared", TICK).await, None);
    let accept = AccessChange::Accept { epoch: epoch(4) };
    setup.change("pupil-1", accept).await.unwrap();
    let copied = setup.accepted("pupil-1", "family-shared", TICK).await;
    assert_eq!(copied, None);
}

/// What the person used last counts: first the trial, then the private version, then a record from
/// an earlier time on the shared version.
async fn a_copied_record_wins_over_an_old_one_and_not_over_the_trial(setup: Setup) {
    let keep = async |version: &str, family: &str, number: u64, records: &[(&str, &str)]| {
        let who = Visitor::new("pupil-3").on(version, family, epoch(number));
        for (form, value) in records {
            let write = put(family, form, json!(value));
            setup.save(&who.clone().sends(value), &write).await.unwrap();
        }
    };
    let to = async |id: &str| {
        let moved = setup.change("pupil-3", AccessChange::MoveTo(wish(id)));
        moved.await.unwrap()
    };
    to("shared").await;
    let old = [("a", "old a"), ("b", "old b"), ("c", "old c")];
    keep("shared", "family-shared", 2, &old).await;
    to("steps").await;
    let mine = [("a", "my a"), ("b", "my b")];
    keep("steps", "family-steps", 3, &mine).await;
    setup.join("pupil-3").await;
    keep("shared", "family-shared", 4, &[("a", "tried a")]).await;

    let expected = [("a", "tried a"), ("b", "my b"), ("c", "old c")];
    let trial = Visitor::new("pupil-3").on("shared", "family-shared", epoch(4));
    for (key, value) in expected {
        let seen = setup.sees(&trial, "family-shared", key).await;
        assert_eq!(seen, Some(json!(value)), "{key} in the trial");
    }
    let accept = AccessChange::Accept { epoch: epoch(4) };
    setup.change("pupil-3", accept).await.unwrap();
    for (key, value) in expected {
        let found = setup.accepted("pupil-3", "family-shared", key).await;
        assert_eq!(found, Some(json!(value)), "{key} after the yes");
    }
}

impl Setup {
    /// Saves this many records, `key-1` and so on.
    async fn fill(&self, who: &Visitor, family: &str, count: u16) {
        for number in 1..=count {
            let write = put(family, &format!("key-{number}"), json!(1));
            self.save_as(who, number, &write).await.unwrap();
        }
    }

    async fn accepted(&self, name: &str, family: &str, key: &str) -> Option<Value> {
        let (person, record) = (person(name), extra(family, key));
        let found = self.store.record(&World::Live, &person, &record).await;
        found.unwrap()
    }
}

/// Every save was within the limit, but the current version went on saving during the trial.
async fn a_yes_with_too_many_records_changes_nothing(setup: Setup) {
    let steps = AccessChange::MoveTo(wish("steps"));
    setup.change("pupil-3", steps).await.unwrap();
    let current = Visitor::new("pupil-3").on("steps", "family-steps", epoch(2));
    setup.fill(&current, "family-steps", 998).await;
    let before = setup.start_trial("pupil-3", "steps-2").await;
    let trial = Visitor::new("pupil-3")
        .on("steps-2", "family-steps", epoch(3))
        .sends("in the trial");
    for (number, key) in [(1, "tried-1"), (2, "tried-2")] {
        let write = put("family-steps", key, json!(1));
        setup.save_as(&trial, number, &write).await.unwrap();
    }
    let current = current.sends("later");
    for (number, key) in [(1, "later-1"), (2, "later-2")] {
        let write = put("family-steps", key, json!(1));
        setup.save_as(&current, number, &write).await.unwrap();
    }

    let accept = AccessChange::Accept { epoch: epoch(3) };
    // 1002, and 1001 after the first deletion. A deletion is never too much, also when what is left
    // is still over the limit.
    for (number, key) in [(3, "key-1"), (4, "key-2")] {
        let yes = setup.change("pupil-3", accept.clone()).await;
        assert_eq!(yes, Err(ChangeError::TooManyRecords));
        let access = setup.store.access(&World::Live, &person("pupil-3")).await;
        assert_eq!(access, Ok(Some(before.clone())));
        let tried = setup.accepted("pupil-3", "family-steps", "tried-1").await;
        assert_eq!(tried, None);
        let old = setup.sees(&current, "family-steps", key).await;
        assert_eq!(old, Some(json!(1)));

        let still = setup.sees(&trial, "family-steps", "tried-1").await;
        assert!(still.is_some(), "the trial keeps its records");
        // A new value for a record that is there is never too much either.
        let value = json!(format!("changed before {key}"));
        let update = put("family-steps", "tried-1", value.clone());
        setup.save_as(&trial, number + 10, &update).await.unwrap();
        let still = setup.sees(&trial, "family-steps", "tried-1").await;
        assert_eq!(still, Some(value));

        let delete = Write::DeleteExtra(extra("family-steps", key));
        setup.save_as(&trial, number, &delete).await.unwrap();
    }
    let yes = setup.change("pupil-3", accept).await.unwrap();
    assert_eq!(yes.version(), &wish("steps-2"));
    for (key, there) in [("tried-1", true), ("later-2", true), ("key-2", false)] {
        let record = setup.accepted("pupil-3", "family-steps", key).await;
        assert_eq!(record.is_some(), there, "{key}");
    }
}

async fn joining_with_too_many_records_changes_nothing(setup: Setup) {
    let to = async |id: &str| {
        let moved = setup.change("pupil-3", AccessChange::MoveTo(wish(id)));
        moved.await.unwrap()
    };
    to("shared").await;
    let shared = Visitor::new("pupil-3").on("shared", "family-shared", epoch(2));
    let old = put("family-shared", "old", json!(1));
    setup.save(&shared, &old).await.unwrap();
    to("steps").await;
    let steps = Visitor::new("pupil-3").on("steps", "family-steps", epoch(3));
    let steps = steps.sends("many");
    setup.fill(&steps, "family-steps", 1000).await;

    let before = setup.join("pupil-3").await;
    let trial = Visitor::new("pupil-3").on("shared", "family-shared", epoch(4));
    let accept = AccessChange::Accept { epoch: epoch(4) };
    let yes = setup.change("pupil-3", accept.clone()).await;
    assert_eq!(yes, Err(ChangeError::TooManyRecords));
    let access = setup.store.access(&World::Live, &person("pupil-3")).await;
    assert_eq!(access, Ok(Some(before)));
    let copied = setup.accepted("pupil-3", "family-shared", "key-1").await;
    assert_eq!(copied, None);

    // With the ones that would come along, one more is too many already now.
    let trial = trial.sends("one more");
    let more = put("family-shared", "more", json!(1));
    assert_eq!(setup.save(&trial, &more).await, refused(Refusal::AppRule));
    let delete = Write::DeleteExtra(extra("family-shared", "old"));
    let trial = trial.sends("delete");
    setup.save(&trial, &delete).await.unwrap();
    setup.change("pupil-3", accept).await.unwrap();
    for (key, there) in [("key-1", true), ("key-1000", true), ("old", false)] {
        let record = setup.accepted("pupil-3", "family-shared", key).await;
        assert_eq!(record.is_some(), there, "{key}");
    }
}

/// Two parts of the program start trials, and neither may end one of the other.
async fn a_running_trial_of_another_version_stays(setup: Setup) {
    let first = setup.start_trial("pupil-1", "steps").await;
    let other = |until| AccessChange::StartTrial {
        version: version("shared"),
        until,
        copies: None,
    };
    let refused = setup.change("pupil-1", other(school_time().plus(60))).await;
    let why = ChangeError::NotAllowed(AccessError::OtherTrial);
    assert_eq!(refused, Err(why));
    let (world, ana) = (World::Live, person("pupil-1"));
    let row = setup.store.access(&world, &ana).await;
    assert_eq!(row, Ok(Some(first)));
    // When its time is up, it is in nobody's way.
    let late = school_time().plus(3600);
    let start = other(late.plus(60));
    let row = setup.store.change_access(&world, &ana, &start, late);
    let row = row.await.unwrap();
    assert_eq!(row.stored_trial().unwrap().version, version("shared"));
}

async fn access_changes_only_as_it_may(setup: Setup) {
    let (store, world) = (&setup.store, World::Live);
    let ana = person("pupil-1");
    assert_eq!(
        store.access(&world, &ana).await,
        Ok(Some(PersonAccess::new_person()))
    );
    assert_eq!(store.access(&world, &person("nobody")).await, Ok(None));
    let nobody = setup
        .change("nobody", AccessChange::MoveTo(wish("steps")))
        .await;
    assert_eq!(nobody, Err(ChangeError::NoSuchPerson));
    let no_trial = AccessChange::EndTrial { epoch: epoch(1) };
    let ended = setup.change("pupil-1", no_trial).await;
    assert_eq!(
        ended,
        Err(ChangeError::NotAllowed(AccessError::NoSuchTrial))
    );

    let moved = setup
        .change("pupil-1", AccessChange::MoveTo(wish("steps")))
        .await
        .unwrap();
    assert_eq!(store.access(&world, &ana).await, Ok(Some(moved)));
    let everyone = store.everyone(&world).await.unwrap();
    assert_eq!(everyone.len(), 10);
    let elsewhere = everyone
        .iter()
        .filter(|(_, access)| *access.version() != AppVersion::Main);
    assert_eq!(elsewhere.map(|(id, _)| id).collect::<Vec<_>>(), [&ana]);
}

async fn a_switch_moves_everyone_at_once(setup: Setup) {
    let (state, live) = (&setup.state, World::Live);
    let (current, trial) = trial_with_records(&setup).await;
    let before = state.live(&live).await.unwrap();
    assert_eq!(
        (before.release, before.last_switch),
        (release("release-1"), None)
    );

    state.close_gate(&live).await.unwrap();
    let mut plan = setup.plan().await;
    let ana = plan
        .people
        .iter_mut()
        .find(|(id, _)| *id == person("pupil-1"))
        .unwrap();
    ana.1 = wish("steps-rebuilt");
    state.switch(&live, &plan).await.unwrap();

    let after = state.live(&live).await.unwrap();
    assert_eq!(after.release, release("release-2"));
    assert_eq!(after.last_switch, Some(operation("the-switch")));
    assert_eq!(state.gate(&live).await, Ok(Gate::Closed), "it opens later");
    for (id, access) in setup.store.everyone(&live).await.unwrap() {
        let is_ana = id == person("pupil-1");
        let to = if is_ana {
            wish("steps-rebuilt")
        } else {
            AppVersion::Main
        };
        // Ana had her second epoch, and her trial the third.
        let next = if is_ana { epoch(4) } else { epoch(2) };
        assert_eq!((access.version(), access.epoch()), (&to, next), "{id}");
        assert_eq!(access.stored_trial(), None, "{id}");
    }
    for old in [current.clone(), trial, Visitor::new("pupil-2")] {
        assert_eq!(
            setup.read(&old, Read::Me).await,
            refused(Refusal::OldRelease)
        );
        let same_epoch = Visitor {
            release: release("release-2"),
            ..old
        };
        assert_eq!(
            setup.read(&same_epoch, Read::Me).await,
            refused(Refusal::NotCurrent)
        );
    }
    let rebuilt = Visitor {
        release: release("release-2"),
        ..current.on("steps-rebuilt", "family-steps", epoch(4))
    };
    assert_eq!(
        records(&setup, &rebuilt).await,
        both("old"),
        "the records survive"
    );
}

async fn a_switch_that_does_not_fit_changes_nothing(setup: Setup) {
    let (state, live) = (&setup.state, World::Live);
    let plan = setup.plan().await;
    assert_eq!(state.switch(&live, &plan).await, Err(SwitchError::GateOpen));

    state.close_gate(&live).await.unwrap();
    let mut other = plan.clone();
    other.from = release("release-0");
    assert_eq!(
        state.switch(&live, &other).await,
        Err(SwitchError::OtherRelease)
    );
    let mut fewer = plan.clone();
    fewer.people.pop();
    assert_eq!(
        state.switch(&live, &fewer).await,
        Err(SwitchError::PeopleMissing)
    );

    assert_eq!(
        state.live(&live).await.unwrap().release,
        release("release-1")
    );
    let unmoved = |access: &PersonAccess| *access == PersonAccess::new_person();
    let everyone: Vec<(PersonId, _)> = setup.store.everyone(&live).await.unwrap();
    assert!(everyone.iter().all(|(_, access)| unmoved(access)));

    // Only the first of two switches counts.
    state.switch(&live, &plan).await.unwrap();
    assert_eq!(
        state.switch(&live, &plan).await,
        Err(SwitchError::OtherRelease)
    );
}

async fn worlds_do_not_see_each_other(setup: Setup) {
    let test = &setup.test_world;
    let live = Visitor::new("pupil-1");
    let copy = live.clone().in_world(test);
    setup
        .save(&copy, &hand_in(5, "In the test world"))
        .await
        .unwrap();
    assert_eq!(ids(&setup.read(&copy, SUBMISSIONS).await.unwrap()).len(), 3);
    assert_eq!(ids(&setup.read(&live, SUBMISSIONS).await.unwrap()).len(), 2);
    let saved = setup.save(&live, &hand_in(5, "In the live world")).await;
    assert!(
        matches!(saved, Ok(Saved::Now(_))),
        "not a repeat: {saved:?}"
    );

    setup.state.close_gate(test).await.unwrap();
    assert_eq!(setup.state.gate(&World::Live).await, Ok(Gate::Open));
    let (ana, change) = (person("pupil-1"), AccessChange::MoveTo(wish("steps")));
    setup.state.open_gate(test).await.unwrap();
    let store = &setup.store;
    store
        .change_access(test, &ana, &change, school_time())
        .await
        .unwrap();
    let access = store.access(&World::Live, &ana).await;
    assert_eq!(access, Ok(Some(PersonAccess::new_person())));
}

async fn sessions_end(setup: Setup) {
    let (store, now) = (&setup.store, school_time());
    let key = |key: &str| Secret::new(key.to_owned());
    for name in ["one", "two"] {
        let session = Session {
            key: key(name),
            person: person("pupil-1"),
            until: now.plus(60),
        };
        store.add_session(&session).await.unwrap();
    }
    let person_of = async |name: &str, now| {
        let session = store.session(&key(name), now).await.unwrap();
        session.map(|session| session.person)
    };
    assert_eq!(
        person_of("one", now.plus(59)).await,
        Some(person("pupil-1"))
    );
    assert_eq!(person_of("one", now.plus(60)).await, None);
    assert_eq!(person_of("three", now).await, None);
    store.end_session(&key("one")).await.unwrap();
    store.end_session(&key("one")).await.unwrap();
    assert_eq!(person_of("one", now).await, None);
    assert_eq!(person_of("two", now).await, Some(person("pupil-1")));
}

/// An error for a world that is not there, and never an empty list.
async fn each_world_knows_its_own_people(setup: Setup) {
    let people = School::invented().people.into_iter();
    let mut people: BTreeMap<_, _> = people.map(|one| (one.id, one.name)).collect();
    assert_eq!(setup.names.names(&World::Live).await, Ok(people.clone()));
    let (id, name) = ONLY_IN_THE_TEST_WORLD;
    people.insert(person(id), name.to_owned());
    assert_eq!(setup.names.names(&setup.test_world).await, Ok(people));
    let nowhere = World::Test(TestWorldId::new("nowhere").unwrap());
    setup.names.names(&nowhere).await.unwrap_err();
}

/// Every sign-in adds one, and nobody has to sign out.
async fn a_person_has_at_most_10000_sessions(setup: Setup) {
    let (store, now) = (&setup.store, school_time());
    let signs_in = async |who: &str, number: u64| {
        let session = Session {
            key: Secret::new(format!("{who} {number}")),
            person: person(who),
            until: now.plus(60 + number),
        };
        store.add_session(&session).await.unwrap();
    };
    let is_open = async |who: &str, number: u64| {
        let key = Secret::new(format!("{who} {number}"));
        store.session(&key, now).await.unwrap().is_some()
    };
    signs_in("pupil-2", 0).await;
    // Sixteen at a time, because a real database takes some milliseconds for each.
    for first in (1..=10_000).step_by(16) {
        let numbers = first..(first + 16).min(10_001);
        let mut running: Vec<_> = numbers.map(|n| Box::pin(signs_in("pupil-1", n))).collect();
        poll_fn(|context| {
            running.retain_mut(|one| one.as_mut().poll(context).is_pending());
            if running.is_empty() {
                Poll::Ready(())
            } else {
                Poll::Pending
            }
        })
        .await;
    }
    assert!(is_open("pupil-1", 1).await);
    signs_in("pupil-1", 10_001).await;
    // The oldest goes, and only of the same person.
    let open = [
        is_open("pupil-1", 1).await,
        is_open("pupil-1", 2).await,
        is_open("pupil-1", 10_001).await,
        is_open("pupil-2", 0).await,
    ];
    assert_eq!(open, [false, true, true, true]);
}

async fn jobs_wait_until_they_are_finished(setup: Setup) {
    let store = &setup.store;
    let job = |id: &str| Job {
        id: JobId::new(id).unwrap(),
        kind: "remind".to_owned(),
        input: json!({ "of": id }),
    };
    for id in ["z", "a"] {
        store.add_job(&job(id)).await.unwrap();
    }
    assert_eq!(store.waiting_jobs().await, Ok(vec![job("z"), job("a")]));
    store.finish_job(&job("z").id).await.unwrap();
    assert_eq!(store.waiting_jobs().await, Ok(vec![job("a")]));
}
