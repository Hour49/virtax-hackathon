//! `claude` uses a personal sign-in, so nobody else may reach the program then. Found by a second reader.
#![allow(clippy::unwrap_used)]

use control::shell::settings::{
    CLAUDE_ADDRESS, DATABASE_PASSWORD, DOORMAN_KEY, Settings, VIRTAX_KEY,
};
use serde_json::{Value, json};

fn read(public_address: &str) -> Result<Settings, String> {
    let live = include_str!("../profiles/live.json");
    let mut fields: Value = serde_json::from_str(live).unwrap();
    let more = json!({
        "public_address": public_address,
        "ai": "claude", "ai_model": "a-model", "ai_max_answer_tokens": 16000, "ai_at_once": 2,
        "ai_input_price": 4_000_000, "ai_output_price": 20_000_000, "ai_cap": 5_000_000,
        "ai_folder": "ai", "claude_program": "/usr/bin/a-claude", "claude_scratch": "/srv/scratch",
        "claude_config": "/srv/sign-in",
    });
    let more = more.as_object().unwrap().clone();
    fields.as_object_mut().unwrap().extend(more);
    let secrets = |name: &str| match name {
        DOORMAN_KEY | DATABASE_PASSWORD => Some("synthetic-for-tests-0123456789-0123456789".into()),
        VIRTAX_KEY => Some("synthetic".into()),
        CLAUDE_ADDRESS => Some("owner@example.org".into()),
        _ => None,
    };
    Settings::read(&fields.to_string(), &secrets).map_err(|error| error.to_string())
}

/// `host` is only what a browser writes into its request. Anybody can write `app.localhost` there, so the address
/// that we listen on decides who comes.
#[test]
fn claude_is_refused_where_other_computers_can_connect() {
    let open: Vec<_> = ["0.0.0.0:8080", "[::]:8080", "192.0.2.7:8080"]
        .into_iter()
        .filter(|address| read(address).is_ok())
        .collect();
    assert_eq!(open, Vec::<&str>::new(), "claude is allowed there");
}

#[test]
fn claude_works_on_this_computer() {
    for address in ["127.0.0.1:8080", "[::1]:8080"] {
        assert!(read(address).is_ok(), "{address}");
    }
}
