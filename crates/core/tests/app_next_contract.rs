//! The next contract of an app package (spec 10): which one follows another, and what a request of the older one becomes
//! on the newer tables and back. Each refused case breaks one rule of a contract that follows.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::wildcard_enum_match_arm
)]

use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::sync::Arc;
use yours_core::app::{AppRead, AppWrite, Contract, Contracts, Data};
use yours_core::formats::release::{ContractName, OperationName};
use yours_testkit::club;

fn name(text: &str) -> OperationName {
    OperationName::new(text).unwrap()
}

fn asked(number: u8) -> ContractName {
    ContractName::new(format!("club-v{number}")).unwrap()
}

/// Contract 2 of the club with these changes. `Null` removes what is there.
fn next(changes: &[(&str, Value)]) -> Contract {
    let mut contract: Value = serde_json::from_str(club::CONTRACT_2).unwrap();
    for (place, value) in changes {
        let (parent, key) = place.rsplit_once('/').unwrap();
        let parent = contract
            .pointer_mut(parent)
            .unwrap_or_else(|| panic!("{place}"));
        match parent {
            Value::Object(fields) if value.is_null() => drop(fields.remove(key).unwrap()),
            Value::Object(fields) => drop(fields.insert(key.to_owned(), value.clone())),
            _ => panic!("{place}"),
        }
    }
    Contract::read(&contract.to_string()).unwrap_or_else(|error| panic!("{changes:?}: {error}"))
}

/// It is a contract that would be fine alone.
fn does_not_follow(changes: &[(&str, Value)], words: &str) {
    let first = Contracts::from(Arc::new(club::contract()));
    let error = first.and_then(Arc::new(next(changes))).expect_err(words);
    assert!(
        error.to_string().contains(words),
        "{words:?} is not in: {error}"
    );
}

#[test]
fn contract_2_of_the_club_follows_contract_1_and_not_the_other_way() {
    let both = club::contracts();
    assert_eq!(both.all().count(), 2);
    assert_eq!(both.newest().name(), "club-v2");
    let back = Contracts::from(Arc::new(club::contract_2()));
    let error = back.and_then(Arc::new(club::contract())).unwrap_err();
    assert!(error.to_string().contains("number"), "{error}");
}

#[test]
fn nothing_that_an_old_version_asks_for_is_gone() {
    does_not_follow(&[("/app", json!("other"))], "another app");
    let without_the_diary = [
        ("/reads/diary.list", Value::Null),
        ("/writes/diary.create", Value::Null),
        ("/writes/diary.change", Value::Null),
        ("/tables/diary", Value::Null),
    ];
    does_not_follow(&without_the_diary, "diary: this table is gone");
    does_not_follow(
        &[("/reads/diary.list", Value::Null)],
        "diary.list: this read is gone",
    );
    does_not_follow(
        &[("/writes/diary.create", Value::Null)],
        "diary.create: this save is gone",
    );
    let show = (
        "/reads/reports.list/show",
        json!(["club", "game", "text", "made_at"]),
    );
    does_not_follow(&[show], "reports.list: it shows less");
    does_not_follow(
        &[("/reads/members.list/with", json!({"club": ["title"]}))],
        "members.list: it shows less",
    );
    does_not_follow(
        &[("/reads/reports.list/filters", json!([]))],
        "a filter is gone",
    );
    does_not_follow(&[("/me/group", json!([]))], "me: it shows less");
    does_not_follow(
        &[("/reads/games.list/too_long", json!("newest"))],
        "it can be cut now",
    );
    let from_log = json!({"from": "log", "show": ["who", "at"], "who": {"person": ["who"]},
        "order": ["id"], "too_long": "newest"});
    does_not_follow(&[("/reads/diary.list", from_log)], "about another table");
}

#[test]
fn a_field_keeps_its_type_and_its_row() {
    let title = "/tables/games/fields/title";
    let longer = json!({"type": "text", "min": 1, "max": 300});
    does_not_follow(&[(title, longer)], "games.title: it has another type");
    // Without `was`, nobody knows that it is the same field.
    let judge = json!({"type": "ref", "to": "people", "optional": true});
    does_not_follow(
        &[("/tables/games/fields/judge", judge)],
        "games.referee: this field is gone",
    );
    let wrong = json!({"type": "ref", "to": "people", "optional": true, "was": "umpire"});
    does_not_follow(
        &[("/tables/games/fields/judge", wrong)],
        "`was` names no field from before",
    );
    let must_be_there = json!({"type": "whole", "min": 0, "max": 9});
    let set = json!({"state": {"is": "planned"}, "cup": {"is": null}, "made_by": "person", "made_at": "now", "rounds": {"is": 1}});
    let changes = [
        ("/tables/games/fields/rounds", must_be_there),
        ("/writes/games.create/set", set),
    ];
    does_not_follow(&changes, "games.rounds: a new field is not optional");
    let new_table = json!({"type": "text", "min": 1, "max": 80, "was": "label"});
    does_not_follow(
        &[("/tables/cups/fields/name", new_table)],
        "cups: a field of a new table had no name before",
    );
    // Some rows that are there could break it.
    let once = json!([["club", "game"]]);
    does_not_follow(
        &[("/tables/reports/unique", once)],
        "`unique` is not as before",
    );
}

/// The old name would lead to two fields, and a version would read and write the wrong one.
#[test]
fn a_name_from_before_has_no_other_meaning() {
    let optional = |was: &str| json!({"type": "ref", "to": "people", "optional": true, "was": was});
    let words = "a name from before has another meaning";
    let changes = [
        ("/tables/reports/fields/seen_by", optional("witness")),
        (
            "/reads/reports.list/show",
            json!([
                "club", "game", "text", "witness", "seen_by", "made_by", "made_at"
            ]),
        ),
        (
            "/writes/reports.create/input",
            json!(["game", "text", "witness", "seen_by"]),
        ),
    ];
    does_not_follow(&changes, words);
}

#[test]
fn a_save_does_the_same_as_before() {
    let input = json!(["club", "title", "day", "judge", "is_open", "note"]);
    let set = json!({"state": {"is": "planned"}, "cup": {"is": null}, "made_by": "person", "made_at": "now", "seats": {"is": 1}});
    let changes = [
        ("/writes/games.create/input", input),
        ("/writes/games.create/set", set),
    ];
    does_not_follow(&changes, "a field of `input` is gone");
    let no_saw = json!({"update": "games", "input": ["judge"], "who": {"group": "row.club", "roles": ["head"]}, "set": {}});
    does_not_follow(
        &[("/writes/games.referee", no_saw)],
        "it does something else",
    );
    // What the program chose before, an old version would leave empty.
    let input = json!([
        "club", "title", "day", "judge", "seats", "is_open", "note", "state"
    ]);
    let set = json!({"cup": {"is": null}, "made_by": "person", "made_at": "now"});
    let changes = [
        ("/writes/games.create/input", input),
        ("/writes/games.create/set", set),
    ];
    does_not_follow(&changes, "an old version doesn't say what `input` has now");
    // It would write "nothing" over what somebody wrote with the new version.
    let input = json!(["judge", "note"]);
    does_not_follow(
        &[("/writes/games.referee/input", input)],
        "an old version would empty the new field",
    );
}

/// Which words there are for a role is part of its type.
#[test]
fn the_roles_are_as_before() {
    let more =
        json!({"type": "one_of", "values": ["head", "player", "fan", "guest"], "was": "role"});
    does_not_follow(
        &[("/tables/memberships/fields/rank", more)],
        "memberships.rank: it has another type",
    );
}

/// Who is in which group would come from other rows, and an old version's people would have lost their roles.
#[test]
fn the_table_with_the_roles_stays() {
    let seats = json!({"id": "number", "unique": [["club", "who"]], "fields": {
        "club": {"type": "ref", "to": "clubs"},
        "who": {"type": "ref", "to": "people"},
        "rank": {"type": "one_of", "values": ["head", "player", "fan"]}
    }});
    let changes = [("/tables/seats", seats), ("/scope/table", json!("seats"))];
    does_not_follow(&changes, "scope: it is not as before");
}

fn object(value: Value) -> serde_json::Map<String, Value> {
    match value {
        Value::Object(fields) => fields,
        _ => panic!("no object"),
    }
}

#[test]
fn a_request_of_contract_1_gets_the_new_names_and_its_answer_the_old_ones() {
    let (both, one, two) = (club::contracts(), club::contract(), club::contract_2());
    let way = both.way(&asked(1), 1).unwrap();
    let filters = BTreeMap::from([("referee", "bo"), ("club", "north")]);
    let read = one.ask_read(name("games.list"), &filters).unwrap();
    let filters = BTreeMap::from([("judge", "bo"), ("club", "north")]);
    assert_eq!(
        way.read(&read),
        two.ask_read(name("games.list"), &filters).ok()
    );
    let of_2 = json!({"items": [{"id": 1, "club": "north", "title": "T", "state": "planned", "day": null,
        "judge": {"id": "bo", "name": "Bo Lind"}, "seats": 1, "is_open": true, "note": "new", "made_by": "ada", "made_at": "x"}]});
    let of_1 = json!({"items": [{"id": 1, "club": "north", "title": "T", "state": "planned", "day": null,
        "referee": {"id": "bo", "name": "Bo Lind"}, "seats": 1, "is_open": true, "made_by": "ada", "made_at": "x"}]});
    assert_eq!(way.read_answer(&read, of_2), of_1);

    let body = json!({"club": "north", "title": "T", "day": null, "referee": "bo", "seats": 1, "is_open": true});
    let write = one.ask_write(name("games.create"), object(body)).unwrap();
    let body = json!({"club": "north", "title": "T", "day": null, "judge": "bo", "seats": 1, "is_open": true, "note": null});
    assert_eq!(
        way.write(&write),
        two.ask_write(name("games.create"), object(body)).ok()
    );
    let of_2 = json!({"id": 9, "judge": "bo", "note": null, "cup": null, "title": "T", "club": "north",
        "state": "planned", "day": null, "seats": 1, "is_open": true, "made_by": "ada", "made_at": "x"});
    let of_1 = json!({"id": 9, "referee": "bo", "title": "T", "club": "north",
        "state": "planned", "day": null, "seats": 1, "is_open": true, "made_by": "ada", "made_at": "x"});
    assert_eq!(way.saved_answer(&write, of_2), of_1);
    // The record of repeated saves goes by what was sent.
    assert_eq!(way.content(&write), write.content(&one));

    let body = json!({"id": 1, "from": "ada", "referee": "bo"});
    let write = one.ask_write(name("games.referee"), object(body)).unwrap();
    let body = json!({"id": 1, "from": "ada", "judge": "bo"});
    assert_eq!(
        way.write(&write),
        two.ask_write(name("games.referee"), object(body)).ok()
    );
}

/// Contract 2 shows more of the club, and more of the person's groups.
#[test]
fn an_old_version_gets_exactly_what_it_knows() {
    let (both, one) = (club::contracts(), club::contract());
    let way = both.way(&asked(1), 1).unwrap();
    let read = one
        .ask_read(name("members.list"), &BTreeMap::new())
        .unwrap();
    let of_2 = json!({"items": [{"id": 1, "club": {"id": "north", "title": "North Club"},
        "who": {"id": "ada", "name": "Ada O'Vale"}, "rank": "head"}]});
    let of_1 = json!({"items": [{"id": 1, "club": "north",
        "who": {"id": "ada", "name": "Ada O'Vale"}, "role": "head"}]});
    assert_eq!(way.read_answer(&read, of_2), of_1);
    let me = json!({"person": {"id": "ada", "name": "Ada O'Vale"}, "now": "x",
        "groups": [{"id": "north", "title": "North Club", "role": "head"}]});
    let before = json!({"person": {"id": "ada", "name": "Ada O'Vale"}, "now": "x",
        "groups": [{"id": "north", "name": "North Club", "role": "head"}]});
    assert_eq!(way.read_answer(&AppRead::Me, me), before);
}

#[test]
fn each_contract_is_served_from_its_own_tables_as_it_is_and_never_from_older_ones() {
    let both = club::contracts();
    assert!(both.way(&asked(2), 0).is_none());
    assert!(both.way(&asked(3), 1).is_none());
    let (one, two) = (club::contract(), club::contract_2());
    for (number, tables, contract) in [(1, 0, &one), (2, 1, &two)] {
        let way = both.way(&asked(number), tables).unwrap();
        let read = contract
            .ask_read(name("games.list"), &BTreeMap::from([("club", "north")]))
            .unwrap();
        assert_eq!(way.read(&read), Some(read.clone()));
        let answer = json!({"items": [{"id": 1, "anything": true}]});
        assert_eq!(way.read_answer(&read, answer.clone()), answer);
    }
    // An operation of the later one, asked in the words of the first.
    let new = two.ask_read(name("cups.list"), &BTreeMap::new()).unwrap();
    assert_eq!(both.way(&asked(1), 1).unwrap().read(&new), None);
    let new = two.ask_write(name("cups.create"), object(json!({"name": "Cup"})));
    assert_eq!(both.way(&asked(1), 1).unwrap().write(&new.unwrap()), None);
    assert_eq!(both.place(&two.hash()), Some(1));
    assert_eq!(both.place(&yours_core::ids::Hash::of(b"other")), None);
}

/// A third contract takes one of the names further, and the first one still gets its own.
#[test]
fn names_go_through_every_contract_between() {
    let text = club::CONTRACT_2
        .replace(r#""contract": 2"#, r#""contract": 3"#)
        .replace(r#""was": "name""#, r#""was": "title""#)
        .replace(
            r#""title": {"type": "text", "min": 1, "max": 80"#,
            r#""called": {"type": "text", "min": 1, "max": 80"#,
        )
        .replace(r#""group": ["title"]"#, r#""group": ["called"]"#)
        .replace(r#""club": ["title"]"#, r#""club": ["called"]"#)
        .replace(r#", "was": "role""#, "")
        .replace(r#", "was": "referee""#, "");
    let third = Contract::read(&text).unwrap();
    let all = club::contracts().and_then(Arc::new(third)).unwrap();
    let me = json!({"person": {"id": "ada", "name": "Ada"}, "now": "x",
        "groups": [{"id": "north", "called": "North Club", "role": "head"}]});
    let named = |number, tables| {
        let way = all.way(&asked(number), tables).unwrap();
        way.read_answer(&AppRead::Me, me.clone())["groups"][0].clone()
    };
    assert_eq!(
        named(1, 2),
        json!({"id": "north", "name": "North Club", "role": "head"})
    );
    assert_eq!(
        named(2, 2),
        json!({"id": "north", "title": "North Club", "role": "head"})
    );
    let write = club::contract();
    let body = json!({"club": "north", "title": "T", "day": null, "referee": "bo", "seats": 1, "is_open": true});
    let write = write.ask_write(name("games.create"), object(body)).unwrap();
    let Some(AppWrite::Change(write)) = all.way(&asked(1), 2).unwrap().write(&write) else {
        panic!("it is a save of the app")
    };
    assert_eq!(write.values()["judge"], "bo");
}

#[test]
fn the_data_of_the_package_fit_the_next_contract_after_the_step() {
    let both = club::contracts();
    let step = both.steps().next().unwrap();
    let data = step.data(&club::data());
    assert_eq!(data.rows("games")[0]["judge"], "bo");
    assert_eq!(data.rows("games")[0]["note"], Value::Null);
    assert_eq!(data.rows("games")[0].get("referee"), None);
    assert!(data.rows("cups").is_empty());
    let again = Data::read(&data.text(), &club::contract_2());
    assert_eq!(again, Ok(data));
}

#[test]
fn the_comparison_of_an_update_hears_of_every_name_that_changed() {
    let both = club::contracts();
    let [first, second] = [both.first().number, both.newest().number];
    assert_eq!(both.renames_to(first), Ok(vec![]));
    let renames = both.renames_to(second).unwrap().into_iter().map(|line| {
        assert_eq!(
            (&line.from_contract, &line.to_contract),
            (&asked(1), &asked(2))
        );
        let changed = json!([line.kind, line.renamed_fields, line.new_fields]);
        (line.from.to_string(), changed)
    });
    let renames: BTreeMap<String, Value> = renames.collect();
    let judge = json!({"referee": "judge"});
    let expected = BTreeMap::from([
        ("games.list".to_owned(), json!(["read", judge, {}])),
        (
            "games.create".to_owned(),
            json!(["write", judge, {"note": null}]),
        ),
        ("games.referee".to_owned(), json!(["write", judge, {}])),
        (
            "members.role".to_owned(),
            json!(["write", {"role": "rank"}, {}]),
        ),
    ]);
    assert_eq!(renames, expected);
}

/// Only one of them would get the values, and the store would make no column for the other one.
#[test]
fn two_fields_cannot_have_one_name_from_before() {
    let twin = json!({"type": "ref", "to": "people", "optional": true, "was": "referee"});
    let set = json!({"state": {"is": "planned"}, "cup": {"is": null}, "umpire": {"is": null}, "made_by": "person", "made_at": "now"});
    let next = Arc::new(next(&[
        ("/tables/games/fields/umpire", twin),
        ("/writes/games.create/set", set),
    ]));
    let refused = Contracts::from(Arc::new(club::contract())).and_then(next);
    let why = refused.err().unwrap().to_string();
    assert!(why.contains("another field has the same `was`"), "{why}");
}
