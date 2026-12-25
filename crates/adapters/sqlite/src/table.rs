//! One table for each kind of record. The fields we look up or decide by have a column of their
//! own, and the rest is JSON.

use crate::failed;
use rusqlite::types::Value as Cell;
use rusqlite::{Connection, OptionalExtension, Row, params_from_iter};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value};
use yours_core::ports::ledger::LedgerError;

/// Its SQL is written out by the macro below, so data can reach it only as a parameter.
pub struct Table {
    pub name: &'static str,
    /// The first one is the key.
    columns: &'static [&'static str],
    insert: &'static str,
    put: &'static str,
    get: &'static str,
    all: &'static str,
}

macro_rules! table {
    ($name:literal, $key:literal $(, $column:literal)*) => {
        Table {
            name: $name,
            columns: &[$key $(, $column)*],
            insert: concat!(table!(@insert $name, $key $(, $column)*), " DO NOTHING"),
            put: concat!(
                table!(@insert $name, $key $(, $column)*),
                " DO UPDATE SET ", $("\"", $column, "\" = excluded.\"", $column, "\", ",)*
                "rest = excluded.rest"
            ),
            get: concat!(table!(@select $name, $key $(, $column)*), " WHERE \"", $key, "\" = ?"),
            all: concat!(table!(@select $name, $key $(, $column)*), " ORDER BY place"),
        }
    };
    (@insert $name:literal, $key:literal $(, $column:literal)*) => {
        concat!(
            "INSERT INTO ", $name, " (\"", $key, "\", ", $("\"", $column, "\", ",)* "rest)",
            " VALUES (?, ", $(table!(@one $column),)* "?) ON CONFLICT (\"", $key, "\")"
        )
    };
    (@select $name:literal, $key:literal $(, $column:literal)*) => {
        concat!("SELECT \"", $key, "\", ", $("\"", $column, "\", ",)* "rest FROM ", $name)
    };
    (@one $column:literal) => { "?, " };
}

pub const MACHINES: Table = table!("machines", "id", "state", "operation");
pub const BASES: Table = table!("bases", "release", "point");
pub const VERSIONS: Table = table!("versions", "id", "state", "sharing");
pub const APPROVALS: Table = table!("approvals", "build", "by", "at", "taken_back");
pub const SHARED_WISHES: Table = table!("shared_wishes", "family");
pub const UPDATES: Table = table!("updates", "id", "state");
pub const OPERATIONS: Table = table!("operations", "id", "kind", "state");

/// Names the one state that is left out, for the same reason as in `OPEN`: a damaged state is an error, and
/// no machine that may still run is forgotten.
///
/// It walks over all rows and reads only those that it gives back. An index would save the walk (about 1 ms
/// for 10,000 rows) and would be a new format of the file.
pub const THERE: &str = r#"SELECT id, state, operation, rest FROM machines
    WHERE state <> 'gone' ORDER BY place"#;

/// Names what is finished, not what is open: a damaged state then shows up as an error, and the work
/// is not forgotten.
pub const OPEN: &str = r#"SELECT id, kind, state, rest FROM operations
    WHERE state NOT IN ('done', 'undone') ORDER BY place"#;

/// A record as its table keeps it: the columns, then the rest.
pub struct Cells(Vec<Cell>);

fn sql(error: rusqlite::Error) -> LedgerError {
    failed(error)
}

impl Table {
    /// It reads the cells again before anyone stores them: a row that can be written and not read
    /// would be lost, and would make its whole list an error.
    pub fn cells<T>(&self, record: &T) -> Result<Cells, LedgerError>
    where
        T: Serialize + DeserializeOwned,
    {
        let whole = serde_json::to_value(record).map_err(failed)?;
        let Value::Object(mut rest) = whole.clone() else {
            return Err(failed(format!("{}: not an object", self.name)));
        };
        let mut cells = Vec::new();
        for column in self.columns {
            let value = rest.remove(*column);
            let cell = match value {
                Some(Value::String(text)) => Some(Cell::Text(text)),
                Some(Value::Number(number)) => number.as_i64().map(Cell::Integer),
                Some(Value::Null) => Some(Cell::Null),
                None | Some(Value::Bool(_) | Value::Array(_) | Value::Object(_)) => None,
            };
            let what = || failed(format!("{}.{column} does not fit its column", self.name));
            cells.push(cell.ok_or_else(what)?);
        }
        cells.push(Cell::Text(Value::Object(rest).to_string()));
        match self.decode::<T>(cells.clone()) {
            Ok((_, again)) if again == whole => Ok(Cells(cells)),
            Ok(_) => Err(failed(format!("{}: it would change on the way", self.name))),
            Err(why) => Err(failed(format!("{}: not stored: {why}", self.name))),
        }
    }

    /// `false`: the key is there already, and nothing changed.
    pub fn insert(&self, on: &Connection, cells: &Cells) -> Result<bool, LedgerError> {
        let added = on.execute(self.insert, params_from_iter(&cells.0));
        Ok(added.map_err(sql)? == 1)
    }

    /// Adds the row, or replaces it where it stands.
    pub fn put(&self, on: &Connection, cells: &Cells) -> Result<(), LedgerError> {
        let params = params_from_iter(&cells.0);
        on.execute(self.put, params).map_err(sql)?;
        Ok(())
    }

    pub fn get<T>(&self, on: &Connection, key: &str) -> Result<Option<T>, LedgerError>
    where
        T: Serialize + DeserializeOwned,
    {
        let row = on.query_row(self.get, [key], |row| Ok(self.read(row)));
        row.optional().map_err(sql)?.transpose()
    }

    /// Oldest first. One damaged row is an error for the whole list: a list without it would say
    /// that it does not exist.
    pub fn all<T>(&self, on: &Connection) -> Result<Vec<T>, LedgerError>
    where
        T: Serialize + DeserializeOwned,
    {
        self.list(on, self.all)
    }

    pub fn list<T>(&self, on: &Connection, select: &'static str) -> Result<Vec<T>, LedgerError>
    where
        T: Serialize + DeserializeOwned,
    {
        let mut statement = on.prepare(select).map_err(sql)?;
        let rows = statement.query_map([], |row| Ok(self.read(row)));
        rows.map_err(sql)?.map(|row| row.map_err(sql)?).collect()
    }

    fn read<T>(&self, row: &Row<'_>) -> Result<T, LedgerError>
    where
        T: Serialize + DeserializeOwned,
    {
        let key: String = row
            .get(0)
            .unwrap_or_else(|_| "without a readable key".to_owned());
        let cells: Result<Vec<Cell>, _> = (0..=self.columns.len()).map(|at| row.get(at)).collect();
        let read = cells
            .map_err(|_| "a column cannot be read".to_owned())
            .and_then(|cells| self.decode(cells));
        read.map(|(record, _)| record)
            .map_err(|why| LedgerError::Damaged {
                why: format!("{}, row {key}: {why}", self.name),
            })
    }

    /// The record, also as JSON. The reason names the field and never its content, which can be a
    /// person's own words.
    fn decode<T>(&self, mut cells: Vec<Cell>) -> Result<(T, Value), String>
    where
        T: Serialize + DeserializeOwned,
    {
        let Some(Cell::Text(rest)) = cells.pop() else {
            return Err("rest is not text".to_owned());
        };
        let mut record: Map<String, Value> =
            serde_json::from_str(&rest).map_err(|_| "rest is not a JSON object we can read")?;
        for (column, cell) in self.columns.iter().zip(cells) {
            let value = match cell {
                Cell::Text(text) => Value::String(text),
                Cell::Integer(number) => number.into(),
                Cell::Null => Value::Null,
                Cell::Real(_) | Cell::Blob(_) => {
                    return Err(format!("{column} has the wrong type"));
                }
            };
            if record.insert((*column).to_owned(), value).is_some() {
                return Err(format!("{column} is there twice"));
            }
        }
        let record = Value::Object(record);
        let read = T::deserialize(&record).map_err(|_| "a field does not fit its type")?;
        // A lost optional field would read as "none", which is an answer and not a gap.
        match serde_json::to_value(&read) {
            Ok(again) if again == record => Ok((read, record)),
            Ok(_) | Err(_) => Err("a field is missing or unknown".to_owned()),
        }
    }
}
