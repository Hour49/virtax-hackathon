//! What the questions to the AI say about the app of a package (spec 10).

use serde_json::Value;
use yours_core::access::Role;
use yours_core::app::{Contract, Data, Kind, PEOPLE, Roles};
use yours_core::formats::release::ContractVersion;
use yours_core::ids::PersonId;

/// In bytes. A longer text of the test data is no title.
const TITLE: usize = 200;

/// All of it comes from the owner's folder. The AI reads the four texts as they are.
#[derive(Debug, Clone)]
pub struct Package {
    /// Of its contract. A release says which one it has.
    pub number: ContractVersion,
    /// `about.md`: what the app is, who sees what, and how its code is built.
    pub about: String,
    /// `contract.json`.
    pub contract: String,
    /// `data.json`.
    pub data: String,
    /// `names.json`, a document like `contracts/check/app-names.json`.
    pub names: String,
    pub people: Vec<Somebody>,
    /// What people have written as names and titles in the test data. None of them may stand in a name of a check.
    pub titles: Vec<String>,
}

impl Package {
    /// From the texts of the folder. `contract` and `data` are the same two, already read.
    pub fn new(about: String, texts: [String; 3], contract: &Contract, data: &Data) -> Self {
        let [contract_text, data_text, names] = texts;
        let roles = Roles::of(&contract.scope, data.rows(contract.scope.table.as_str()));
        let text = |value: Option<&Value>| value.and_then(Value::as_str).map(str::to_owned);
        let people = data.people().map(|(id, row)| Somebody {
            name: text(row.get("name")).unwrap_or_default(),
            role: Role::of(&roles.words(id.as_str())),
            id,
        });
        let tables = contract.tables.iter();
        let tables = tables.filter(|(name, _)| name.as_str() != PEOPLE);
        let titles = tables.flat_map(|(name, table)| {
            let fields = table.fields.iter();
            let short = fields
                .filter(|(_, field)| matches!(field.kind, Kind::Text { max, .. } if max <= TITLE));
            short.flat_map(move |(field, _)| {
                let rows = data.rows(name.as_str()).iter();
                rows.filter_map(move |row| text(row.get(field.as_str())))
            })
        });
        Self {
            number: contract.number,
            people: people.collect(),
            titles: titles.collect(),
            about,
            contract: contract_text,
            data: data_text,
            names,
        }
    }
}

/// One person of the test data.
#[derive(Debug, Clone)]
pub struct Somebody {
    pub id: PersonId,
    pub name: String,
    /// All that they are in their groups, taken together.
    pub role: Role,
}
