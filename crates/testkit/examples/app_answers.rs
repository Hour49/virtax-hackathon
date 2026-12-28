//! What the shared decisions and the fake answer about an app package, one request in each line of the input. A program
//! that says the same in another way, such as the stand-in of a guest app, can be compared with it.
//!
//! `app_answers CONTRACT DATA`, then lines `{"person", "operation", "filters"}` for a read, or
//! `{"person", "operation", "body", "form"}` for a save. Each line of the output is `{"status", "answer"}`.
#![allow(clippy::unwrap_used, clippy::panic)]

use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::io::{BufRead, stdin};
use std::sync::Arc;
use yours_core::app::{AppRead, Contract, Data, Row};
use yours_core::formats::release::{ContractName, OperationName};
use yours_core::ports::app_store::AppStore;
use yours_core::ports::live::{DataError, Saved};
use yours_core::serves::World;
use yours_testkit::build::{Visitor, release, step};
use yours_testkit::live::FakeLive;
use yours_testkit::run;

#[derive(Deserialize)]
struct Request {
    person: String,
    operation: String,
    #[serde(default)]
    filters: BTreeMap<String, String>,
    body: Option<Row>,
    /// The same form again is the same save again.
    #[serde(default)]
    form: String,
}

/// `None` is a request that the contract doesn't have.
fn answer(
    store: &FakeLive,
    contract: &Contract,
    data: &Data,
    request: &Request,
) -> Option<Result<Value, DataError>> {
    let mut who = Visitor::new(&request.person);
    who.now = data.now;
    let in_it = ContractName::new(contract.name()).unwrap();
    if request.operation == "me.get" {
        if !request.filters.is_empty() {
            return None;
        }
        return Some(run(store.read_app(
            &who.arrive(),
            &in_it,
            &AppRead::Me,
            who.now,
        )));
    }
    let operation = OperationName::new(&request.operation).ok()?;
    let Some(body) = &request.body else {
        let filters = request.filters.iter();
        let filters = filters.map(|(name, text)| (name.as_str(), text.as_str()));
        let read = contract.ask_read(operation, &filters.collect()).ok()?;
        return Some(run(store.read_app(&who.arrive(), &in_it, &read, who.now)));
    };
    let write = contract.ask_write(operation, body.clone()).ok()?;
    let from = who.clone().sends(&request.form).arrive();
    let saved = run(store.save_app(&from, step(1), &in_it, &write, who.now));
    Some(saved.map(|saved| match saved {
        Saved::Now(answer) | Saved::Before(answer) => answer,
    }))
}

fn main() {
    let files: Vec<String> = std::env::args().skip(1).collect();
    let [contract, data] = files.as_slice() else {
        panic!("app_answers CONTRACT DATA");
    };
    let text = |path: &String| std::fs::read_to_string(path).unwrap();
    let contract = Contract::read(&text(contract)).unwrap_or_else(|error| panic!("{error}"));
    let data = Data::read(&text(data), &contract).unwrap_or_else(|error| panic!("{error}"));
    let store = FakeLive::default();
    let shared = Arc::new(contract.clone());
    store.add_app(World::Live, shared, &data, release("release-1"));
    for line in stdin().lock().lines() {
        let request: Request = serde_json::from_str(&line.unwrap()).unwrap();
        let answer = match answer(&store, &contract, &data, &request) {
            Some(Ok(answer)) => json!({ "status": 200, "answer": answer }),
            Some(Err(DataError::Changed)) => json!({ "status": 409 }),
            None | Some(Err(DataError::Refused(_) | DataError::OtherContent)) => {
                json!({ "status": 403 })
            }
            Some(Err(error)) => panic!("{error}"),
        };
        println!("{answer}");
    }
}
