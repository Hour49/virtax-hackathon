//! `contract.json` as its owner writes it (`docs/specs/10-contract-format.md`). `Contract::read` is the only way to one,
//! so a contract that exists has passed every rule in `check`.

use super::check::{BadContract, check};
use super::field::{Field, IdKind};
use crate::formats::FormatOne;
use crate::formats::release::{ContractVersion, OperationName};
use crate::ids::Hash;
use crate::text::{Invalid, checked_text};
use serde::de::{Error as _, MapAccess, Visitor};
use serde::{Deserialize, Deserializer};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::marker::PhantomData;

checked_text! {
    /// The name of a table or a field. Only such names ever stand in an SQL statement.
    Word, "name in a contract", |text| {
        text.len() <= 40
            && text.starts_with(|c: char| c.is_ascii_lowercase())
            && text.chars().all(|c| c.is_ascii_lowercase() || c == '_')
    };
    /// The name of an app, such as `team-app`.
    AppWord, "name of an app", |text| {
        text.len() <= 40
            && text.starts_with(|c: char| c.is_ascii_lowercase())
            && text.chars().all(|c| c.is_ascii_lowercase() || c == '-')
    };
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Contract {
    #[serde(rename = "version")]
    _format: FormatOne,
    pub app: AppWord,
    /// The number in every address.
    #[serde(rename = "contract")]
    pub number: ContractVersion,
    pub scope: Scope,
    pub me: Me,
    #[serde(deserialize_with = "each_once")]
    pub tables: BTreeMap<Word, Table>,
    #[serde(deserialize_with = "each_once")]
    pub reads: BTreeMap<OperationName, List>,
    #[serde(deserialize_with = "each_once")]
    pub writes: BTreeMap<OperationName, Write>,
    /// The file as it is.
    #[serde(skip)]
    text: String,
}

/// The table that says who belongs to which group, and as what.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scope {
    pub table: Word,
    pub person: Word,
    pub group: Word,
    pub role: Word,
}

/// The fields that `me.get` shows of the person and of their groups.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Me {
    pub person: Vec<Word>,
    pub group: Vec<Word>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Table {
    pub id: IdKind,
    #[serde(deserialize_with = "each_once")]
    pub fields: BTreeMap<Word, Field>,
    /// Of each of these combinations, there is one row at most.
    #[serde(default)]
    pub unique: Vec<Vec<Word>>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct List {
    pub from: Word,
    pub show: Vec<Word>,
    /// Fields of the row to which a `ref` leads.
    #[serde(default, deserialize_with = "each_once")]
    pub with: BTreeMap<Word, Vec<Word>>,
    #[serde(deserialize_with = "one_or_more")]
    pub who: Vec<Right>,
    #[serde(default)]
    pub filters: BTreeSet<Word>,
    pub order: Vec<Word>,
    pub too_long: TooLong,
    #[serde(default)]
    pub newest_rows: Option<usize>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TooLong {
    Newest,
    Refuse,
}

/// One is enough.
#[derive(Debug, Clone, PartialEq)]
pub enum Right {
    /// Whoever has one of these roles in this group.
    Group {
        group: Source,
        roles: BTreeSet<String>,
    },
    /// Whoever stands in one of these fields of the row.
    Person(Vec<Word>),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Write {
    pub does: Does,
    pub table: Word,
    pub input: Vec<Word>,
    pub set: BTreeMap<Word, Source>,
    pub who: Vec<Right>,
    pub must: Vec<Must>,
    pub also: Option<Also>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Does {
    Insert,
    /// `saw`: the body says which value of this field the person had before them.
    Update {
        saw: Option<Word>,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub enum Must {
    /// Null is fine: whether the field may be null is said by its type.
    Member {
        person: Source,
        of: Source,
        roles: BTreeSet<String>,
    },
    NotMe(Source),
    /// The first is after the second. Null is fine here too.
    Later(Source, Source),
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Also {
    #[serde(rename = "insert")]
    pub table: Word,
    #[serde(deserialize_with = "each_once")]
    pub set: BTreeMap<Word, Source>,
}

/// Where a value comes from.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(try_from = "Value")]
pub enum Source {
    /// Whoever asks, as the pass says.
    Person,
    Now,
    Is(Value),
    Input(Word),
    /// The row before an update. In `also`, the row after the change.
    Row(Word),
    /// The field of the row to which this `ref` of the input leads.
    Along(Word, Word),
}

impl TryFrom<Value> for Source {
    type Error = Invalid;

    fn try_from(value: Value) -> Result<Self, Invalid> {
        let invalid = || Invalid { what: "value" };
        let text = match value {
            Value::String(text) => text,
            Value::Object(mut fields) => {
                let fixed = fields.remove("is").filter(|_| fields.is_empty());
                return fixed.map(Self::Is).ok_or_else(invalid);
            }
            Value::Null | Value::Bool(_) | Value::Number(_) | Value::Array(_) => {
                return Err(invalid());
            }
        };
        let parts: Vec<&str> = text.split('.').collect();
        let word = |text: &str| Word::new(text).map_err(|_| invalid());
        match *parts.as_slice() {
            ["person"] => Ok(Self::Person),
            ["now"] => Ok(Self::Now),
            ["input", field] => Ok(Self::Input(word(field)?)),
            ["row", field] => Ok(Self::Row(word(field)?)),
            ["input", field, next] => Ok(Self::Along(word(field)?, word(next)?)),
            _ => Err(invalid()),
        }
    }
}

/// A right has one of two forms, with exactly these fields.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RightForm {
    group: Option<Source>,
    roles: Option<BTreeSet<String>>,
    person: Option<Vec<Word>>,
}

impl<'de> Deserialize<'de> for Right {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        let form = RightForm::deserialize(from)?;
        match (form.group, form.roles, form.person) {
            (Some(group), Some(roles), None) => Ok(Self::Group { group, roles }),
            (None, None, Some(fields)) => Ok(Self::Person(fields)),
            _ => Err(D::Error::custom(
                "a right has `group` and `roles`, or `person`",
            )),
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MustForm {
    member: Option<Source>,
    of: Option<Source>,
    roles: Option<BTreeSet<String>>,
    not_me: Option<Source>,
    later: Option<(Source, Source)>,
}

impl<'de> Deserialize<'de> for Must {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        let form = MustForm::deserialize(from)?;
        match (form.member, form.of, form.roles, form.not_me, form.later) {
            (Some(person), Some(of), Some(roles), None, None) => {
                Ok(Self::Member { person, of, roles })
            }
            (None, None, None, Some(source), None) => Ok(Self::NotMe(source)),
            (None, None, None, None, Some((first, second))) => Ok(Self::Later(first, second)),
            _ => Err(D::Error::custom(
                "a rule in `must` has `member`, `of` and `roles`, or `not_me`, or `later`",
            )),
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WriteForm {
    insert: Option<Word>,
    update: Option<Word>,
    saw: Option<Word>,
    input: Vec<Word>,
    #[serde(deserialize_with = "each_once")]
    set: BTreeMap<Word, Source>,
    #[serde(deserialize_with = "one_or_more")]
    who: Vec<Right>,
    #[serde(default)]
    must: Vec<Must>,
    #[serde(default)]
    also: Option<Also>,
}

impl<'de> Deserialize<'de> for Write {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        let form = WriteForm::deserialize(from)?;
        let (does, table) = match (form.insert, form.update, form.saw) {
            (Some(table), None, None) => (Does::Insert, table),
            (None, Some(table), saw) => (Does::Update { saw }, table),
            _ => {
                return Err(D::Error::custom(
                    "a save has `insert`, or `update` and perhaps `saw`",
                ));
            }
        };
        Ok(Self {
            does,
            table,
            input: form.input,
            set: form.set,
            who: form.who,
            must: form.must,
            also: form.also,
        })
    }
}

fn one_or_more<'de, D: Deserializer<'de>>(from: D) -> Result<Vec<Right>, D::Error> {
    // Not an untagged enum: its error would only say that nothing fits.
    let rights = Value::deserialize(from)?;
    let rights = match rights.as_array() {
        Some(rights) => rights.clone(),
        None => vec![rights],
    };
    let rights = rights.into_iter().map(serde_json::from_value);
    rights.collect::<Result<_, _>>().map_err(D::Error::custom)
}

/// A name that stands there twice is an error. Otherwise the second operation would silently replace the first one,
/// and with it its right.
fn each_once<'de, D, K, V>(from: D) -> Result<BTreeMap<K, V>, D::Error>
where
    D: Deserializer<'de>,
    K: Deserialize<'de> + Ord,
    V: Deserialize<'de>,
{
    struct Each<K, V>(PhantomData<(K, V)>);
    impl<'de, K: Deserialize<'de> + Ord, V: Deserialize<'de>> Visitor<'de> for Each<K, V> {
        type Value = BTreeMap<K, V>;

        fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("an object")
        }

        fn visit_map<A: MapAccess<'de>>(self, mut from: A) -> Result<Self::Value, A::Error> {
            let mut all = BTreeMap::new();
            while let Some((name, value)) = from.next_entry()? {
                if all.insert(name, value).is_some() {
                    return Err(A::Error::custom("a name stands there twice"));
                }
            }
            Ok(all)
        }
    }
    from.deserialize_map(Each(PhantomData))
}

impl Contract {
    pub fn read(text: &str) -> Result<Self, BadContract> {
        let mut contract: Self = serde_json::from_str(text).map_err(|error| BadContract {
            place: "contract".to_owned(),
            why: error.to_string(),
        })?;
        check(&contract)?;
        text.clone_into(&mut contract.text);
        Ok(contract)
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    /// Of the file. A release names its contract by it, and so does a database.
    pub fn hash(&self) -> Hash {
        Hash::of(self.text.as_bytes())
    }

    pub fn table(&self, name: &Word) -> Option<&Table> {
        self.tables.get(name)
    }

    /// How the rows of this table are counted. Every table that a contract names is there.
    pub fn ids_of(&self, table: &Word) -> IdKind {
        self.table(table).map_or(IdKind::Number, |table| table.id)
    }

    /// As it stands in a release and in the record of a save, such as `team-app-v1`.
    pub fn name(&self) -> String {
        format!("{}-v{}", self.app, u64::from(self.number))
    }

    /// The table of the groups.
    pub fn groups(&self) -> Option<&Word> {
        let field = self
            .table(&self.scope.table)?
            .fields
            .get(&self.scope.group)?;
        field.kind.leads_to()
    }

    pub(super) fn is_a_group(&self, field: &Field) -> bool {
        let to = field.kind.leads_to();
        to.is_some() && to == self.groups()
    }

    /// The field that says to which group a row of this table belongs. There is one at most.
    pub(super) fn group_field<'t>(&self, table: &'t Table) -> Option<&'t Word> {
        let mut fields = table.fields.iter();
        let found = fields.find(|(_, field)| self.is_a_group(field));
        found.map(|(name, _)| name)
    }
}
