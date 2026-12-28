//! The suite for the next contract of an app package, on the club (spec 10, "The next contract"): what both contracts
//! show and save after the change of the tables. It uses the setup of `suite::app`, and runs beside it.

use super::app::{Setup, change, in_v1, in_v2, list};
use super::cases;
use crate::build::{Visitor, epoch, extra, person, school_time, step, wish};
use crate::club;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use yours_core::access::{Refusal, Role};
use yours_core::app::{AppRead, AppWrite};
use yours_core::formats::class_app_v1::ExtraValue;
use yours_core::formats::release::{ContractName, Migration, MigrationId, OperationName};
use yours_core::ids::Hash;
use yours_core::ports::live::{AccessChange, DataError, Saved, StoreError};
use yours_core::serves::World;

/// What only a real database shows.
pub const NOT_PROVEN: [&str; 2] = [
    "a read that has begun sees the tables of one contract until its end, and holds the change up",
    "a change that is cut off leaves the old tables whole",
];

/// Runs every case.
pub async fn run(make: impl AsyncFn() -> Setup) {
    cases! { make;
        before_the_change_there_is_only_contract_1
        the_change_loses_nothing
        contract_2_shows_the_same_rows_under_its_names
        what_one_contract_saves_the_other_one_shows
        both_contracts_have_the_rights_of_contract_2
        an_answer_from_before_the_change_is_given_again
        the_same_save_in_two_contracts_is_not_the_same
        small_records_belong_to_both_contracts
        a_new_table_is_there_and_has_its_rules
        only_the_contract_after_this_one_can_come
        another_world_is_not_changed
    }
}

const EVERYBODY: [&str; 6] = ["ada", "bo", "cy", "dee", "eli", "nobody"];
const LISTS: [&str; 5] = [
    "members.list",
    "games.list",
    "reports.list",
    "diary.list",
    "log.list",
];
const REFUSED: DataError = DataError::Refused(Refusal::AppRule);
const NOT_THERE: DataError = DataError::Refused(Refusal::OperationNotAllowed);

fn name(operation: &str) -> OperationName {
    OperationName::new(operation).unwrap()
}

fn list_2(operation: &str, filters: &[(&str, &str)]) -> AppRead {
    let filters: BTreeMap<&str, &str> = filters.iter().copied().collect();
    let contract = club::contract_2();
    contract.ask_read(name(operation), &filters).unwrap()
}

fn change_2(operation: &str, body: Value) -> AppWrite {
    let Value::Object(body) = body else {
        panic!("a body is an object")
    };
    let contract = club::contract_2();
    contract.ask_write(name(operation), body).unwrap()
}

fn game(referee: Value) -> AppWrite {
    let game = json!({
        "club": "north", "title": "Old way", "day": null, "referee": referee, "seats": 1, "is_open": false,
    });
    change("games.create", game)
}

fn played(id: u64) -> AppWrite {
    change(
        "games.state",
        json!({ "id": id, "from": "planned", "state": "played" }),
    )
}

/// A row of contract 1 as contract 2 has to show it, if nobody has written anything new.
fn in_new_words(operation: &str, mut row: Value) -> Value {
    let fields = row.as_object_mut().unwrap();
    for (old, new) in [("role", "rank"), ("referee", "judge")] {
        if let Some(value) = fields.remove(old) {
            fields.insert(new.to_owned(), value);
        }
    }
    if operation == "games.list" {
        fields.insert("note".to_owned(), Value::Null);
    }
    if operation == "members.list" {
        let title = match fields["club"].as_str().unwrap() {
            "north" => "North Club",
            _ => "South Club",
        };
        let club = json!({ "id": fields["club"], "title": title });
        fields.insert("club".to_owned(), club);
    }
    row
}

fn items(answer: Value) -> Vec<Value> {
    answer["items"].as_array().unwrap().clone()
}

impl Setup {
    async fn moves(&self) {
        let world = World::Live;
        self.state.close_gate(&world).await.unwrap();
        self.state.migrate(&world, &[club::change()]).await.unwrap();
        self.state.open_gate(&world).await.unwrap();
    }

    async fn asks(
        &self,
        who: &str,
        contract: &ContractName,
        read: &AppRead,
    ) -> Result<Value, DataError> {
        let who = Visitor::new(who);
        self.app
            .read_app(&who.arrive(), contract, read, who.now)
            .await
    }

    /// Each `form` is a page of its own.
    async fn sends(
        &self,
        who: &str,
        form: &str,
        contract: &ContractName,
        write: &AppWrite,
    ) -> Result<Saved, DataError> {
        let from = Visitor::new(who).sends(form).arrive();
        let saved = self
            .app
            .save_app(&from, step(1), contract, write, school_time());
        saved.await
    }

    async fn all_in_v1(&self) -> Vec<(&'static str, Value)> {
        let mut all = Vec::new();
        for who in EVERYBODY {
            all.push(("me.get", self.asks(who, &in_v1(), &AppRead::Me).await));
            for operation in LISTS {
                let read = list(operation, &[]);
                all.push((operation, self.asks(who, &in_v1(), &read).await));
            }
        }
        let all = all.into_iter();
        all.map(|(name, answer)| (name, answer.unwrap())).collect()
    }
}

fn new(saved: Result<Saved, DataError>) -> Value {
    match saved {
        Ok(Saved::Now(answer)) => answer,
        other => panic!("not saved now: {other:?}"),
    }
}

async fn before_the_change_there_is_only_contract_1(it: Setup) {
    let before = it.all_in_v1().await;
    let read = list_2("games.list", &[]);
    assert_eq!(it.asks("ada", &in_v2(), &read).await, Err(NOT_THERE));
    let me = it.asks("ada", &in_v2(), &AppRead::Me).await;
    assert_eq!(me, Err(NOT_THERE));
    let cup = change_2("cups.create", json!({ "name": "Cup" }));
    let saved = it.sends("ada", "a form", &in_v2(), &cup).await;
    assert_eq!(saved, Err(NOT_THERE));
    assert_eq!(it.all_in_v1().await, before);
    // Its name is still free.
    new(it
        .sends("ada", "a form", &in_v1(), &game(Value::Null))
        .await);
}

async fn the_change_loses_nothing(it: Setup) {
    let before = it.all_in_v1().await;
    let names = it.names.names(&World::Live).await.unwrap();
    it.moves().await;
    assert_eq!(it.all_in_v1().await, before);
    assert_eq!(it.names.names(&World::Live).await.unwrap(), names);
    let roles = it.live.role(&World::Live, &person("cy")).await.unwrap();
    let expected = ["fan", "player"].map(str::to_owned);
    assert_eq!(roles, Some(Role::of(&expected.into())));
    let made_for = it.app.made_for(&World::Live).await;
    assert_eq!(made_for, Ok(club::contract_2().hash()));
}

async fn contract_2_shows_the_same_rows_under_its_names(it: Setup) {
    let before = it.all_in_v1().await;
    it.moves().await;
    let mut before = before.into_iter();
    for who in EVERYBODY {
        let me = it.asks(who, &in_v2(), &AppRead::Me).await.unwrap();
        let (_, mut expected) = before.next().unwrap();
        for group in expected["groups"].as_array_mut().unwrap() {
            let group = group.as_object_mut().unwrap();
            let title = group.remove("name").unwrap();
            group.insert("title".to_owned(), title);
        }
        assert_eq!(me, expected, "{who}");
        for operation in LISTS {
            let rows = it.asks(who, &in_v2(), &list_2(operation, &[])).await;
            let (_, old) = before.next().unwrap();
            let old = items(old).into_iter();
            let old: Vec<_> = old.map(|row| in_new_words(operation, row)).collect();
            assert_eq!(items(rows.unwrap()), old, "{who}: {operation}");
        }
    }
    let in_2 = list_2("games.list", &[("judge", "bo")]);
    let of_bo = items(it.asks("ada", &in_v2(), &in_2).await.unwrap());
    let in_1 = list("games.list", &[("referee", "bo")]);
    let same = items(it.asks("ada", &in_v1(), &in_1).await.unwrap());
    assert_eq!((of_bo.len(), same.len()), (1, 1));
    assert_eq!((&of_bo[0]["id"], &same[0]["id"]), (&json!(1), &json!(1)));
}

async fn what_one_contract_saves_the_other_one_shows(it: Setup) {
    it.moves().await;
    let old = new(it.sends("ada", "old", &in_v1(), &game(json!("bo"))).await);
    // The numbers go on, and the old version hears nothing of a field that it doesn't know.
    let expected = json!({
        "id": 5, "club": "north", "title": "Old way", "state": "planned", "day": null, "referee": "bo", "seats": 1,
        "is_open": false, "made_by": "ada", "made_at": "2026-12-23T12:00:00Z",
    });
    assert_eq!(old, expected);
    let its = list_2("games.list", &[("id", "5")]);
    let seen = items(it.asks("cy", &in_v2(), &its).await.unwrap());
    assert_eq!(seen[0]["judge"], json!({ "id": "bo", "name": "Bo Lind" }));
    assert_eq!(seen[0]["note"], Value::Null);

    let body = json!({
        "club": "north", "title": "New way", "day": null, "judge": "ada", "seats": 2, "is_open": true,
        "note": "Bring a cup",
    });
    let made = it
        .sends("ada", "new", &in_v2(), &change_2("games.create", body))
        .await;
    let made = new(made);
    assert_eq!((&made["id"], &made["cup"]), (&json!(6), &Value::Null));
    let its = list("games.list", &[("id", "6")]);
    let seen = items(it.asks("cy", &in_v1(), &its).await.unwrap());
    assert_eq!(
        seen[0]["referee"],
        json!({ "id": "ada", "name": "Ada O'Vale" })
    );
    assert_eq!(seen[0].get("note"), None);

    // An old version changes its field, and what it doesn't know stays.
    let body = json!({ "id": 6, "from": "ada", "referee": "bo" });
    let moved = it
        .sends("ada", "move", &in_v1(), &change("games.referee", body))
        .await;
    assert_eq!(new(moved)["referee"], "bo");
    let its = list_2("games.list", &[("id", "6")]);
    let seen = items(it.asks("cy", &in_v2(), &its).await.unwrap());
    assert_eq!(
        (&seen[0]["judge"]["id"], &seen[0]["note"]),
        (&json!("bo"), &json!("Bring a cup"))
    );
    // What the person saw counts under the old name too.
    let body = json!({ "id": 6, "from": "ada", "referee": null });
    let late = it
        .sends("ada", "late", &in_v1(), &change("games.referee", body))
        .await;
    assert_eq!(late, Err(DataError::Changed));
}

/// In contract 1, a player could say how a game ended.
async fn both_contracts_have_the_rights_of_contract_2(it: Setup) {
    new(it.sends("bo", "before", &in_v1(), &played(4)).await);
    it.moves().await;
    assert_eq!(
        it.sends("bo", "after", &in_v1(), &played(3)).await,
        Err(REFUSED)
    );
    let body = json!({ "id": 3, "from": "planned", "state": "played" });
    let in_2 = change_2("games.state", body);
    assert_eq!(it.sends("bo", "new", &in_v2(), &in_2).await, Err(REFUSED));
    let done = new(it.sends("ada", "after", &in_v1(), &played(3)).await);
    assert_eq!(done["state"], "played");
    // Another club's row stays out of reach in both.
    assert_eq!(
        it.sends("ada", "south", &in_v1(), &played(2)).await,
        Err(REFUSED)
    );
    let south = list_2("games.list", &[("club", "south")]);
    let seen = it.asks("bo", &in_v2(), &south).await.unwrap();
    assert!(items(seen).is_empty());
}

/// The page sent it, the answer was lost, and meanwhile the app was updated.
async fn an_answer_from_before_the_change_is_given_again(it: Setup) {
    let write = game(json!("bo"));
    let first = new(it.sends("ada", "a form", &in_v1(), &write).await);
    it.moves().await;
    let again = it.sends("ada", "a form", &in_v1(), &write).await;
    assert_eq!(again, Ok(Saved::Before(first)));
    // And one that came after the change, in the old words.
    let first = new(it.sends("ada", "later", &in_v1(), &write).await);
    let again = it.sends("ada", "later", &in_v1(), &write).await;
    assert_eq!(again, Ok(Saved::Before(first)));
}

async fn the_same_save_in_two_contracts_is_not_the_same(it: Setup) {
    it.moves().await;
    new(it.sends("ada", "a form", &in_v1(), &played(3)).await);
    let body = json!({ "id": 3, "from": "planned", "state": "played" });
    let in_2 = change_2("games.state", body);
    let again = it.sends("ada", "a form", &in_v2(), &in_2).await;
    assert_eq!(again, Err(DataError::OtherContent));
}

async fn small_records_belong_to_both_contracts(it: Setup) {
    let (world, bo) = (World::Live, person("bo"));
    let moved = AccessChange::MoveTo(wish("w-1"));
    let moved = it.live.change_access(&world, &bo, &moved, school_time());
    moved.await.unwrap();
    let bo = Visitor::new("bo").on("w-1", "w-1", epoch(2));
    let put = |key: &str| {
        let value = ExtraValue::try_from(json!({ "seen": key })).unwrap();
        AppWrite::PutExtra(extra("w-1", key), value)
    };
    let save = async |form: &str, contract: ContractName, write: AppWrite| {
        let from = bo.clone().sends(form).arrive();
        let saved = it.app.save_app(&from, step(1), &contract, &write, bo.now);
        new(saved.await)
    };
    save("one", in_v1(), put("before")).await;
    it.moves().await;
    save("two", in_v1(), put("old")).await;
    save("three", in_v2(), put("new")).await;
    for key in ["before", "old", "new"] {
        let read = AppRead::Extra(extra("w-1", key));
        let from = bo.arrive();
        for contract in [in_v1(), in_v2()] {
            let seen = it.app.read_app(&from, &contract, &read, bo.now);
            let expected = json!({ "found": true, "value": { "seen": key } });
            assert_eq!(seen.await, Ok(expected), "{contract}");
        }
    }
}

async fn a_new_table_is_there_and_has_its_rules(it: Setup) {
    it.moves().await;
    let cup = |name: &str| change_2("cups.create", json!({ "name": name }));
    let made = new(it.sends("eli", "one", &in_v2(), &cup("Winter cup")).await);
    assert_eq!((&made["id"], &made["made_by"]), (&json!(1), &json!("eli")));
    let twice = it.sends("dee", "two", &in_v2(), &cup("Winter cup")).await;
    assert_eq!(twice, Err(REFUSED));
    let theirs = it.asks("eli", &in_v2(), &list_2("cups.list", &[])).await;
    assert_eq!(items(theirs.unwrap()).len(), 1);
    let others = it.asks("dee", &in_v2(), &list_2("cups.list", &[])).await;
    assert!(items(others.unwrap()).is_empty());
    // Contract 1 has no such table.
    let in_1 = it.asks("eli", &in_v1(), &list_2("cups.list", &[])).await;
    assert_eq!(in_1, Err(NOT_THERE));
    let spring = cup("Spring cup");
    let in_1 = it.sends("eli", "three", &in_v1(), &spring).await;
    assert_eq!(in_1, Err(NOT_THERE));
}

async fn only_the_contract_after_this_one_can_come(it: Setup) {
    let world = World::Live;
    let refused = async |change: Migration| {
        let answer = it.state.migrate(&world, &[change]).await;
        assert!(
            matches!(answer, Err(StoreError::Refused { .. })),
            "{answer:?}"
        );
    };
    let before = it.all_in_v1().await;
    let named = |sha256| Migration {
        sha256,
        ..club::change()
    };
    refused(named(Hash::of(b"some SQL"))).await;
    refused(named(club::contract().hash())).await;
    assert_eq!(it.all_in_v1().await, before);
    it.moves().await;
    let again = Migration {
        id: MigrationId::new("another-name").unwrap(),
        ..club::change()
    };
    refused(again).await;
    assert_eq!(it.all_in_v1().await, before);
}

async fn another_world_is_not_changed(it: Setup) {
    it.moves().await;
    let there = Visitor::new("ada").in_world(&it.test_world);
    let read = |contract, read| {
        let (app, there) = (it.app.clone(), there.clone());
        async move {
            app.read_app(&there.arrive(), &contract, &read, there.now)
                .await
        }
    };
    assert_eq!(
        read(in_v2(), list_2("games.list", &[])).await,
        Err(NOT_THERE)
    );
    let games = read(in_v1(), list("games.list", &[])).await.unwrap();
    assert_eq!(items(games).len(), 3);
    let made_for = it.app.made_for(&it.test_world).await;
    assert_eq!(made_for, Ok(club::contract().hash()));
}
