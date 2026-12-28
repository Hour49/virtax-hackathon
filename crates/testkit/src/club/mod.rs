//! A small app that isn't the class app: two clubs with their games, and a diary that nobody else reads. The tests of
//! the generic data service use it, and nothing else does (spec 10).
#![allow(clippy::unwrap_used, clippy::panic)]

use serde_json::Value;
use yours_core::app::{Contract, Data};

pub const CONTRACT: &str = include_str!("contract.json");
pub const DATA: &str = include_str!("data.json");

pub fn contract() -> Contract {
    Contract::read(CONTRACT).unwrap_or_else(|error| panic!("{error}"))
}

pub fn data() -> Data {
    Data::read(DATA, &contract()).unwrap_or_else(|error| panic!("{error}"))
}

/// The contract as JSON, for a test that breaks it.
pub fn contract_json() -> Value {
    serde_json::from_str(CONTRACT).unwrap()
}
