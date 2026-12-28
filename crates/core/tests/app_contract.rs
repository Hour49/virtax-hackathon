//! Which contracts of an app package are refused at the start (spec 10). Each case breaks one rule of a contract that is
//! fine, and looks for the words of this rule: another rule that says no would hide that it is gone.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::wildcard_enum_match_arm
)]

use serde_json::{Value, json};
use yours_core::access::Role;
use yours_core::app::{Contract, Data};
use yours_testkit::club;

/// The value there instead of the one that is there. `Null` at a key removes the key.
fn with(changes: &[(&str, Value)]) -> String {
    let mut contract = club::contract_json();
    for (place, value) in changes {
        let (parent, key) = place.rsplit_once('/').unwrap();
        let parent = contract
            .pointer_mut(parent)
            .unwrap_or_else(|| panic!("{place}"));
        match parent {
            Value::Object(fields) if value.is_null() => drop(fields.remove(key).unwrap()),
            Value::Object(fields) => drop(fields.insert(key.to_owned(), value.clone())),
            Value::Array(items) => items[key.parse::<usize>().unwrap()] = value.clone(),
            _ => panic!("{place}"),
        }
    }
    contract.to_string()
}

fn refused(changes: &[(&str, Value)], words: &str) {
    let error = Contract::read(&with(changes)).expect_err(words).to_string();
    assert!(error.contains(words), "{words:?} is not in: {error}");
}

#[test]
fn the_club_is_fine_and_so_is_its_data() {
    assert_eq!(club::contract().name(), "club-v1");
    assert_eq!(club::data().people().count(), 6);
    assert!(Contract::read(&with(&[])).is_ok());
}

#[test]
fn an_operation_without_a_right_is_refused() {
    refused(
        &[("/reads/games.list/who", Value::Null)],
        "missing field `who`",
    );
    refused(
        &[("/writes/games.create/who", Value::Null)],
        "missing field `who`",
    );
    refused(
        &[("/reads/games.list/who", json!([]))],
        "nobody has a right to it",
    );
    refused(
        &[("/writes/games.create/who", json!([]))],
        "nobody has a right to it",
    );
    refused(&[("/reads/games.list/who", json!({}))], "a right has");
    let both = json!({"group": "row.club", "roles": ["head"], "person": ["referee"]});
    refused(&[("/reads/games.list/who", both)], "a right has");
}

#[test]
fn a_field_that_nobody_knows_is_refused_at_every_level() {
    for place in [
        "/x",
        "/scope/x",
        "/me/x",
        "/tables/games/x",
        "/tables/games/fields/title/x",
        "/reads/games.list/x",
        "/reads/games.list/who/x",
        "/writes/games.create/x",
        "/writes/games.create/must/0/x",
        "/writes/games.create/also/x",
    ] {
        refused(&[(place, json!(1))], "unknown field `x`");
    }
}

/// Otherwise the second one would silently take the place of the first.
#[test]
fn a_name_that_stands_there_twice_is_refused() {
    let list = r#""diary.list": {"from": "diary", "show": ["text"], "who": {"person": ["author"]}, "order": ["id"], "too_long": "newest"},"#;
    let twice = club::CONTRACT.replace(r#""reads": {"#, &format!(r#""reads": {{{list}"#));
    let error = Contract::read(&twice).unwrap_err().to_string();
    assert!(error.contains("twice"), "{error}");
}

#[test]
fn a_right_names_a_real_group_and_real_roles() {
    let who = |group: &str, role: &str| json!({"group": group, "roles": [role]});
    let list = "/reads/games.list/who";
    refused(
        &[(list, who("row.title", "head"))],
        "this value is no group",
    );
    refused(&[(list, who("row.nothing", "head"))], "no field nothing");
    refused(
        &[(list, who("row.club", "king"))],
        "a role that nobody can have",
    );
    refused(
        &[(list, json!({"group": "row.club", "roles": []}))],
        "`roles` is empty",
    );
    refused(&[(list, who("input.club", "head"))], "the group in a read");
    refused(&[(list, json!({"person": ["title"]}))], "no person");
    refused(&[(list, json!({"person": []}))], "names no field");
}

#[test]
fn a_new_row_gets_the_group_of_the_right_that_was_checked() {
    let report = "/writes/reports.create";
    // The version names the group itself, and the game can be of another one.
    let changes = [
        (
            "/writes/reports.create/input",
            json!(["club", "game", "text", "witness"]),
        ),
        ("/writes/reports.create/who/group", json!("input.club")),
        ("/writes/reports.create/set/club", Value::Null),
    ];
    refused(&changes, "it hangs on a row that can be of another group");
    // The right is checked for one group, and the row gets another.
    let changes = [
        (
            "/writes/reports.create/input",
            json!(["club", "game", "text", "witness"]),
        ),
        ("/writes/reports.create/set/club", Value::Null),
    ];
    refused(&changes, "another group than the one of the right");
    // Everybody can make rows of their own, but not in a group.
    let own = json!({"person": ["made_by"]});
    refused(
        &[(&format!("{report}/who"), own)],
        "another group than the one of the right",
    );
    let theirs = json!({"person": ["author"]});
    let changes = [
        ("/writes/diary.create/input", json!(["text", "author"])),
        ("/writes/diary.create/set/author", Value::Null),
        ("/writes/diary.create/who", theirs),
    ];
    refused(&changes, "doesn't set to `person`");
}

#[test]
fn an_update_moves_no_row_into_another_group() {
    refused(
        &[("/writes/games.referee/input", json!(["referee", "club"]))],
        "moves a row into another group",
    );
    refused(
        &[("/writes/games.referee/who/group", json!("input.referee"))],
        "the group is one of the row",
    );
    let hangs = [
        (
            "/tables/diary/fields/game",
            json!({"type": "ref", "to": "games"}),
        ),
        ("/writes/diary.create", Value::Null),
        ("/writes/diary.change/input", json!(["text", "game"])),
    ];
    refused(&hangs, "it hangs the row on one");
    let unique = [("/tables/diary/unique", json!([["author", "text"]]))];
    refused(&unique, "it changes a field in `unique`");
}

/// Two of them would make two groups of one row, and only one was checked.
#[test]
fn a_row_has_one_group_at_most() {
    let group = json!({"type": "ref", "to": "clubs", "optional": true});
    let words = "two fields lead to a group";
    refused(&[("/tables/games/fields/guest_club", group.clone())], words);
    // A group is its own, and in no other.
    refused(&[("/tables/clubs/fields/parent", group)], words);
}

/// The same save again would be refused after the first one counted, though its answer may have been lost.
#[test]
fn an_update_cannot_take_away_its_own_right() {
    let words = "it changes the field that gives the right to it";
    let hand_on = json!({"update": "games", "input": ["referee"], "saw": "referee",
        "who": {"person": ["referee"]}, "set": {}});
    refused(&[("/writes/games.hand_on", hand_on)], words);
    let set = json!({"update": "games", "input": ["state"],
        "who": [{"group": "row.club", "roles": ["head"]}, {"person": ["referee", "made_by"]}],
        "set": {"referee": {"is": null}}});
    refused(&[("/writes/games.drop", set)], words);
    // Whoever takes themselves the role, too.
    let role = [("/writes/members.role/must", json!([]))];
    refused(&role, "somebody could change their own role");
}

#[test]
fn nobody_gives_themselves_a_role() {
    let words = "somebody could change their own role";
    let mine = json!({"update": "memberships", "input": ["role"], "who": {"person": ["who"]},
        "must": [{"not_me": "row.who"}], "set": {}});
    refused(&[("/writes/members.mine", mine)], words);
    let other = json!([{"not_me": "row.club"}]);
    refused(
        &[("/writes/members.role/must", other)],
        "`not_me` is no person",
    );
    let set = json!({"update": "memberships", "input": [], "who": {"group": "row.club", "roles": ["fan"]},
        "set": {"role": {"is": "head"}}});
    refused(&[("/writes/members.up", set)], words);
}

/// Otherwise nobody could count them, and there would be no limit for a day.
#[test]
fn the_second_row_says_who_and_when_too() {
    let also = "/writes/games.state/also/set";
    let words = "no field of `also` is set to `person`, or none to `now`";
    refused(&[(&format!("{also}/who"), json!("row.made_by"))], words);
    refused(&[(&format!("{also}/at"), json!("row.made_at"))], words);
}

#[test]
fn every_value_fits_its_field() {
    let set = "/writes/games.create/set";
    refused(
        &[(&format!("{set}/state"), json!({"is": "over"}))],
        "games.state can't take its value",
    );
    refused(
        &[(&format!("{set}/state"), json!("now"))],
        "games.state can't take its value",
    );
    refused(
        &[(&format!("{set}/made_by"), json!("input.referee"))],
        "games.made_by can't take its value",
    );
    refused(
        &[(&format!("{set}/made_by"), json!({"is": "ada"}))],
        "games.made_by can't take its value",
    );
    refused(
        &[(&format!("{set}/made_by"), json!("input.nothing"))],
        "isn't in `input`",
    );
    refused(
        &[(&format!("{set}/made_by"), json!("row.made_by"))],
        "an insert has no `row.` here",
    );
    refused(
        &[(&format!("{set}/state"), Value::Null)],
        "don't have every field",
    );
    refused(
        &[(&format!("{set}/title"), json!({"is": "x"}))],
        "a field gets two values",
    );
    refused(
        &[("/writes/games.create/also/set/state", json!("row.title"))],
        "log.state can't take its value",
    );
    refused(
        &[("/writes/games.create/also/set/state", Value::Null)],
        "`also` doesn't have every field",
    );
}

#[test]
fn an_insert_says_who_and_when() {
    let changes = [(
        "/writes/diary.create/set/made_at",
        json!({"is": "2026-12-23T12:00:00Z"}),
    )];
    refused(&changes, "none to `now`");
}

#[test]
fn a_list_shows_nothing_by_the_way() {
    let list = "/reads/diary.list";
    let changes = [
        (&*format!("{list}/show"), json!(["text"])),
        (&*format!("{list}/order"), json!(["made_at", "id"])),
    ];
    refused(&changes, "`order` has a field that isn't in `show`");
    refused(
        &[(&format!("{list}/filters"), json!(["text"]))],
        "can't be a filter",
    );
    refused(
        &[(&format!("{list}/order"), json!(["made_at"]))],
        "doesn't end with id",
    );
    refused(
        &[(&format!("{list}/newest_rows"), json!(1001))],
        "from 1 to 1,000",
    );
    refused(
        &[("/reads/members.list/with", json!({"role": ["name"]}))],
        "no `ref`",
    );
}

#[test]
fn the_table_of_the_roles_has_each_person_once() {
    refused(
        &[("/tables/memberships/unique", Value::Null)],
        "needs `unique`",
    );
    refused(&[("/scope/group", json!("role"))], "leads to no table");
    refused(
        &[("/scope/person", json!("club"))],
        "doesn't lead to people",
    );
    refused(&[("/scope/role", json!("club"))], "is no `one_of`");
}

#[test]
fn names_can_never_be_more_than_a_name() {
    for name in [
        "Games",
        "ga mes",
        "games\"",
        "games;drop",
        "1games",
        "",
        "gämes",
        &"g".repeat(41),
    ] {
        refused(
            &[(
                &format!("/tables/{name}"),
                json!({"id": "number", "fields": {}}),
            )],
            "name in a contract",
        );
    }
    refused(
        &[("/tables/diary/fields/id", json!({"type": "day"}))],
        "no names of a field",
    );
    refused(
        &[("/tables/diary/fields/from", json!({"type": "day"}))],
        "no names of a field",
    );
    let ours = club::contract_json()["reads"]["diary.list"].clone();
    refused(&[("/reads/me.get", ours.clone())], "there for every app");
    refused(&[("/reads/extras.get", ours)], "there for every app");
}

#[test]
fn a_type_has_its_own_fields_and_no_others() {
    let field = "/tables/diary/fields/text";
    for kind in [
        json!({"type": "text"}),
        json!({"type": "text", "min": 2, "max": 1}),
        json!({"type": "text", "min": 0, "max": 16385}),
        json!({"type": "day", "min": 1}),
        json!({"type": "one_of", "values": []}),
        json!({"type": "one_of", "values": ["a", "a"]}),
        json!({"type": "one_of", "values": ["A b"]}),
        json!({"type": "whole", "min": 0, "max": 9_007_199_254_740_992_i64}),
        json!({"type": "ref"}),
        json!({"type": "json"}),
    ] {
        refused(&[(field, kind)], "field type");
    }
    refused(
        &[(field, json!({"type": "ref", "to": "nothing"}))],
        "there is no table nothing",
    );
}

#[test]
fn data_that_does_not_fit_is_refused() {
    let contract = club::contract();
    let refused = |old: &str, new: &str, words: &str| {
        assert!(club::DATA.contains(old), "{old}");
        let error = Data::read(&club::DATA.replacen(old, new, 1), &contract).expect_err(words);
        assert!(
            error.to_string().contains(words),
            "{words:?} is not in: {error}"
        );
    };
    refused(r#""name": "Bo Lind""#, r#""name": """#, "another type");
    refused(
        r#""name": "Bo Lind""#,
        r#""nom": "Bo Lind""#,
        "name is missing",
    );
    refused(
        r#""name": "Bo Lind""#,
        r#""name": "Bo", "more": 1"#,
        "a field that the contract doesn't have",
    );
    refused(r#""id": "bo""#, r#""id": "ada""#, "there twice");
    refused(
        r#""referee": "bo""#,
        r#""referee": "zed""#,
        "leads to no row",
    );
    refused(
        r#""who": "bo", "role": "player""#,
        r#""who": "ada", "role": "player""#,
        "`unique`",
    );
    refused(
        r#""day": "2026-12-20""#,
        r#""day": "2026-12-32""#,
        "another type",
    );
    refused(r#""log": []"#, r#""other": []"#, "no such table");
    // `with` could show a title of the other group.
    refused(
        r#""club": "north", "game": 1, "text""#,
        r#""club": "south", "game": 1, "text""#,
        "game leads into another group",
    );
}

/// Whoever makes a wish has their role in the ledger, and a wish goes on after a restart.
#[test]
fn a_role_of_a_package_comes_back_from_the_ledger_and_is_never_one_of_the_class_app() {
    let of = |words: &[&str]| Role::of(&words.iter().map(|word| (*word).to_owned()).collect());
    for role in [of(&[]), of(&["teacher"]), of(&["guest", "admin"])] {
        let kept = serde_json::to_value(role).unwrap();
        assert_eq!(serde_json::from_value::<Role>(kept).unwrap(), role);
    }
    // As stored rows of the class app have it.
    assert_eq!(json!(Role::Teacher), json!("teacher"));
    assert_eq!(
        serde_json::from_value::<Role>(json!("teacher")).unwrap(),
        Role::Teacher
    );
    for wrong in [
        json!("admin"),
        json!({ "of": "guest, admin" }),
        json!({ "of": 1 }),
    ] {
        assert!(
            serde_json::from_value::<Role>(wrong.clone()).is_err(),
            "{wrong}"
        );
    }
}
