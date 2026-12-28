//! The statements of an app package. They are made once, at the start, from the names in its contract, which have only
//! `a-z` and `_` (`app::Word`) and stand in quotes. Everything else is a parameter. So a request can no more get into a
//! statement than in the rest of this crate, where each one is written by hand.

use std::collections::BTreeMap;
use std::sync::Arc;
use yours_core::access::Refusal;
use yours_core::app::{
    Asked, Contract, Does, Field, IdKind, Kind, List, PEOPLE, Roles, Row, Source, Step, Table,
    Word, Write, who_and_when,
};
use yours_core::formats::release::OperationName;
use yours_core::ids::PersonId;
use yours_core::ports::live::{DataError, StoreError};

pub struct AppSql {
    pub contract: Arc<Contract>,
    tables: BTreeMap<Word, OfTable>,
    lists: BTreeMap<OperationName, &'static str>,
    updates: BTreeMap<OperationName, &'static str>,
    /// How much a person has made lately: $1 is the person, $2 and $3 are the first and the last time that count.
    made: BTreeMap<OperationName, &'static str>,
    /// The same for the row that comes with a save.
    made_also: BTreeMap<OperationName, &'static str>,
    /// The roles of the people in $1.
    pub roles: &'static str,
}

/// $1 is an id as text, or the ids, or the new row.
#[derive(Clone, Copy)]
pub struct OfTable {
    /// The row with this id.
    pub one: &'static str,
    /// The rows with these ids.
    pub some: &'static str,
    /// The new row. Its answer is the id, or nothing if there is a row that it may not stand beside.
    pub insert: &'static str,
    /// Every row.
    pub all: &'static str,
    /// The rows of the package. Only for an empty database.
    pub fill: &'static str,
}

/// The contracts stay the same for as long as the program runs, so this is used up once for each.
fn fixed(sql: String) -> &'static str {
    Box::leak(sql.into_boxed_str())
}

fn name(table: &Word) -> String {
    format!(r#"app."{table}""#)
}

fn quoted<'a>(fields: impl Iterator<Item = &'a Word>) -> String {
    let fields: Vec<_> = fields.map(|field| format!(r#""{field}""#)).collect();
    fields.join(", ")
}

const fn id_type(id: IdKind) -> &'static str {
    match id {
        IdKind::Number => "bigint",
        IdKind::Word => "text",
    }
}

impl AppSql {
    pub fn new(contract: Arc<Contract>) -> Self {
        let tables = contract.tables.iter();
        let tables = tables.map(|(table, of)| (table.clone(), OfTable::new(table, of)));
        let lists = contract.reads.iter();
        let lists = lists.map(|(name, list)| (name.clone(), fixed(rows_of(&contract, list))));
        let scope = &contract.scope;
        let roles = format!(
            r#"SELECT to_jsonb(r) AS row FROM {} r WHERE "{}" = ANY ($1::text[])"#,
            name(&scope.table),
            scope.person
        );
        let (mut updates, mut made) = (BTreeMap::new(), BTreeMap::new());
        let mut made_also = BTreeMap::new();
        for (operation, write) in &contract.writes {
            match write.does {
                Does::Update { .. } => updates.insert(operation.clone(), update(&contract, write)),
                Does::Insert => {
                    let sql = made_by(&contract, &write.table, &write.set);
                    made.insert(operation.clone(), sql)
                }
            };
            if let Some(also) = &write.also {
                let sql = made_by(&contract, &also.table, &also.set);
                made_also.insert(operation.clone(), sql);
            }
        }
        Self {
            tables: tables.collect(),
            lists: lists.collect(),
            roles: fixed(roles),
            updates,
            made,
            made_also,
            contract,
        }
    }

    pub fn table(&self, table: &Word) -> Result<OfTable, StoreError> {
        let found = self.tables.get(table).copied();
        found.ok_or_else(|| super::damaged("a table is not in the contract"))
    }

    pub fn everybody(&self) -> Result<&'static str, StoreError> {
        let people = Word::new(PEOPLE).map_err(super::damaged)?;
        Ok(self.table(&people)?.all)
    }

    pub fn list(&self, asked: &Asked) -> Result<(&List, &'static str), DataError> {
        let list = self
            .contract
            .list(asked)
            .zip(self.lists.get(asked.operation()));
        let (list, sql) = list.ok_or(DataError::Refused(Refusal::OperationNotAllowed))?;
        Ok((list, sql))
    }

    pub fn write(&self, asked: &Asked) -> Result<&Write, DataError> {
        let write = self.contract.write(asked);
        write.ok_or(DataError::Refused(Refusal::OperationNotAllowed))
    }

    pub fn update(&self, asked: &Asked) -> Result<&'static str, StoreError> {
        let sql = self.updates.get(asked.operation()).copied();
        sql.ok_or_else(|| super::damaged("a save is no update"))
    }

    pub fn made(&self, asked: &Asked) -> Result<&'static str, StoreError> {
        let sql = self.made.get(asked.operation()).copied();
        sql.ok_or_else(|| super::damaged("a save is no insert"))
    }

    pub fn made_also(&self, asked: &Asked) -> Result<&'static str, StoreError> {
        let sql = self.made_also.get(asked.operation()).copied();
        sql.ok_or_else(|| super::damaged("no row comes with this save"))
    }

    /// The empty tables, in a schema of their own: an app can have a table `access` too, and it is not ours.
    pub fn empty_tables(&self) -> &'static str {
        let tables = self.contract.tables.iter();
        let tables = tables.map(|(table, of)| empty_table(&self.contract, table, of));
        let schema = format!("CREATE SCHEMA app;\n{}", made_for(&self.contract));
        fixed([schema].into_iter().chain(tables).collect())
    }

    /// After the rows are in: which row leads where, what is there once, and the next numbers.
    pub fn after_the_rows(&self) -> &'static str {
        let mut sql = String::new();
        for (table, of) in &self.contract.tables {
            sql += &rules_of(table, of);
            let table = name(table);
            if of.id == IdKind::Number {
                sql += &format!(
                    "SELECT setval(pg_get_serial_sequence('{table}', 'id'), \
                     coalesce(max(id), 1), max(id) IS NOT NULL) FROM {table};\n"
                );
            }
        }
        fixed(sql)
    }
}

fn empty_table(contract: &Contract, table: &Word, of: &Table) -> String {
    let fields = of.fields.iter();
    let fields = fields.map(|(field, of)| column(contract, field, of));
    let id = match of.id {
        IdKind::Number => "id bigint GENERATED BY DEFAULT AS IDENTITY PRIMARY KEY",
        IdKind::Word => "id text PRIMARY KEY",
    };
    let columns: Vec<_> = [id.to_owned()].into_iter().chain(fields).collect();
    format!("CREATE TABLE {} ({});\n", name(table), columns.join(", "))
}

fn column(contract: &Contract, field: &Word, of: &Field) -> String {
    let kind = column_type(contract, &of.kind);
    let null = if of.optional { "" } else { " NOT NULL" };
    format!(r#""{field}" {kind}{null}"#)
}

/// Which contract the tables have. A hash has only 0-9 and a-f.
fn made_for(contract: &Contract) -> String {
    let hash = contract.hash();
    format!("COMMENT ON SCHEMA app IS '{hash}';\n")
}

/// Which row leads where, and what is there once.
fn rules_of(table: &Word, of: &Table) -> String {
    let fields = of.fields.iter();
    let leads = fields.map(|(field, of)| leads_to(table, field, of));
    let once = of.unique.iter().map(|together| {
        let fields = quoted(together.iter());
        format!("ALTER TABLE {} ADD UNIQUE ({fields});\n", name(table))
    });
    leads.chain(once).collect()
}

fn leads_to(table: &Word, field: &Word, of: &Field) -> String {
    let Some(to) = of.kind.leads_to() else {
        return String::new();
    };
    let (table, to) = (name(table), name(to));
    format!(
        "ALTER TABLE {table} ADD FOREIGN KEY (\"{field}\") REFERENCES {to} (id);\n\
         CREATE INDEX ON {table} (\"{field}\");\n"
    )
}

/// Held by a read before its first look, so that the tables stay as they are until it is over.
pub fn hold_tables(contract: &Contract) -> &'static str {
    let table = name(&contract.scope.table);
    fixed(format!("LOCK TABLE {table} IN ACCESS SHARE MODE"))
}

/// From the tables of one contract to those of the next. No value changes.
pub fn change(step: Step<'_>) -> &'static str {
    // First, or a read that has begun could meet half of it.
    let first = name(&step.old.scope.table);
    let mut sql = format!("LOCK TABLE {first} IN ACCESS EXCLUSIVE MODE;\n");
    let is_new = |table: &Word| step.old.table(table).is_none();
    let tables = || step.new.tables.iter();
    for (table, of) in tables().filter(|(table, _)| is_new(table)) {
        sql += &empty_table(step.new, table, of);
    }
    for (table, of) in tables().filter(|(table, _)| is_new(table)) {
        sql += &rules_of(table, of);
    }
    for (table, of) in tables().filter(|(table, _)| !is_new(table)) {
        let its = name(table);
        for (old, new) in step.renamed(table) {
            sql += &format!("ALTER TABLE {its} RENAME COLUMN \"{old}\" TO \"{new}\";\n");
        }
        for field in step.added(table) {
            if let Some(of) = of.fields.get(field) {
                let column = column(step.new, field, of);
                sql += &format!("ALTER TABLE {its} ADD COLUMN {column};\n");
                sql += &leads_to(table, field, of);
            }
        }
    }
    fixed(sql + &made_for(step.new))
}

fn column_type(contract: &Contract, kind: &Kind) -> &'static str {
    match kind {
        Kind::Text { .. } | Kind::Day | Kind::Time | Kind::OneOf(_) => "text",
        Kind::Whole { .. } => "bigint",
        Kind::YesNo => "boolean",
        Kind::Ref(to) => id_type(contract.ids_of(to)),
    }
}

impl OfTable {
    fn new(table: &Word, of: &Table) -> Self {
        let (kind, fields) = (id_type(of.id), quoted(of.fields.keys()));
        let table = name(table);
        Self {
            one: fixed(format!(
                "SELECT to_jsonb(r) AS row FROM {table} r WHERE id = $1::text::{kind}"
            )),
            some: fixed(format!(
                "SELECT to_jsonb(r) AS row FROM {table} r WHERE id = ANY ($1::text[]::{kind}[])"
            )),
            all: fixed(format!("SELECT to_jsonb(r) AS row FROM {table} r")),
            insert: fixed(format!(
                "INSERT INTO {table} ({fields})
                 SELECT {fields} FROM jsonb_populate_record(NULL::{table}, $1::jsonb)
                 ON CONFLICT DO NOTHING RETURNING to_jsonb(id) AS id"
            )),
            fill: fixed(format!(
                "INSERT INTO {table} SELECT * FROM jsonb_populate_recordset(NULL::{table}, $1::jsonb)"
            )),
        }
    }
}

/// How much text is in these fields of `r`, in bytes of UTF-8.
fn size<'a>(table: &Table, fields: impl Iterator<Item = &'a Word>) -> String {
    let is_text = |field: &&Word| {
        let kind = table.fields.get(*field).map(|field| &field.kind);
        matches!(kind, Some(Kind::Text { .. }))
    };
    let sizes = fields.filter(is_text);
    let sizes = sizes.map(|field| format!(r#" + coalesce(octet_length(r."{field}"), 0)"#));
    format!("(0{})::bigint", sizes.collect::<String>())
}

/// First one parameter for each field that gives a right, in the order of `List::reach`, then one for each filter, then
/// the most rows and the most text. It brings the newest rows and ends with the first one that doesn't fit.
fn rows_of(contract: &Contract, list: &List) -> String {
    let Some(table) = contract.table(&list.from) else {
        return String::new();
    };
    let mut next = 0;
    let mut parameter = || {
        next += 1;
        next
    };
    let reach = list.rights().into_iter().map(|field| {
        let number = parameter();
        format!(r#"r."{field}" = ANY (${number}::text[])"#)
    });
    let reach = reach.collect::<Vec<_>>().join(" OR ");
    let filters = list.filters.iter().map(|field| {
        let number = parameter();
        let kind = match table.fields.get(field) {
            Some(field) => column_type(contract, &field.kind),
            None => id_type(table.id),
        };
        format!(r#" AND (${number}::text IS NULL OR r."{field}" = ${number}::text::{kind})"#)
    });
    let filters: String = filters.collect();
    let (rows, text) = (parameter(), parameter());
    let (from, size) = (name(&list.from), size(table, list.show.iter()));
    format!(
        "SELECT row FROM (
             SELECT row, id, sum(size) OVER (ORDER BY id DESC) - size AS before FROM (
                 SELECT to_jsonb(r) AS row, r.id, {size} AS size FROM {from} r
                 WHERE ({reach}){filters} ORDER BY r.id DESC LIMIT ${rows}
             ) AS newest
         ) AS added_up
         WHERE before <= ${text}::bigint ORDER BY id DESC"
    )
}

/// $1 is the id, $2 has the new values.
fn update(contract: &Contract, write: &Write) -> &'static str {
    let table = name(&write.table);
    let fields = write.input.iter().chain(write.set.keys());
    let set = fields.map(|field| format!(r#""{field}" = n."{field}""#));
    let set = set.collect::<Vec<_>>().join(", ");
    let kind = id_type(contract.ids_of(&write.table));
    fixed(format!(
        "UPDATE {table} r SET {set} FROM jsonb_populate_record(NULL::{table}, $2::jsonb) n
         WHERE r.id = $1::text::{kind}"
    ))
}

fn made_by(contract: &Contract, table: &Word, set: &BTreeMap<Word, Source>) -> &'static str {
    let from = name(table);
    let found = who_and_when(set).zip(contract.table(table));
    let Some(((who, when), table)) = found else {
        return "";
    };
    let size = size(table, table.fields.keys());
    fixed(format!(
        r#"SELECT count(*) AS count, coalesce(sum({size}), 0)::bigint AS size FROM {from} r
         WHERE r."{who}" = $1::text AND r."{when}" COLLATE "C" BETWEEN $2::text AND $3::text"#
    ))
}

/// The parameters of `rows_of` for this person: whom they see, and what they ask for.
pub fn parameters(
    list: &List,
    person: &PersonId,
    roles: &Roles,
    asked: &Row,
) -> (Vec<Vec<String>>, Vec<Option<String>>) {
    let reach = list.reach(person, roles).into_iter();
    let filters = list.filters.iter();
    let filters = filters.map(|field| asked.get(field.as_str()).map(as_text));
    (reach.map(|reach| reach.values).collect(), filters.collect())
}

/// An id or a filter, as its parameter has it.
pub fn as_text(value: &serde_json::Value) -> String {
    value
        .as_str()
        .map_or_else(|| value.to_string(), str::to_owned)
}
