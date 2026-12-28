//! The suite for `AppStore`, on the club (spec 10, "Tests, before the code"). Each case holds one safety rule, and is
//! red when that rule is off.

use super::cases;
use crate::build::{Visitor, at, epoch, extra, family, person, school_time, step, version, wish};
use crate::club;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::sync::Arc;
use yours_core::access::{Refusal, Role};
use yours_core::app::{AppRead, AppWrite};
use yours_core::formats::class_app_v1::ExtraValue;
use yours_core::formats::release::{ContractName, OperationName};
use yours_core::ports::app_store::AppStore;
use yours_core::ports::live::{
    AccessChange, DataError, LiveStore, Names, ReleaseState, Saved, StoreError,
};
use yours_core::serves::World;

/// What only a real database shows, with two connections at the same moment.
pub const NOT_PROVEN: [&str; 4] = [
    "somebody loses their role while their save runs: the save is refused, or it was before that",
    "two equal saves at once count once",
    "closing the gate waits for a save that runs",
    "a text that looks like SQL is only text",
];

/// Two databases with the club: the live one and one of a test world. `release-1` is live, the gates are open, and
/// everyone is on the main app with epoch 1.
pub struct Setup {
    pub app: Arc<dyn AppStore>,
    pub live: Arc<dyn LiveStore>,
    pub state: Arc<dyn ReleaseState>,
    pub names: Arc<dyn Names>,
    pub test_world: World,
}

/// Runs every case.
pub async fn run(make: impl AsyncFn() -> Setup) {
    cases! { make;
        me_has_the_groups_with_the_roles
        everybody_sees_the_rows_of_their_groups_only
        a_role_without_the_right_sees_nothing
        nobody_sees_or_changes_the_row_of_another_person
        filters_show_nothing_more
        a_list_is_in_its_order_and_shows_what_it_names
        a_save_can_be_read_and_has_an_answer
        only_the_right_role_may_save
        a_row_of_another_group_cannot_be_changed
        a_new_row_gets_the_group_of_the_row_it_hangs_on
        the_rules_about_the_content_hold
        a_value_that_somebody_else_has_changed_is_not_overwritten
        the_second_row_comes_with_the_first_or_not_at_all
        a_role_that_is_taken_away_counts_at_once
        the_same_save_counts_once
        the_same_save_with_other_content_is_refused
        a_refused_save_leaves_its_name_free
        a_closed_gate_stops_saves_and_not_reads
        only_the_current_version_and_epoch_may_save
        a_trial_changes_no_row_of_the_app
        small_records_belong_to_one_person_and_wish
        text_that_looks_like_sql_is_only_text
        a_person_makes_at_most_50_rows_a_day
        a_person_makes_at_most_72_kib_of_text_a_day
        a_person_makes_at_most_500_second_rows_a_day
        a_long_list_has_the_newest_rows_or_is_refused
        worlds_do_not_see_each_other
        a_world_knows_the_contract_that_it_was_made_for
        somebody_we_do_not_know_gets_nothing
    }
}

const REFUSED: DataError = DataError::Refused(Refusal::AppRule);

/// Contract 1 of the club.
pub fn in_v1() -> ContractName {
    ContractName::new("club-v1").unwrap()
}

pub fn in_v2() -> ContractName {
    ContractName::new("club-v2").unwrap()
}

fn name(operation: &str) -> OperationName {
    OperationName::new(operation).unwrap()
}

pub fn list(operation: &str, filters: &[(&str, &str)]) -> AppRead {
    let filters: BTreeMap<&str, &str> = filters.iter().copied().collect();
    club::contract()
        .ask_read(name(operation), &filters)
        .unwrap()
}

pub fn change(operation: &str, body: Value) -> AppWrite {
    let Value::Object(body) = body else {
        panic!("a body is an object")
    };
    club::contract().ask_write(name(operation), body).unwrap()
}

fn game(club: &str, title: &str) -> AppWrite {
    let game = json!({
        "club": club, "title": title, "day": null, "referee": null, "seats": 1, "is_open": false,
    });
    change("games.create", game)
}

fn state(id: u64, from: &str, to: &str) -> AppWrite {
    change(
        "games.state",
        json!({ "id": id, "from": from, "state": to }),
    )
}

fn role(id: u64, from: &str, to: &str) -> AppWrite {
    change(
        "members.role",
        json!({ "id": id, "from": from, "role": to }),
    )
}

impl Setup {
    async fn read(&self, who: &Visitor, read: &AppRead) -> Result<Value, DataError> {
        self.app
            .read_app(&who.arrive(), &in_v1(), read, who.now)
            .await
    }

    async fn sees(&self, who: &str, operation: &str) -> Vec<Value> {
        let answer = self.read(&Visitor::new(who), &list(operation, &[])).await;
        answer.unwrap()["items"].as_array().unwrap().clone()
    }

    async fn ids(&self, who: &str, operation: &str) -> Vec<u64> {
        ids(&self.sees(who, operation).await)
    }

    /// Each with a form of its own.
    async fn save(&self, who: &Visitor, write: &AppWrite) -> Result<Value, DataError> {
        let form = format!("{:?}", (write, who.now));
        let from = who.clone().sends(&form).arrive();
        match self
            .app
            .save_app(&from, step(1), &in_v1(), write, who.now)
            .await?
        {
            Saved::Now(answer) => Ok(answer),
            Saved::Before(_) => panic!("nobody has sent this before"),
        }
    }

    async fn saves(&self, who: &str, write: &AppWrite) -> Result<Value, DataError> {
        self.save(&Visitor::new(who), write).await
    }

    /// Everything that anybody sees, to compare before and after.
    async fn all(&self) -> Vec<Vec<Value>> {
        let mut all = Vec::new();
        for who in ["ada", "bo", "cy", "dee", "eli"] {
            for operation in [
                "members.list",
                "games.list",
                "reports.list",
                "diary.list",
                "log.list",
            ] {
                all.push(self.sees(who, operation).await);
            }
        }
        all
    }
}

fn ids(items: &[Value]) -> Vec<u64> {
    let ids = items.iter().map(|item| item["id"].as_u64().unwrap());
    ids.collect()
}

async fn me_has_the_groups_with_the_roles(it: Setup) {
    let me = it.read(&Visitor::new("cy"), &AppRead::Me).await;
    let expected = json!({
        "person": { "id": "cy", "name": "Cy Mără" },
        "now": "2026-12-23T12:00:00Z",
        "groups": [
            { "id": "north", "name": "North Club", "role": "fan" },
            { "id": "south", "name": "South Club", "role": "player" },
        ],
    });
    assert_eq!(me, Ok(expected));
    let alone = it
        .read(&Visitor::new("nobody"), &AppRead::Me)
        .await
        .unwrap();
    assert_eq!(alone["groups"], json!([]));
    let roles = it.live.role(&World::Live, &person("cy")).await.unwrap();
    let expected = ["fan", "player"].map(str::to_owned);
    assert_eq!(roles, Some(Role::of(&expected.into())));
    let names = it.names.names(&World::Live).await.unwrap();
    assert_eq!((names.len(), names[&person("cy")].as_str()), (6, "Cy Mără"));
}

async fn everybody_sees_the_rows_of_their_groups_only(it: Setup) {
    for (who, games) in [
        ("ada", vec![4, 1, 3]),
        ("bo", vec![4, 1, 3]),
        ("cy", vec![4, 1, 2, 3]),
        ("dee", vec![2]),
        ("eli", vec![2]),
        ("nobody", vec![]),
    ] {
        assert_eq!(it.ids(who, "games.list").await, games, "{who}");
    }
    assert_eq!(it.ids("dee", "members.list").await, [4, 5, 6]);
}

async fn a_role_without_the_right_sees_nothing(it: Setup) {
    // A fan of the north and a player in the south: only the reports of the south.
    assert_eq!(it.ids("cy", "reports.list").await, [2]);
    assert_eq!(it.ids("bo", "reports.list").await, [1]);
    assert_eq!(it.ids("eli", "reports.list").await, [0; 0]);
}

async fn nobody_sees_or_changes_the_row_of_another_person(it: Setup) {
    assert_eq!(it.ids("bo", "diary.list").await, [1]);
    assert_eq!(it.ids("cy", "diary.list").await, [2]);
    // The head of the club has no more right to it than anybody else.
    assert_eq!(it.ids("ada", "diary.list").await, [0; 0]);
    let theirs = list("diary.list", &[("author", "bo")]);
    let seen = it.read(&Visitor::new("ada"), &theirs).await;
    assert_eq!(seen, Ok(json!({ "items": [] })));
    let other = change(
        "diary.change",
        json!({ "id": 1, "text": "My knee is fine." }),
    );
    assert_eq!(it.saves("ada", &other).await, Err(REFUSED));
    assert_eq!(
        it.sees("bo", "diary.list").await[0]["text"],
        "My knee hurts."
    );
    it.saves("bo", &other).await.unwrap();
    assert_eq!(
        it.sees("bo", "diary.list").await[0]["text"],
        "My knee is fine."
    );
    let own = it
        .saves("ada", &change("diary.create", json!({ "text": "Mine." })))
        .await;
    assert_eq!(own.unwrap()["author"], "ada");
}

async fn filters_show_nothing_more(it: Setup) {
    let ask = async |who: &str, filters: &[(&str, &str)]| {
        let answer = it
            .read(&Visitor::new(who), &list("games.list", filters))
            .await;
        ids(answer.unwrap()["items"].as_array().unwrap())
    };
    assert_eq!(ask("bo", &[("club", "south")]).await, [0; 0]);
    assert_eq!(ask("bo", &[("id", "2")]).await, [0; 0]);
    assert_eq!(ask("cy", &[("club", "south")]).await, [2]);
    assert_eq!(ask("cy", &[("id", "4")]).await, [4]);
    assert_eq!(ask("cy", &[("state", "planned")]).await, [4, 2, 3]);
    assert_eq!(
        ask("cy", &[("state", "planned"), ("club", "north")]).await,
        [4, 3]
    );
    assert_eq!(ask("cy", &[("day", "2026-12-24")]).await, [2]);
    assert_eq!(ask("cy", &[("referee", "bo")]).await, [1]);
    assert_eq!(ask("cy", &[("seats", "0")]).await, [2]);
    assert_eq!(ask("cy", &[("is_open", "true")]).await, [1, 3]);
}

async fn a_list_is_in_its_order_and_shows_what_it_names(it: Setup) {
    let games = it.sees("bo", "games.list").await;
    let first = json!({
        "id": 4, "club": "north", "title": "<script>alert('x')</script>", "state": "planned", "day": "2026-12-19",
        "referee": { "id": "ada", "name": "Ada O'Vale" }, "seats": 7, "is_open": false, "made_by": "ada",
        "made_at": "2026-12-13T09:00:00Z",
    });
    assert_eq!(games[0], first);
    // The one without a day comes last, and has no referee.
    assert_eq!(
        (&games[2]["day"], &games[2]["referee"]),
        (&Value::Null, &Value::Null)
    );
}

async fn a_save_can_be_read_and_has_an_answer(it: Setup) {
    let new = json!({
        "club": "north", "title": "Night game", "day": "2026-12-21", "referee": "bo", "seats": 3, "is_open": true,
    });
    let answer = it.saves("ada", &change("games.create", new)).await.unwrap();
    let mut row = json!({
        "id": 5, "club": "north", "title": "Night game", "state": "planned", "day": "2026-12-21", "referee": "bo",
        "seats": 3, "is_open": true, "made_by": "ada", "made_at": "2026-12-23T12:00:00Z",
    });
    assert_eq!(answer, row);
    row["referee"] = json!({ "id": "bo", "name": "Bo Lind" });
    assert_eq!(it.sees("bo", "games.list").await[2], row);
    let changed = it
        .saves("bo", &state(5, "planned", "played"))
        .await
        .unwrap();
    assert_eq!(
        (&changed["id"], &changed["state"]),
        (&json!(5), &json!("played"))
    );
    assert_eq!(changed["title"], "Night game");
    assert_eq!(it.sees("bo", "games.list").await[2]["state"], "played");
}

async fn only_the_right_role_may_save(it: Setup) {
    let before = it.all().await;
    for who in ["bo", "cy", "dee", "eli", "nobody"] {
        let refused = it.saves(who, &game("north", "Not mine")).await;
        assert_eq!(refused, Err(REFUSED), "{who}");
    }
    assert_eq!(
        it.saves("cy", &state(1, "played", "lost")).await,
        Err(REFUSED)
    );
    // The value is wrong too. Somebody without the right must not learn that.
    assert_eq!(
        it.saves("cy", &state(1, "planned", "lost")).await,
        Err(REFUSED)
    );
    assert_eq!(it.saves("bo", &role(3, "fan", "head")).await, Err(REFUSED));
    assert_eq!(it.all().await, before);
}

async fn a_row_of_another_group_cannot_be_changed(it: Setup) {
    let before = it.all().await;
    assert_eq!(
        it.saves("ada", &state(2, "planned", "lost")).await,
        Err(REFUSED)
    );
    assert_eq!(it.saves("ada", &role(6, "fan", "head")).await, Err(REFUSED));
    // It looks the same as a row that isn't there.
    assert_eq!(
        it.saves("ada", &state(99, "planned", "lost")).await,
        Err(REFUSED)
    );
    assert_eq!(it.all().await, before);
}

async fn a_new_row_gets_the_group_of_the_row_it_hangs_on(it: Setup) {
    let report = |game: u64| {
        change(
            "reports.create",
            json!({ "game": game, "witness": null, "text": "Well." }),
        )
    };
    // They are a player in the south only.
    assert_eq!(it.saves("cy", &report(1)).await, Err(REFUSED));
    assert_eq!(it.saves("cy", &report(2)).await.unwrap()["club"], "south");
    assert_eq!(it.saves("bo", &report(2)).await, Err(REFUSED));
    assert_eq!(it.saves("bo", &report(99)).await, Err(REFUSED));
    // No rule is about the witness, and still it has to be somebody.
    let witness = |who: &str| json!({ "game": 1, "witness": who, "text": "Well." });
    let nobody = change("reports.create", witness("zed"));
    assert_eq!(it.saves("bo", &nobody).await, Err(REFUSED));
    let somebody = change("reports.create", witness("eli"));
    assert_eq!(it.saves("bo", &somebody).await.unwrap()["witness"], "eli");
    let named = json!({ "game": 1, "witness": null, "text": "Well.", "club": "north" });
    let named =
        club::contract().ask_write(name("reports.create"), named.as_object().unwrap().clone());
    assert!(named.is_err(), "the version chooses the club");
}

async fn the_rules_about_the_content_hold(it: Setup) {
    let referee = |id: u64, who: Value| {
        change(
            "games.referee",
            json!({ "id": id, "from": null, "referee": who }),
        )
    };
    // A fan of this club, a player of another one, and somebody who isn't there.
    for who in ["cy", "dee", "zed"] {
        assert_eq!(
            it.saves("ada", &referee(3, json!(who))).await,
            Err(REFUSED),
            "{who}"
        );
    }
    it.saves("ada", &referee(3, json!(null))).await.unwrap();
    it.saves("ada", &referee(3, json!("bo"))).await.unwrap();
    // Nobody changes their own role.
    assert_eq!(it.saves("ada", &role(1, "head", "fan")).await, Err(REFUSED));
}

async fn a_value_that_somebody_else_has_changed_is_not_overwritten(it: Setup) {
    it.saves("ada", &state(1, "played", "lost")).await.unwrap();
    let late = it.saves("bo", &state(1, "played", "planned")).await;
    assert_eq!(late, Err(DataError::Changed));
    assert_eq!(it.sees("bo", "games.list").await[1]["state"], "lost");
    assert_eq!(
        it.ids("bo", "log.list").await,
        [1],
        "the refused one is in the log"
    );
    let null = json!({ "id": 1, "from": null, "referee": "ada" });
    let null = it.saves("ada", &change("games.referee", null)).await;
    assert_eq!(null, Err(DataError::Changed));
}

async fn the_second_row_comes_with_the_first_or_not_at_all(it: Setup) {
    it.saves("bo", &state(3, "planned", "played"))
        .await
        .unwrap();
    let new = it.saves("ada", &game("north", "Next")).await.unwrap();
    let log = it.sees("cy", "log.list").await;
    let row = |id: u64, game: &Value, who: &str, state: &str| {
        json!({
            "id": id, "club": "north", "game": game, "who": who, "state": state, "at": "2026-12-23T12:00:00Z",
        })
    };
    let expected = [
        row(1, &json!(3), "bo", "played"),
        row(2, &new["id"], "ada", "planned"),
    ];
    assert_eq!(log, expected);
    assert_eq!(it.ids("dee", "log.list").await, [0; 0]);
}

async fn a_role_that_is_taken_away_counts_at_once(it: Setup) {
    it.saves("ada", &role(2, "player", "fan")).await.unwrap();
    assert_eq!(
        it.saves("bo", &state(1, "played", "lost")).await,
        Err(REFUSED)
    );
    assert_eq!(it.ids("bo", "reports.list").await, [0; 0]);
    let roles = it.live.role(&World::Live, &person("bo")).await.unwrap();
    assert_eq!(roles, Some(Role::of(&["fan".to_owned()].into())));
}

async fn the_same_save_counts_once(it: Setup) {
    let ada = Visitor::new("ada").sends("one form");
    let new = game("north", "Once");
    let first = it
        .app
        .save_app(&ada.arrive(), step(1), &in_v1(), &new, ada.now)
        .await;
    let Ok(Saved::Now(answer)) = first else {
        panic!("{first:?}")
    };
    // Also a second later, and also if the row has another state by then.
    it.saves("bo", &state(5, "planned", "played"))
        .await
        .unwrap();
    let later = ada.now.plus(1);
    let again = it
        .app
        .save_app(&ada.arrive(), step(1), &in_v1(), &new, later)
        .await;
    assert_eq!(again, Ok(Saved::Before(answer)));
    assert_eq!(it.ids("ada", "games.list").await, [4, 1, 3, 5]);
    // An update too, although the value that was seen is no longer there.
    let bo = Visitor::new("bo").sends("one move");
    let moved = state(3, "planned", "played");
    let first = it
        .app
        .save_app(&bo.arrive(), step(1), &in_v1(), &moved, bo.now)
        .await;
    assert!(matches!(first, Ok(Saved::Now(_))), "{first:?}");
    let again = it
        .app
        .save_app(&bo.arrive(), step(1), &in_v1(), &moved, bo.now)
        .await;
    assert!(matches!(again, Ok(Saved::Before(_))), "{again:?}");
    // Another step of the same page is another save.
    let second = it
        .app
        .save_app(&ada.arrive(), step(2), &in_v1(), &new, ada.now)
        .await;
    assert!(matches!(second, Ok(Saved::Now(_))), "{second:?}");
}

async fn the_same_save_with_other_content_is_refused(it: Setup) {
    let ada = Visitor::new("ada").sends("one form").arrive();
    let now = school_time();
    it.app
        .save_app(&ada, step(1), &in_v1(), &game("north", "One"), now)
        .await
        .unwrap();
    let other = it
        .app
        .save_app(&ada, step(1), &in_v1(), &game("north", "Two"), now)
        .await;
    assert_eq!(other, Err(DataError::OtherContent));
    let other = change("diary.create", json!({ "text": "One" }));
    let other = it.app.save_app(&ada, step(1), &in_v1(), &other, now).await;
    assert_eq!(other, Err(DataError::OtherContent));
    assert_eq!(it.ids("ada", "games.list").await, [4, 1, 3, 5]);
}

async fn a_refused_save_leaves_its_name_free(it: Setup) {
    let bo = Visitor::new("bo").sends("one form").arrive();
    let now = school_time();
    let refused = it
        .app
        .save_app(&bo, step(1), &in_v1(), &game("north", "No"), now)
        .await;
    assert_eq!(refused, Err(REFUSED));
    let changed = it
        .app
        .save_app(&bo, step(1), &in_v1(), &state(1, "lost", "planned"), now)
        .await;
    assert_eq!(changed, Err(DataError::Changed));
    let right = it
        .app
        .save_app(&bo, step(1), &in_v1(), &state(1, "played", "planned"), now)
        .await;
    assert!(matches!(right, Ok(Saved::Now(_))), "{right:?}");
}

async fn a_closed_gate_stops_saves_and_not_reads(it: Setup) {
    let ada = Visitor::new("ada").sends("before").arrive();
    let before = game("north", "Before");
    it.app
        .save_app(&ada, step(1), &in_v1(), &before, school_time())
        .await
        .unwrap();
    it.state.close_gate(&World::Live).await.unwrap();
    let all = it.all().await;
    let closed = Err(DataError::GateClosed);
    assert_eq!(it.saves("ada", &game("north", "Now")).await, closed);
    assert_eq!(it.saves("bo", &state(1, "played", "lost")).await, closed);
    let again = it
        .app
        .save_app(&ada, step(1), &in_v1(), &before, school_time())
        .await;
    assert_eq!(again, Err(DataError::GateClosed));
    assert_eq!(it.all().await, all);
    it.state.open_gate(&World::Live).await.unwrap();
    it.saves("ada", &game("north", "Now")).await.unwrap();
}

async fn only_the_current_version_and_epoch_may_save(it: Setup) {
    let mine = game("north", "Mine");
    let old = Visitor::new("ada");
    let moved = AccessChange::MoveTo(wish("w-1"));
    let ada = person("ada");
    it.live
        .change_access(&World::Live, &ada, &moved, school_time())
        .await
        .unwrap();
    let not_current = Err(DataError::Refused(Refusal::NotCurrent));
    assert_eq!(it.save(&old, &mine).await, not_current);
    let read = it.read(&old, &list("games.list", &[])).await;
    assert_eq!(read, Err(DataError::Refused(Refusal::NotCurrent)));
    let new = Visitor::new("ada").on("w-1", "w-1", epoch(2));
    it.save(&new, &mine).await.unwrap();
    let other = Visitor::new("ada").on("w-2", "w-2", epoch(2));
    assert_eq!(it.save(&other, &mine).await, not_current);
}

async fn a_trial_changes_no_row_of_the_app(it: Setup) {
    let trial = AccessChange::StartTrial {
        version: version("w-1"),
        until: school_time().plus(600),
        copies: None,
    };
    let ada = person("ada");
    let row = it
        .live
        .change_access(&World::Live, &ada, &trial, school_time());
    let row = row.await.unwrap();
    let tries = Visitor::new("ada").on("w-1", "w-1", row.stored_trial().unwrap().epoch);
    let before = it.all().await;
    let refused = Err(DataError::Refused(Refusal::TrialMayNotSave));
    assert_eq!(it.save(&tries, &game("north", "Tried")).await, refused);
    assert_eq!(it.save(&tries, &state(1, "played", "lost")).await, refused);
    assert_eq!(it.all().await, before);
    // It sees the real rows, and keeps records of its own.
    let seen = it.read(&tries, &list("games.list", &[])).await.unwrap();
    assert_eq!(ids(seen["items"].as_array().unwrap()), [4, 1, 3]);
    it.save(&tries, &note("w-1", "a", json!(1))).await.unwrap();
    let theirs = it.read(&tries, &AppRead::Extra(extra("w-1", "a"))).await;
    assert_eq!(theirs, Ok(json!({ "found": true, "value": 1 })));
    let accepted = it
        .live
        .record(&World::Live, &person("ada"), &extra("w-1", "a"))
        .await;
    assert_eq!(accepted, Ok(None));
}

fn note(wish: &str, key: &str, value: Value) -> AppWrite {
    AppWrite::PutExtra(extra(wish, key), ExtraValue::try_from(value).unwrap())
}

async fn small_records_belong_to_one_person_and_wish(it: Setup) {
    let on_wish = async |who: &str| {
        let moved = AccessChange::MoveTo(wish("w-1"));
        let id = person(who);
        let change = it
            .live
            .change_access(&World::Live, &id, &moved, school_time());
        change.await.unwrap();
        Visitor::new(who).on("w-1", "w-1", epoch(2))
    };
    let (ada, bo) = (on_wish("ada").await, on_wish("bo").await);
    it.save(&ada, &note("w-1", "a", json!({ "done": true })))
        .await
        .unwrap();
    let read = AppRead::Extra(extra("w-1", "a"));
    let found = json!({ "found": true, "value": { "done": true } });
    assert_eq!(it.read(&ada, &read).await, Ok(found));
    assert_eq!(it.read(&bo, &read).await, Ok(json!({ "found": false })));
    let other = Err(DataError::Refused(Refusal::OtherWish));
    assert_eq!(it.save(&ada, &note("w-2", "a", json!(1))).await, other);
    assert_eq!(
        it.read(&ada, &AppRead::Extra(extra("w-2", "a"))).await,
        other
    );
    let keys = it
        .live
        .records(&World::Live, &person("ada"), &family("w-1"))
        .await;
    assert_eq!(keys.unwrap().len(), 1);
    it.save(&ada, &AppWrite::DeleteExtra(extra("w-1", "a")))
        .await
        .unwrap();
    assert_eq!(it.read(&ada, &read).await, Ok(json!({ "found": false })));
}

async fn text_that_looks_like_sql_is_only_text(it: Setup) {
    let before = it.sees("dee", "games.list").await;
    for text in [
        "'); DROP TABLE app.games; --",
        "' OR '1'='1",
        r#"" = "" OR true --"#,
        "$1 $2 $3 %s \\' \\\\ {} NULL",
        "null",
        "\u{202e}ăîș 🎄\n\t",
    ] {
        let new = it.saves("ada", &game("north", text)).await.unwrap();
        assert_eq!(new["title"], text);
        let id = new["id"].to_string();
        let this = list("games.list", &[("id", &id)]);
        let seen = it.read(&Visitor::new("ada"), &this).await;
        assert_eq!(seen.unwrap()["items"][0]["title"], text);
        let entry = json!({ "text": text });
        it.saves("bo", &change("diary.create", entry))
            .await
            .unwrap();
    }
    assert_eq!(it.sees("dee", "games.list").await, before);
    // In an address, only a value of the right type gets through at all.
    let contract = club::contract();
    for (filter, text) in [
        ("club", "x' OR '1'='1"),
        ("id", "1 OR 1=1"),
        ("seats", "1;"),
        ("day", "2026-12-24'"),
    ] {
        let asked = contract.ask_read(name("games.list"), &[(filter, text)].into());
        assert!(asked.is_err(), "{filter}={text}");
    }
}

async fn a_person_makes_at_most_50_rows_a_day(it: Setup) {
    let now = school_time();
    let ada = |seconds: u64| Visitor::new("ada").at(at(now.seconds() + seconds));
    for number in 0..50 {
        it.save(&ada(number), &game("north", &format!("Game {number}")))
            .await
            .unwrap();
    }
    assert_eq!(
        it.save(&ada(50), &game("north", "One more")).await,
        Err(REFUSED)
    );
    // Another table and another person have limits of their own, and an update makes no row.
    let entry = change("diary.create", json!({ "text": "Enough." }));
    it.save(&ada(50), &entry).await.unwrap();
    it.saves("dee", &game("south", "Ours")).await.unwrap();
    it.save(&ada(50), &state(1, "played", "lost"))
        .await
        .unwrap();
    // The first one is exactly 24 hours old.
    const DAY: u64 = 24 * 60 * 60;
    let early = it.save(&ada(DAY - 1), &game("north", "Too early")).await;
    assert_eq!(early, Err(REFUSED));
    it.save(&ada(DAY), &game("north", "Tomorrow"))
        .await
        .unwrap();
    assert_eq!(
        it.save(&ada(DAY), &game("north", "Again")).await,
        Err(REFUSED)
    );
}

async fn a_person_makes_at_most_72_kib_of_text_a_day(it: Setup) {
    let report = |text: String| {
        change(
            "reports.create",
            json!({ "game": 1, "witness": null, "text": text }),
        )
    };
    for letter in ["a", "b", "c", "d"] {
        it.saves("ada", &report(letter.repeat(16_384)))
            .await
            .unwrap();
    }
    let left = 72 * 1024 - 4 * 16_384;
    // Two bytes for each letter.
    assert_eq!(
        it.saves("ada", &report("ă".repeat(left / 2 + 1))).await,
        Err(REFUSED)
    );
    it.saves("ada", &report("ă".repeat(left / 2)))
        .await
        .unwrap();
    it.saves("ada", &report(String::new())).await.unwrap();
    assert_eq!(it.saves("ada", &report("a".to_owned())).await, Err(REFUSED));
}

/// An update makes no row of its own, but the one that comes with it stays: `log` here.
async fn a_person_makes_at_most_500_second_rows_a_day(it: Setup) {
    let now = school_time();
    let ada = |seconds: u64| Visitor::new("ada").at(at(now.seconds() + seconds));
    let there_and_back = [state(1, "played", "lost"), state(1, "lost", "played")];
    for (number, change) in (0..500).zip(there_and_back.iter().cycle()) {
        it.save(&ada(number), change).await.unwrap();
    }
    let [one_more, _] = &there_and_back;
    assert_eq!(it.save(&ada(500), one_more).await, Err(REFUSED));
    // Nothing of it counts, and others go on.
    assert_eq!(it.ids("bo", "log.list").await, [498, 499, 500]);
    it.save(&Visitor::new("bo").at(at(now.seconds() + 500)), one_more)
        .await
        .unwrap();
    const DAY: u64 = 24 * 60 * 60;
    let [_, back] = &there_and_back;
    it.save(&ada(DAY), back).await.unwrap();
}

async fn a_long_list_has_the_newest_rows_or_is_refused(it: Setup) {
    // `log.list` has three rows at most.
    for (from, to) in [
        ("played", "lost"),
        ("lost", "planned"),
        ("planned", "played"),
    ] {
        it.saves("ada", &state(1, from, to)).await.unwrap();
    }
    assert_eq!(it.ids("bo", "log.list").await, [1, 2, 3]);
    it.saves("ada", &state(3, "planned", "lost")).await.unwrap();
    assert_eq!(it.ids("bo", "log.list").await, [2, 3, 4]);
    // Somebody else's rows don't push them out.
    it.saves("dee", &state(2, "planned", "lost")).await.unwrap();
    assert_eq!(it.ids("bo", "log.list").await, [2, 3, 4]);
    // 400 KiB hold 25 of the longest reports, less the short one that is there. Four a day fit into the limit.
    let now = school_time();
    for number in 0..26 {
        const DAY: u64 = 24 * 60 * 60;
        let bo = Visitor::new("bo").at(at(now.seconds() + number / 4 * DAY + number % 4));
        let text = change(
            "reports.create",
            json!({ "game": 1, "witness": null, "text": "x".repeat(16_384) }),
        );
        it.save(&bo, &text).await.unwrap();
    }
    let reports = it.ids("ada", "reports.list").await;
    assert_eq!(reports, (4..=28).collect::<Vec<_>>());
}

async fn worlds_do_not_see_each_other(it: Setup) {
    let there = Visitor::new("ada").in_world(&it.test_world);
    it.save(&there, &game("north", "Only a test"))
        .await
        .unwrap();
    assert_eq!(it.ids("ada", "games.list").await, [4, 1, 3]);
    let seen = it.read(&there, &list("games.list", &[])).await.unwrap();
    assert_eq!(ids(seen["items"].as_array().unwrap()), [4, 1, 3, 5]);
}

async fn a_world_knows_the_contract_that_it_was_made_for(it: Setup) {
    for world in [&World::Live, &it.test_world] {
        let made_for = it.app.made_for(world).await;
        assert_eq!(made_for, Ok(club::contract().hash()));
    }
}

async fn somebody_we_do_not_know_gets_nothing(it: Setup) {
    let stranger = Visitor::new("zed");
    let nobody = Err(DataError::Refused(Refusal::NotCurrent));
    assert_eq!(it.read(&stranger, &AppRead::Me).await, nobody);
    assert_eq!(it.read(&stranger, &list("games.list", &[])).await, nobody);
    assert_eq!(it.save(&stranger, &game("north", "Mine")).await, nobody);
    let roles = it.live.role(&World::Live, &person("zed")).await;
    assert_eq!(roles, Ok::<_, StoreError>(None));
}

/// Random numbers that are the same in every run with this seed (splitmix64).
struct Dice(u64);

impl Dice {
    fn below(&mut self, end: usize) -> usize {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut number = self.0;
        number = (number ^ (number >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        number = (number ^ (number >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        usize::try_from((number ^ (number >> 31)) % end as u64).unwrap()
    }

    fn one<T: Copy>(&mut self, of: &[T]) -> T {
        of[self.below(of.len())]
    }
}

const PEOPLE: [&str; 7] = ["ada", "bo", "cy", "dee", "eli", "nobody", "zed"];
const STATES: [&str; 3] = ["planned", "played", "lost"];
const ROLES: [&str; 3] = ["head", "player", "fan"];

fn some_read(dice: &mut Dice) -> AppRead {
    let id = (1 + dice.below(12)).to_string();
    let filters = [
        ("id", id.as_str()),
        ("club", dice.one(&["north", "south", "east"])),
        ("state", dice.one(&STATES)),
        ("day", dice.one(&["2026-12-20", "2026-12-24"])),
        ("referee", dice.one(&PEOPLE)),
        ("seats", dice.one(&["0", "7"])),
        ("is_open", dice.one(&["true", "false"])),
    ];
    let mut some: Vec<(&str, &str)> = filters.to_vec();
    some.retain(|_| dice.below(5) == 0);
    match dice.below(8) {
        0 => AppRead::Me,
        1 => list("members.list", &[]),
        2 => list("reports.list", &[("game", &id)]),
        3 => list("reports.list", &[]),
        4 => list("diary.list", &[]),
        5 => list("log.list", &[]),
        _ => list("games.list", &some),
    }
}

fn some_write(dice: &mut Dice, number: usize) -> AppWrite {
    let id = 1 + dice.below(12);
    let club = dice.one(&["north", "south", "east"]);
    let (from, to) = (dice.one(&STATES), dice.one(&STATES));
    let somebody = dice
        .one(&[json!(null), json!("bo"), json!("cy"), json!("zed")].each_ref())
        .clone();
    let day = dice
        .one(&[json!(null), json!("2026-12-20"), json!("2027-01-02")].each_ref())
        .clone();
    match dice.below(7) {
        0 => change(
            "games.create",
            json!({
                "club": club, "title": format!("Game '{number}' ă"), "day": day, "referee": somebody,
                "seats": dice.below(9), "is_open": dice.below(2) == 0,
            }),
        ),
        1 | 2 => state(id as u64, from, to),
        3 => change(
            "games.referee",
            json!({ "id": id, "from": null, "referee": somebody }),
        ),
        4 => change(
            "reports.create",
            json!({ "game": id, "witness": null, "text": "x".repeat(dice.below(3) * 6000) }),
        ),
        5 => change("diary.create", json!({ "text": format!("Day {number}") })),
        _ => role(1 + dice.below(6) as u64, dice.one(&ROLES), dice.one(&ROLES)),
    }
}

/// How many random requests had an answer, were refused by a rule, and met a changed value.
#[derive(Debug, Default)]
pub struct Compared {
    pub answered: usize,
    pub refused: usize,
    pub changed: usize,
}

/// The same random requests by random people to two stores with the same rows. Every answer has to be the same.
pub async fn compare(
    seed: u64,
    requests: usize,
    contract: &ContractName,
    one: &dyn AppStore,
    other: &dyn AppStore,
) -> Compared {
    let mut dice = Dice(seed);
    let mut compared = Compared::default();
    for number in 0..requests {
        let who = dice.one(&PEOPLE);
        // Every tenth form is one that was sent before, perhaps with other content.
        let form = if dice.below(10) == 0 {
            dice.below(number + 1)
        } else {
            number
        };
        // About 100 days in all, so the limits for a day are met and are over again.
        let now = school_time().plus(number as u64 * 8_640_000 / requests as u64);
        let from = Visitor::new(who).at(now).sends(&form.to_string()).arrive();
        let (asked, answers) = if dice.below(2) == 0 {
            let read = some_read(&mut dice);
            let one = one
                .read_app(&from, contract, &read, now)
                .await
                .map(Saved::Now);
            let other = other
                .read_app(&from, contract, &read, now)
                .await
                .map(Saved::Now);
            (format!("{read:?}"), (one, other))
        } else {
            let write = some_write(&mut dice, number);
            let one = one.save_app(&from, step(1), contract, &write, now).await;
            let other = other.save_app(&from, step(1), contract, &write, now).await;
            (format!("{write:?}"), (one, other))
        };
        assert_eq!(
            answers.0, answers.1,
            "seed {seed}, request {number}, {who}: {asked}"
        );
        match answers.0 {
            Ok(_) => compared.answered += 1,
            Err(DataError::Refused(_)) => compared.refused += 1,
            Err(DataError::Changed) => compared.changed += 1,
            Err(DataError::OtherContent) => {}
            Err(error) => panic!("seed {seed}, request {number}: {error}"),
        }
    }
    compared
}
