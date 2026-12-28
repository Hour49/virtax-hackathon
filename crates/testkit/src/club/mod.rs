//! A small app that isn't the class app: two clubs with their games, and a diary that nobody else reads. The tests of
//! the generic data service use it, and nothing else does (spec 10).
#![allow(clippy::unwrap_used, clippy::panic)]

use serde_json::Value;
use std::sync::Arc;
use yours_core::app::{Contract, Contracts, Data};
use yours_core::formats::release::{AssetPath, Migration, MigrationId};

pub const CONTRACT: &str = include_str!("contract.json");
/// The next one: three fields have other names, two are new, a table is new, and only the head of a club still changes
/// the state of a game.
pub const CONTRACT_2: &str = include_str!("contract-2.json");
pub const DATA: &str = include_str!("data.json");

pub fn contract() -> Contract {
    Contract::read(CONTRACT).unwrap_or_else(|error| panic!("{error}"))
}

pub fn contract_2() -> Contract {
    Contract::read(CONTRACT_2).unwrap_or_else(|error| panic!("{error}"))
}

/// Both, one after the other.
pub fn contracts() -> Contracts {
    let both = Contracts::from(Arc::new(contract())).and_then(Arc::new(contract_2()));
    both.unwrap_or_else(|error| panic!("{error}"))
}

/// The change from the first to the second, as a release names it.
pub fn change() -> Migration {
    Migration {
        id: MigrationId::new("club-2").unwrap(),
        path: AssetPath::new("contracts/contract.json").unwrap(),
        sha256: contract_2().hash(),
    }
}

pub fn data() -> Data {
    Data::read(DATA, &contract()).unwrap_or_else(|error| panic!("{error}"))
}

/// The contract as JSON, for a test that breaks it.
pub fn contract_json() -> Value {
    serde_json::from_str(CONTRACT).unwrap()
}
