use crate::support::*;
use serde_json::{Value, json};
use std::sync::Arc;
use yours_adapter_postgres::v1::Postgres;
use yours_core::access::Refusal;
use yours_core::formats::class_app_v1::{NewAssignment, NewMessage, NewSubmission, Read, Write};
use yours_core::ids::{ClassId, TestWorldId};
use yours_core::ports::live::{
    AccessChange, DataError, Gate, LiveStore, Names, ReleaseState, Saved, StoreError, SwitchError,
};
use yours_core::serves::World;
use yours_core::text::Text;
use yours_core::time::TextTime;
use yours_testkit::build::{
    Visitor, epoch, extra, operation, person, put, row, school_time, step, version, wish,
};

fn hand_in() -> Write {
    Write::CreateSubmission(NewSubmission {
        assignment: row(5),
        work: Text::new("My work").unwrap(),
    })
}

async fn save(
    store: &Postgres,
    who: &Visitor,
    number: u16,
    write: &Write,
) -> Result<Saved, DataError> {
    store
        .save(&who.arrive(), step(number), write, who.now)
        .await
}

#[tokio::test]
async fn mutation_and_repeat_answer_roll_back_together_on_commit_failure() {
    let case = Case::new().await;
    let store = case.adapter("atomic").await;
    let sql = case.raw("fault").await;
    sql.batch_execute(
        "CREATE FUNCTION vx_fail() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN RAISE EXCEPTION 'fixture commit rejection'; END $$;
         CREATE CONSTRAINT TRIGGER vx_fail AFTER INSERT OR UPDATE ON applied_requests
         DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION vx_fail();"
    ).await.unwrap();
    let who = Visitor::new("pupil-1");
    let failed = save(&store, &who, 1, &hand_in()).await;
    assert!(
        matches!(failed, Err(DataError::Store(StoreError::Failed { .. }))),
        "a server rejection is a definite failure: {failed:?}"
    );
    assert_eq!(
        sql.query_one("SELECT count(*) FROM applied_requests", &[])
            .await
            .unwrap()
            .get::<_, i64>(0),
        0
    );
    assert_eq!(
        sql.query_one(
            "SELECT count(*) FROM submissions WHERE pupil='pupil-1' AND assignment=5",
            &[]
        )
        .await
        .unwrap()
        .get::<_, i64>(0),
        0
    );
    sql.batch_execute("DROP TRIGGER vx_fail ON applied_requests")
        .await
        .unwrap();
    let Saved::Now(answer) = save(&store, &who, 1, &hand_in()).await.unwrap() else {
        panic!("a failed save must leave its key free")
    };
    assert_eq!(
        save(&store, &who, 1, &hand_in()).await,
        Ok(Saved::Before(answer))
    );
}

#[tokio::test]
async fn current_rights_precede_repeat_identity_and_content_rules() {
    let case = Case::new().await;
    let store = case.adapter("rights").await;
    let who = Visitor::new("pupil-1");
    let Saved::Now(first) = save(&store, &who, 1, &hand_in()).await.unwrap() else {
        panic!("first hand-in must save")
    };
    assert_eq!(
        save(&store, &who, 1, &hand_in()).await,
        Ok(Saved::Before(first))
    );
    assert_eq!(
        save(&store, &who.clone().sends("another form"), 1, &hand_in()).await,
        Err(DataError::Refused(Refusal::AppRule))
    );
    let sql = case.raw("revoke").await;
    sql.batch_execute(
        "UPDATE classes SET pupils=array_remove(pupils, 'pupil-1') WHERE id='class-7a'",
    )
    .await
    .unwrap();
    for write in [
        hand_in(),
        Write::CreateSubmission(NewSubmission {
            assignment: row(5),
            work: Text::new("Changed").unwrap(),
        }),
    ] {
        assert_eq!(
            save(&store, &who, 1, &write).await,
            Err(DataError::Refused(Refusal::AppRule)),
            "neither the old answer nor OtherContent may bypass revoked rights"
        );
    }
}

#[tokio::test]
async fn a_different_switch_operation_cannot_claim_our_committed_switch() {
    let case = Case::new().await;
    let store = case.adapter("switch").await;
    store.close_gate(&World::Live).await.unwrap();
    let mut plan = case.plan();
    store.switch(&World::Live, &plan).await.unwrap();
    let before = store.live(&World::Live).await.unwrap();
    let mut people = store.everyone(&World::Live).await.unwrap();
    people.sort_by(|a, b| a.0.cmp(&b.0));
    plan.operation = operation("another-switch");
    assert_eq!(
        store.switch(&World::Live, &plan).await,
        Err(SwitchError::OtherRelease)
    );
    let after = store.live(&World::Live).await.unwrap();
    assert_ne!(after.last_switch, Some(plan.operation));
    assert_eq!(after, before);
    let mut after_people = store.everyone(&World::Live).await.unwrap();
    after_people.sort_by(|a, b| a.0.cmp(&b.0));
    assert_eq!(after_people, people);
}

#[tokio::test]
async fn a_test_world_has_no_live_database_privilege_or_routing_fallback() {
    let case = Case::new().await;
    let config = case.config(&case.live_db, "vx_test", "forbidden", case.port);
    let denied = tokio_postgres::connect(&config, tokio_postgres::NoTls).await;
    let error = denied
        .err()
        .expect("test-world role must not CONNECT to the live database");
    assert_eq!(
        error.code(),
        Some(&tokio_postgres::error::SqlState::INSUFFICIENT_PRIVILEGE)
    );
    let store = case.adapter("worlds").await;
    let live = Visitor::new("pupil-1");
    let trial = live.clone().in_world(&case.world);
    save(&store, &trial, 1, &hand_in()).await.unwrap();
    assert_only_test_was_written(&case, &store, &trial).await;
    let read = Read::Submissions {
        assignment: Some(row(5)),
        pupil: None,
    };
    assert_eq!(
        store.read(&live.arrive(), &read, live.now).await.unwrap(),
        json!({"items": []})
    );
    assert!(matches!(
        save(&store, &live, 1, &hand_in()).await,
        Ok(Saved::Now(_))
    ));
    store.close_gate(&case.world).await.unwrap();
    store.switch(&case.world, &case.plan()).await.unwrap();
    assert_physical_world_states(&case).await;
    assert_eq!(store.gate(&World::Live).await, Ok(Gate::Open));
    assert_eq!(store.live(&World::Live).await.unwrap().last_switch, None);
    assert_eq!(
        store
            .access(&World::Live, &live.person)
            .await
            .unwrap()
            .unwrap()
            .epoch(),
        epoch(1)
    );
    let nowhere = World::Test(TestWorldId::new("unconfigured").unwrap());
    let unknown = live.in_world(&nowhere);
    assert!(matches!(
        store.read(&unknown.arrive(), &Read::Me, unknown.now).await,
        Err(DataError::Store(_))
    ));
    assert!(matches!(
        save(&store, &unknown, 1, &hand_in()).await,
        Err(DataError::Store(_))
    ));
    assert!(store.live(&nowhere).await.is_err());
    assert!(store.access(&nowhere, &person("pupil-1")).await.is_err());
}

async fn assert_only_test_was_written(case: &Case, store: &Postgres, who: &Visitor) {
    let live = case.raw("physical-live").await;
    let test = case.test_raw("physical-test").await;
    for (client, expected) in [(&live, 0_i64), (&test, 1)] {
        let row = client
            .query_one(
                "SELECT
            (SELECT count(*) FROM submissions WHERE pupil='pupil-1' AND assignment=5),
            (SELECT count(*) FROM applied_requests)",
                &[],
            )
            .await
            .unwrap();
        assert_eq!(
            (row.get::<_, i64>(0), row.get::<_, i64>(1)),
            (expected, expected)
        );
    }
    live.batch_execute(
        "INSERT INTO messages (\"from\",\"to\",about_pupil,text,sent_at)
        VALUES ('teacher-1','pupil-1','pupil-1','live-only-marker','2026-12-23T12:00:00Z')",
    )
    .await
    .unwrap();
    let messages = store
        .read(
            &who.arrive(),
            &Read::Messages { about_pupil: None },
            who.now,
        )
        .await
        .unwrap();
    assert_eq!(
        messages["items"].as_array().unwrap().len(),
        1,
        "test sees its seeded message, not live-only content or an empty success"
    );
    assert!(
        messages["items"]
            .as_array()
            .unwrap()
            .iter()
            .all(|m| m["text"] != "live-only-marker")
    );
}

async fn assert_physical_world_states(case: &Case) {
    let live = case.raw("physical-live").await;
    let test = case.test_raw("physical-test").await;
    for (client, open, release, epoch) in [
        (&live, true, "release-1", 1_i64),
        (&test, false, "release-2", 2),
    ] {
        let row = client.query_one("SELECT gate.open, release.release, access.epoch FROM gate CROSS JOIN release CROSS JOIN access WHERE person='pupil-1'", &[]).await.unwrap();
        assert_eq!(
            (
                row.get::<_, bool>(0),
                row.get::<_, String>(1),
                row.get::<_, i64>(2)
            ),
            (open, release.to_owned(), epoch)
        );
    }
}

async fn ticks(store: &Postgres, who: &Visitor) -> [Value; 2] {
    let mut found = Vec::new();
    for key in ["tick-1", "tick-2"] {
        let read = Read::Extra(extra("family-steps", key));
        found.push(store.read(&who.arrive(), &read, who.now).await.unwrap());
    }
    found.try_into().unwrap()
}

async fn start_tick_trial() -> (Case, Arc<Postgres>, Visitor, Visitor) {
    let case = Case::new().await;
    let store = case.adapter("ticks").await;
    let ana = person("pupil-1");
    store
        .change_access(
            &World::Live,
            &ana,
            &AccessChange::MoveTo(wish("steps")),
            school_time(),
        )
        .await
        .unwrap();
    let current = Visitor::new("pupil-1").on("steps", "family-steps", epoch(2));
    save(
        &store,
        &current,
        1,
        &put("family-steps", "tick-1", json!(true)),
    )
    .await
    .unwrap();
    let change = AccessChange::StartTrial {
        version: version("steps-rebuilt"),
        until: school_time().plus(3600),
    };
    store
        .change_access(&World::Live, &ana, &change, school_time())
        .await
        .unwrap();
    let trial = current
        .clone()
        .on("steps-rebuilt", "family-steps", epoch(3))
        .sends("trial");
    (case, store, current, trial)
}

async fn trial_ticks(accept: bool) {
    let (case, store, current, trial) = start_tick_trial().await;
    let ana = person("pupil-1");
    let present = json!({"found": true, "value": true});
    let absent = json!({"found": false});
    assert_eq!(
        ticks(&store, &trial).await,
        [present.clone(), absent.clone()]
    );
    save(
        &store,
        &trial,
        1,
        &Write::DeleteExtra(extra("family-steps", "tick-1")),
    )
    .await
    .unwrap();
    save(
        &store,
        &trial,
        2,
        &put("family-steps", "tick-2", json!(true)),
    )
    .await
    .unwrap();
    assert_eq!(
        ticks(&store, &trial).await,
        [absent.clone(), present.clone()]
    );
    assert_eq!(
        ticks(&store, &current).await,
        [present.clone(), absent.clone()]
    );
    let sql = case.raw("trial-storage").await;
    assert_eq!(
        sql.query_one(
            "SELECT count(*) FROM trial_extras WHERE person='pupil-1'",
            &[]
        )
        .await
        .unwrap()
        .get::<_, i64>(0),
        2,
        "the trial has both a tombstone and a new record before it ends"
    );
    let change = if accept {
        AccessChange::Accept {
            epoch: epoch(3),
            copy_records: None,
        }
    } else {
        AccessChange::EndTrial { epoch: epoch(3) }
    };
    store
        .change_access(&World::Live, &ana, &change, school_time())
        .await
        .unwrap();
    assert_eq!(
        sql.query_one(
            "SELECT count(*) FROM trial_extras WHERE person='pupil-1'",
            &[]
        )
        .await
        .unwrap()
        .get::<_, i64>(0),
        0,
        "ending the trial must physically remove its records and tombstones"
    );
    let (active, expected) = if accept {
        (
            trial.clone().on("steps-rebuilt", "family-steps", epoch(4)),
            [absent, present],
        )
    } else {
        (current, [present, absent])
    };
    assert_eq!(ticks(&store, &active).await, expected);
    assert_eq!(
        store.read(&trial.arrive(), &Read::Me, trial.now).await,
        Err(DataError::Refused(Refusal::NotCurrent))
    );
    assert_accepted_ticks(&store, expected).await;
}

async fn assert_accepted_ticks(store: &Postgres, expected: [Value; 2]) {
    for (key, expected) in ["tick-1", "tick-2"].into_iter().zip(expected) {
        assert_eq!(
            store
                .record(
                    &World::Live,
                    &person("pupil-1"),
                    &extra("family-steps", key)
                )
                .await
                .unwrap(),
            expected.get("value").cloned()
        );
    }
}

#[tokio::test]
async fn declining_the_trial_preserves_only_tick_1() {
    trial_ticks(false).await;
}

#[tokio::test]
async fn accepting_the_trial_atomically_leaves_only_tick_2() {
    trial_ticks(true).await;
}

#[tokio::test]
async fn concurrent_new_extra_keys_cannot_exceed_the_quota() {
    let case = Case::new().await;
    let store = case.adapter("quota-setup").await;
    store
        .change_access(
            &World::Live,
            &person("pupil-3"),
            &AccessChange::MoveTo(wish("steps")),
            school_time(),
        )
        .await
        .unwrap();
    let sql = case.raw("quota-holder").await;
    sql.batch_execute("INSERT INTO extras SELECT 'family-steps', 'pupil-3', 'seed-' || n, 'true'::jsonb FROM generate_series(1,999) n").await.unwrap();
    pause_in(&sql, "extras", 91003, false).await;
    // Blocking both keys would serialize the saves even if the quota lock were removed.
    sql.batch_execute(
        "DROP TRIGGER vx_pause ON extras;
        CREATE TRIGGER vx_pause BEFORE INSERT ON extras
        FOR EACH ROW WHEN (NEW.key = 'first') EXECUTE FUNCTION vx_pause()",
    )
    .await
    .unwrap();
    let holder = hold(&sql, 91003).await;
    let first = case.adapter("quota-first").await;
    let second = case.adapter("quota-second").await;
    let write = |store: Arc<Postgres>, key: &'static str| {
        tokio::spawn(async move {
            let who = Visitor::new("pupil-3")
                .on("steps", "family-steps", epoch(2))
                .sends(key);
            save(&store, &who, 1, &put("family-steps", key, json!(true))).await
        })
    };
    let mut first = write(first, "first");
    let (writer, blockers) = waiting(&sql, "quota-first", &mut first).await;
    assert!(blockers.contains(&holder));
    let mut second = write(second, "second");
    assert!(
        waiting(&sql, "quota-second", &mut second)
            .await
            .1
            .contains(&writer),
        "quota check and mutation need the same serialization boundary"
    );
    release(&sql, 91003).await;
    assert!(matches!(first.await.unwrap(), Ok(Saved::Now(_))));
    assert_eq!(
        second.await.unwrap(),
        Err(DataError::Refused(Refusal::AppRule))
    );
    assert_eq!(
        sql.query_one(
            "SELECT count(*) FROM extras WHERE person='pupil-3' AND family='family-steps'",
            &[]
        )
        .await
        .unwrap()
        .get::<_, i64>(0),
        1000
    );
}

#[tokio::test]
async fn repeats_keep_the_first_answer_for_the_full_retention_period() {
    let case = Case::new().await;
    let store = case.adapter("retention").await;
    let who = Visitor::new("pupil-1");
    let Saved::Now(answer) = save(&store, &who, 1, &hand_in()).await.unwrap() else {
        panic!("first save must succeed")
    };
    let later = who.at(school_time().plus(86_399));
    assert_eq!(
        save(&store, &later, 1, &hand_in()).await,
        Ok(Saved::Before(answer))
    );
}

#[tokio::test]
async fn assignment_deadlines_follow_repeat_checks_and_late_submissions_are_allowed() {
    let case = Case::new().await;
    let store = case.adapter("deadline").await;
    let teacher = Visitor::new("teacher-1");
    let task = Write::CreateAssignment(NewAssignment {
        class: ClassId::new("class-7a").unwrap(),
        title: Text::new("Short task").unwrap(),
        instructions: Text::new("Write a sentence").unwrap(),
        deadline: TextTime(teacher.now.plus(1)),
    });
    let Saved::Now(answer) = save(&store, &teacher, 1, &task).await.unwrap() else {
        panic!("future deadline must be accepted")
    };
    let later = teacher.at(school_time().plus(2));
    assert_eq!(
        save(&store, &later, 1, &task).await,
        Ok(Saved::Before(answer))
    );
    assert_eq!(
        save(&store, &later.sends("new form"), 1, &task).await,
        Err(DataError::Refused(Refusal::AppRule))
    );
    case.raw("past-deadline")
        .await
        .batch_execute("UPDATE assignments SET deadline='2026-12-22T12:00:00Z' WHERE id=5")
        .await
        .unwrap();
    assert!(matches!(
        save(&store, &Visitor::new("pupil-1"), 1, &hand_in()).await,
        Ok(Saved::Now(_))
    ));
}

/// 1,001 more of them. The highest number has the oldest time, so the two orders differ.
async fn long_list(kind: &str) -> Result<Vec<i64>, DataError> {
    let case = Case::new().await;
    let store = case.adapter("list-limit").await;
    let sql = case.raw("large-fixture").await;
    let time = "to_char(timestamp '2026-12-23 12:00:00' - n * interval '1 second', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')";
    let assignments = format!(
        "INSERT INTO assignments (id,class,title,instructions,deadline,created_by,created_at)
         SELECT 100+n,'class-7a','Task','Work','2026-12-24T16:00:00Z','teacher-1',{time}
         FROM generate_series(1,1001) n;"
    );
    let (statement, read) = match kind {
        "assignments" => (assignments, Read::Assignments { class: None }),
        "submissions" => (
            assignments
                + "INSERT INTO submissions (assignment,pupil,work,submitted_at)
                   SELECT 100+n,'pupil-1','Work','2026-12-23T12:00:00Z' FROM generate_series(1,1001) n",
            Read::Submissions {
                assignment: None,
                pupil: None,
            },
        ),
        "messages" => (
            format!(
                "INSERT INTO messages (id,\"from\",\"to\",about_pupil,text,sent_at)
                 SELECT 100+n,'pupil-1','teacher-1','pupil-1','Hello',{time}
                 FROM generate_series(1,1001) n"
            ),
            Read::Messages { about_pupil: None },
        ),
        _ => panic!("unknown test case"),
    };
    sql.batch_execute(&statement).await.unwrap();
    let who = Visitor::new("pupil-1");
    let list = store.read(&who.arrive(), &read, who.now).await?;
    let items = list["items"].as_array().unwrap().iter();
    Ok(items.map(|item| item["id"].as_i64().unwrap()).collect())
}

/// Those of the seed are older. All the new ones are due at the same moment.
#[tokio::test]
async fn assignments_over_1000_give_the_newest() {
    let expected: Vec<i64> = (101..=1100).collect();
    assert_eq!(long_list("assignments").await, Ok(expected));
}
#[tokio::test]
async fn submissions_over_1000_are_refused() {
    let refused = Err(DataError::Refused(Refusal::AppRule));
    assert_eq!(long_list("submissions").await, refused, "never cut");
}
#[tokio::test]
async fn messages_over_1000_give_the_newest() {
    let expected: Vec<i64> = (101..=1100).rev().collect();
    assert_eq!(long_list("messages").await, Ok(expected));
}

#[tokio::test]
async fn a_changed_operation_under_a_repeat_key_never_changes_data() {
    let case = Case::new().await;
    let store = case.adapter("changed-operation").await;
    let who = Visitor::new("pupil-1");
    save(&store, &who, 1, &hand_in()).await.unwrap();
    let message = Write::CreateMessage(NewMessage {
        to: person("teacher-1"),
        about_pupil: who.person.clone(),
        text: Text::new("Changed operation").unwrap(),
    });
    assert_eq!(
        save(&store, &who, 1, &message).await,
        Err(DataError::OtherContent)
    );
    let count = case
        .raw("inspect")
        .await
        .query_one("SELECT count(*) FROM messages", &[])
        .await
        .unwrap();
    assert_eq!(count.get::<_, i64>(0), 6);
}

#[tokio::test]
async fn fingerprint_and_stored_answer_match_the_save_contract() {
    let case = Case::new().await;
    let store = case.adapter("canonical").await;
    let change = AccessChange::MoveTo(wish("steps"));
    store
        .change_access(&World::Live, &person("pupil-1"), &change, school_time())
        .await
        .unwrap();
    let who = Visitor::new("pupil-1").on("steps", "family-steps", epoch(2));
    let value = json!({"é": "line\n", "a": [1, true, null]});
    let write = put("family-steps", "canonical", value.clone());
    assert_eq!(
        save(&store, &who, 1, &write).await,
        Ok(Saved::Now(json!({"value": value})))
    );
    let saved = case
        .raw("inspect")
        .await
        .query_one(
            "SELECT fingerprint, status, answer, saved_at FROM applied_requests",
            &[],
        )
        .await
        .unwrap();
    // Fixed interoperability vector for contracts/save's canonical object (README documents it).
    assert_eq!(
        saved.get::<_, String>(0),
        "6e2a3a9b7137ffc93bc9f8dc3018c21125347d81d89175d013e9c382744b34ba"
    );
    assert_eq!(saved.get::<_, i32>(1), 200);
    assert_eq!(saved.get::<_, Value>(2), json!({"value": value}));
    assert_eq!(saved.get::<_, i64>(3), 1_798_027_200);
}

/// They are names of real people, and an error goes into the log. A shorter list would hide somebody.
#[tokio::test]
async fn an_error_about_the_people_of_a_school_names_nobody() {
    let case = Case::new().await;
    let store = case.adapter("names").await;
    assert_eq!(store.names(&case.world).await.unwrap().len(), 10);
    let sql = case.test_raw("damage").await;
    for (change, what) in [
        (
            "INSERT INTO people VALUES ('No ID!', 'Zoe Quill', 'pupil', 'zoe@example.test')",
            "a person who can't be read",
        ),
        ("DELETE FROM people", "a school with nobody in it"),
    ] {
        sql.batch_execute(change).await.unwrap();
        let ended = store.names(&case.world).await;
        assert!(
            matches!(ended, Err(StoreError::Damaged { .. })),
            "{what} is damage"
        );
        let said = format!("{ended:?}");
        for private in ["Zoe", "Quill", "No ID", "example.test"] {
            assert!(!said.contains(private), "{what}: {said}");
        }
    }
}

/// The answers to saves stay for a day, and as long as a page may still save that was sent in its last second.
/// After that the person's own next saves take them away, a few each time.
#[tokio::test]
async fn a_save_takes_some_old_answers_of_the_same_person_away() {
    let case = Case::new().await;
    let store = case.adapter("forget").await;
    let sql = case.raw("inspect").await;
    let now = i64::try_from(school_time().seconds()).unwrap();
    let old = now - 24 * 60 * 60 - 60;
    for (who, form, count, saved_at) in [
        ("pupil-1", "old", 45, old - 1),
        ("pupil-1", "young", 30, old),
        ("pupil-2", "old", 5, old - 1),
    ] {
        sql.execute(
            "INSERT INTO applied_requests SELECT $1, $2, n, 'x', 200, '1', $4
             FROM generate_series(1, $3::integer) n",
            &[&who, &form, &count, &saved_at],
        )
        .await
        .unwrap();
    }
    let left = async || {
        let rows = sql.query(
            "SELECT person || ' ' || action, count(*) FROM applied_requests
             WHERE action IN ('old', 'young') GROUP BY 1 ORDER BY 1",
            &[],
        );
        let rows = rows.await.unwrap();
        let rows = rows.iter().map(|row| (row.get(0), row.get(1)));
        rows.collect::<Vec<(String, i64)>>()
    };
    let pupil = Visitor::new("pupil-1").sends("a new form");
    let write = Write::CreateMessage(NewMessage {
        to: person("teacher-1"),
        about_pupil: person("pupil-1"),
        text: Text::new("Hello").unwrap(),
    });
    for (number, old_left) in [(1, 25), (2, 5), (3, 0), (4, 0)] {
        let saved = save(&store, &pupil, number, &write).await;
        assert!(matches!(saved, Ok(Saved::Now(_))), "{saved:?}");
        let mut all = vec![
            ("pupil-1 old".to_owned(), old_left),
            ("pupil-1 young".to_owned(), 30),
            ("pupil-2 old".to_owned(), 5),
        ];
        all.retain(|(_, count)| *count > 0);
        assert_eq!(left().await, all, "after save {number}");
    }
    // Its own answer is new, so a repeat still gets it.
    let again = save(&store, &pupil, 1, &write).await;
    assert!(matches!(again, Ok(Saved::Before(_))), "{again:?}");
}
