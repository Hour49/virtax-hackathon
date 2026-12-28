//! The data of an app package on Postgres: what its contract says, with the gate, the access rows, the small records and
//! the repeated saves of `v1` (spec 10).

mod fill;
mod sql;

pub use fill::{AppSeed, fill, fill_machine};
use sql::AppSql;

use crate::v1::access;
use crate::v1::extras;
use crate::v1::migrate::record;
pub(crate) use crate::v1::pool::damaged;
use crate::v1::pool::{Param, Tx, get, number};
use crate::v1::release::{hold_gate, live_release};
use crate::v1::repeats::{Claimed, Name};
use serde_json::{Value, json};
use sql::{as_text, parameters};
use std::collections::BTreeMap;
use yours_core::access::{Arrived, Refusal, Role, Trial};
use yours_core::app::{
    AppRead, AppWrite, Asked, Contracts, Facts, New, NotDone, PEOPLE, Plan, Roles, Row, Save, Way,
    Word,
};
use yours_core::formats::class_app_v1::{MOST_LIST_TEXT, Read, SENDER_SECONDS, Write as Record};
use yours_core::formats::release::{ContractName, Migration};
use yours_core::ids::{Hash, PersonId, SaveStep};
use yours_core::ports::live::{DataError, Gate, Saved, StoreError};
use yours_core::time::{TextTime, Time};

const AGAINST_THE_RULES: DataError = DataError::Refused(Refusal::AppRule);
const NOT_THERE: DataError = DataError::Refused(Refusal::OperationNotAllowed);
/// After the gate and the person's row, so a save that waits here holds nobody up but other saves.
const ONE_BY_ONE: &str = "SELECT pg_advisory_xact_lock(hashtext('app'), hashtext('saves'))";

fn row_of(row: &tokio_postgres::Row) -> Result<Row, StoreError> {
    serde_json::from_value(get(row, "row")?).map_err(|_| damaged("a row is no object"))
}

async fn rows(tx: &Tx, sql: &'static str, params: &[Param<'_>]) -> Result<Vec<Row>, StoreError> {
    let rows = tx.rows("rows of the app", sql, params).await?;
    rows.iter().map(row_of).collect()
}

async fn some(tx: &Tx, app: &AppSql, table: &Word, ids: &[Value]) -> Result<Vec<Row>, StoreError> {
    let ids: Vec<String> = ids.iter().map(as_text).collect();
    rows(tx, app.table(table)?.some, &[&ids]).await
}

async fn roles(tx: &Tx, app: &AppSql, people: &[String]) -> Result<Roles, StoreError> {
    let rows = rows(tx, app.roles, &[&people]).await?;
    Ok(Roles::of(&app.contract.scope, &rows))
}

fn people() -> Result<Word, StoreError> {
    Word::new(PEOPLE).map_err(damaged)
}

/// The app with all its contracts, and the statements for the tables of each.
pub(crate) struct Apps {
    contracts: Contracts,
    /// In their order.
    sql: Vec<AppSql>,
    /// From each to the next one.
    changes: Vec<&'static str>,
    hold: &'static str,
}

/// What a request finds: the tables with their contract.
pub(crate) struct Tables<'a> {
    app: &'a AppSql,
    contracts: &'a Contracts,
    place: usize,
}

impl Tables<'_> {
    /// Refused like an address that we don't have, if the tables are older than what is asked for.
    fn way(&self, asked: &ContractName) -> Result<Way<'_>, DataError> {
        let way = self.contracts.way(asked, self.place);
        way.ok_or(NOT_THERE)
    }
}

impl Apps {
    pub fn new(contracts: Contracts) -> Self {
        Self {
            sql: contracts.all().cloned().map(AppSql::new).collect(),
            changes: contracts.steps().map(sql::change).collect(),
            hold: sql::hold_tables(contracts.first()),
            contracts,
        }
    }

    /// For a transaction that holds the gate, so nobody changes the tables meanwhile.
    async fn tables(&self, tx: &Tx) -> Result<Tables<'_>, StoreError> {
        // With one contract, the start has compared it, and nothing changes the tables.
        let place = if self.changes.is_empty() {
            Some(0)
        } else {
            self.contracts.place(&made_for(tx).await?)
        };
        let found = place.and_then(|place| Some((place, self.sql.get(place)?)));
        let found = found.ok_or_else(|| damaged("we don't have the contract of the tables"))?;
        let (place, app) = found;
        Ok(Tables {
            app,
            contracts: &self.contracts,
            place,
        })
    }

    /// For a transaction that only reads. It has to be its first statement: what it sees is from the moment of the next
    /// one, when a change of the tables is over.
    async fn tables_for_a_read(&self, tx: &Tx) -> Result<Tables<'_>, StoreError> {
        if !self.changes.is_empty() {
            tx.batch("hold the tables", self.hold).await?;
        }
        self.tables(tx).await
    }

    /// The next contract, if this migration names it. In a transaction that the caller ends.
    pub async fn change(&self, tx: &Tx, migration: &Migration) -> Result<(), StoreError> {
        let id = migration.id.as_str();
        let place = self.contracts.place(&migration.sha256);
        let change = place.and_then(|place| place.checked_sub(1));
        let change = change.and_then(|before| Some((before, *self.changes.get(before)?)));
        let (before, change) = change.ok_or_else(|| StoreError::Refused {
            why: format!("migration {id}: we have no next contract with this hash"),
        })?;
        record(tx, id, &migration.sha256).await?;
        if self.contracts.place(&made_for(tx).await?) != Some(before) {
            return Err(StoreError::Refused {
                why: format!(
                    "migration {id}: the tables have another contract than the one before"
                ),
            });
        }
        tx.batch_change("the next contract", change).await
    }
}

/// The contract that the tables have now, as `empty_tables` or a change of ours wrote it down.
pub(crate) async fn made_for(tx: &Tx) -> Result<Hash, StoreError> {
    let sql = "SELECT obj_description('app'::regnamespace, 'pg_namespace') AS contract";
    let row = tx.row("the contract of the tables", sql, &[]).await?;
    let row = row.ok_or_else(|| damaged("the tables have no contract"))?;
    let hash: Option<String> = get(&row, "contract")?;
    let hash = hash.ok_or_else(|| damaged("the tables name no contract"))?;
    Hash::new(hash).map_err(damaged)
}

/// What this person is. `None`: nobody has this ID.
pub(crate) async fn role(
    tx: &Tx,
    apps: &Apps,
    person: &PersonId,
) -> Result<Option<Role>, StoreError> {
    let app = apps.tables_for_a_read(tx).await?.app;
    let person = person.as_str().to_owned();
    if some(tx, app, &people()?, &[person.clone().into()])
        .await?
        .is_empty()
    {
        return Ok(None);
    }
    let roles = roles(tx, app, std::slice::from_ref(&person)).await?;
    Ok(Some(Role::of(&roles.words(&person))))
}

/// Everybody in the app. An error says nothing about whom it is about.
pub(crate) async fn names(tx: &Tx, apps: &Apps) -> Result<BTreeMap<PersonId, String>, StoreError> {
    let app = apps.tables_for_a_read(tx).await?.app;
    let people = rows(tx, app.everybody()?, &[]).await?;
    if people.is_empty() {
        return Err(damaged("there is nobody in the app"));
    }
    let text = |row: &Row, field: &str| {
        let text = row.get(field).and_then(Value::as_str).map(str::to_owned);
        text.ok_or_else(|| damaged("a person has no ID or no name"))
    };
    let names = people.iter().map(|row| {
        let id = PersonId::new(text(row, "id")?);
        Ok((
            id.map_err(|_| damaged("a person has an ID that is none"))?,
            text(row, "name")?,
        ))
    });
    names.collect()
}

pub(crate) async fn read(
    tx: &Tx,
    apps: &Apps,
    from: &Arrived,
    contract: &ContractName,
    asked: &AppRead,
    now: Time,
) -> Result<Value, DataError> {
    let tables = apps.tables_for_a_read(tx).await?;
    let person = from.person();
    let access = access::look(tx, person).await?;
    let access = access.ok_or(DataError::Refused(Refusal::NotCurrent))?;
    let live = live_release(tx).await?;
    let admitted = from
        .admit(&access, &live, now)
        .map_err(DataError::Refused)?;
    let (app, way) = (tables.app, tables.way(contract)?);
    let read = way.read(asked).ok_or(NOT_THERE)?;
    let answer = match &read {
        AppRead::Me => me(tx, app, person, now).await?,
        AppRead::List(asked) => list(tx, app, person, asked).await?,
        AppRead::Extra(extra) => {
            let may = admitted.may_read(&Read::Extra(extra.clone()));
            may.map_err(DataError::Refused)?;
            let trial = access.stored_trial().filter(|_| admitted.is_trial());
            match extras::find(tx, person, extra, trial).await? {
                Some(value) => json!({ "found": true, "value": value }),
                None => json!({ "found": false }),
            }
        }
    };
    Ok(way.read_answer(asked, answer))
}

async fn me(tx: &Tx, app: &AppSql, person: &PersonId, now: Time) -> Result<Value, DataError> {
    let id = person.as_str().to_owned();
    let mut own = some(tx, app, &people()?, &[id.clone().into()]).await?;
    let own = own.pop().ok_or(AGAINST_THE_RULES)?;
    let roles = roles(tx, app, std::slice::from_ref(&id)).await?;
    let groups: Vec<Value> = roles.all(&id).map(|(group, _)| group.into()).collect();
    let table = app.contract.groups();
    let table = table.ok_or_else(|| damaged("the contract has no groups"))?;
    let groups = some(tx, app, table, &groups).await?;
    Ok(app.contract.me(&own, &groups, &roles, now))
}

async fn list(tx: &Tx, app: &AppSql, person: &PersonId, asked: &Asked) -> Result<Value, DataError> {
    let (list, sql) = app.list(asked)?;
    let roles = roles(tx, app, &[person.as_str().to_owned()]).await?;
    let (reach, filters) = parameters(list, person, &roles, asked.values());
    // One more than fits, to see that there are too many.
    let most_rows = number(list.most_rows() as u64 + 1)?;
    let most_text = number(MOST_LIST_TEXT as u64)?;
    let mut params: Vec<Param<'_>> = Vec::new();
    params.extend(reach.iter().map(|values| values as Param<'_>));
    params.extend(filters.iter().map(|value| value as Param<'_>));
    params.extend([&most_rows as Param<'_>, &most_text]);
    let found = rows(tx, sql, &params).await?;
    let kept = list.cut(&app.contract, found);
    let kept = kept.map_err(|_| AGAINST_THE_RULES)?;
    let mut others = BTreeMap::new();
    for (field, table, ids) in list.looks_up(&app.contract, &kept) {
        others.insert(field, some(tx, app, &table, &ids).await?);
    }
    Ok(list.answer(&kept, &others))
}

/// A save as the version sent it.
pub(crate) struct Sent<'a> {
    pub step: SaveStep,
    pub contract: &'a ContractName,
    pub write: &'a AppWrite,
}

/// The order of the steps is the one of `v1::saves`.
pub(crate) async fn save(
    tx: &Tx,
    apps: &Apps,
    from: &Arrived,
    sent: Sent<'_>,
    now: Time,
) -> Result<Saved, DataError> {
    if hold_gate(tx).await? == Gate::Closed {
        return Err(DataError::GateClosed);
    }
    let person = from.person();
    let access = access::keep(tx, person).await?;
    let access = access.ok_or(DataError::Refused(Refusal::NotCurrent))?;
    let live = live_release(tx).await?;
    let admitted = from
        .admit(&access, &live, now)
        .map_err(DataError::Refused)?;
    let tables = apps.tables(tx).await?;
    let (app, way) = (tables.app, tables.way(sent.contract)?);
    let write = &way.write(sent.write).ok_or(NOT_THERE)?;
    let facts = match write {
        AppWrite::Change(asked) => {
            admitted.may_change_the_app().map_err(DataError::Refused)?;
            tx.run("wait for other saves", ONE_BY_ONE, &[]).await?;
            allowed(tx, app, asked, person, now).await?
        }
        AppWrite::PutExtra(extra, value) => {
            let record = Record::PutExtra(extra.clone(), value.clone());
            admitted.may_write(&record).map_err(DataError::Refused)?;
            Facts::default()
        }
        AppWrite::DeleteExtra(extra) => {
            let record = Record::DeleteExtra(extra.clone());
            admitted.may_write(&record).map_err(DataError::Refused)?;
            Facts::default()
        }
    };

    let name = Name::of_app(from, sent.step, way.content(sent.write));
    if let Claimed::Before(answer) = name.claim(tx).await? {
        return Ok(Saved::Before(answer));
    }

    // From here on, the rules that this save itself can change.
    let trial = access.stored_trial().filter(|_| admitted.is_trial());
    let (status, answer) = match write {
        AppWrite::Change(asked) => change(tx, app, asked, &facts, person, now).await?,
        AppWrite::PutExtra(..) | AppWrite::DeleteExtra(_) => {
            small_record(tx, person, write, trial).await?
        }
    };
    let answer = way.saved_answer(sent.write, answer);
    name.store(tx, status, &answer, now).await?;
    name.forget_old(tx, now).await?;
    Ok(Saved::Now(answer))
}

async fn small_record(
    tx: &Tx,
    person: &PersonId,
    write: &AppWrite,
    trial: Option<&Trial>,
) -> Result<(i32, Value), DataError> {
    match write {
        AppWrite::PutExtra(extra, value) => {
            let value = value.as_json();
            // Postgres can't store the character U+0000, and sending it again would never help.
            let holds_nul = crate::v1::saves::json_holds_nul(value);
            if holds_nul || !extras::put(tx, person, extra, value, trial).await? {
                return Err(AGAINST_THE_RULES);
            }
            Ok((200, json!({ "value": value })))
        }
        AppWrite::DeleteExtra(extra) => {
            extras::delete(tx, person, extra, trial).await?;
            Ok((204, Value::Null))
        }
        AppWrite::Change(_) => Err(DataError::Refused(Refusal::OperationNotAllowed)),
    }
}

/// Line 7 of the decision, and the rows that it was decided on. They stay as they are until this save has ended.
async fn allowed(
    tx: &Tx,
    app: &AppSql,
    asked: &Asked,
    person: &PersonId,
    now: Time,
) -> Result<Facts, DataError> {
    let write = app.write(asked)?;
    let needs = app.contract.needs(write, asked, person);
    let mut facts = Facts {
        roles: roles(tx, app, &needs.people).await?,
        ..Facts::default()
    };
    if let Some((table, id)) = &needs.row {
        let sql = app.table(table)?.one;
        facts.row = rows(tx, sql, &[&as_text(id)]).await?.pop();
    }
    for (field, table, id) in &needs.refs {
        let sql = app.table(table)?.one;
        let found = rows(tx, sql, &[&as_text(id)]).await?.pop();
        facts.refs.extend(found.map(|row| (field.clone(), row)));
    }
    let save = Save {
        asked,
        facts: &facts,
        person,
        now,
    };
    if needs.are_met(&facts) && write.is_allowed(save) {
        Ok(facts)
    } else {
        Err(AGAINST_THE_RULES)
    }
}

fn why_not(not_done: NotDone) -> DataError {
    match not_done {
        NotDone::AgainstTheRules => AGAINST_THE_RULES,
        NotDone::Changed => DataError::Changed,
    }
}

/// The change with its status and answer.
async fn change(
    tx: &Tx,
    app: &AppSql,
    asked: &Asked,
    facts: &Facts,
    person: &PersonId,
    now: Time,
) -> Result<(i32, Value), DataError> {
    let write = app.write(asked)?;
    let save = Save {
        asked,
        facts,
        person,
        now,
    };
    let plan = write.plan(&app.contract, save);
    let plan = plan.map_err(why_not)?;
    let (status, row) = match plan {
        Plan::Insert(new) => {
            check_lately(tx, app.made(asked)?, person, &new, now).await?;
            (201, insert(tx, app, new).await?)
        }
        Plan::Update { id, fields, .. } => {
            let values = Value::Object(fields.clone());
            let sql = app.update(asked)?;
            let params: [Param<'_>; 2] = [&as_text(&id), &values];
            if tx.run("change a row", sql, &params).await? != 1 {
                return Err(damaged("the row is gone that was there before").into());
            }
            let mut row = facts.row.clone().unwrap_or_default();
            row.extend(fields);
            (200, row)
        }
    };
    let also = write.also(&app.contract, save, &row);
    if let Some(also) = also.map_err(why_not)? {
        check_lately(tx, app.made_also(asked)?, person, &also, now).await?;
        insert(tx, app, also).await?;
    }
    Ok((status, Value::Object(row)))
}

/// The row with its new id. Without one, there is a row that it may not stand beside.
async fn insert(tx: &Tx, app: &AppSql, new: New) -> Result<Row, DataError> {
    let New { table, mut row, .. } = new;
    let values = Value::Object(row.clone());
    let new = tx
        .row("a new row", app.table(&table)?.insert, &[&values])
        .await?;
    let new = new.ok_or(AGAINST_THE_RULES)?;
    row.insert("id".to_owned(), get(&new, "id")?);
    Ok(row)
}

/// May this person make one more row in this table? Saves run one after the other, so nobody makes one meanwhile.
async fn check_lately(
    tx: &Tx,
    sql: &'static str,
    person: &PersonId,
    new: &New,
    now: Time,
) -> Result<(), DataError> {
    // Whole seconds, so the oldest that still counts is one second younger than the limit.
    let since = now.seconds().saturating_sub(SENDER_SECONDS - 1);
    let since = Time::from_seconds(since).map_err(damaged)?;
    let (since, now) = (String::from(TextTime(since)), String::from(TextTime(now)));
    let params: [Param<'_>; 3] = [&person.as_str(), &since, &now];
    let row = tx.row("what was made lately", sql, &params).await?;
    let row = row.ok_or_else(|| damaged("a count has no row"))?;
    let count = |column| usize::try_from(get::<i64>(&row, column)?).map_err(damaged);
    if new.has_room((count("count")?, count("size")?)) {
        Ok(())
    } else {
        Err(AGAINST_THE_RULES)
    }
}
