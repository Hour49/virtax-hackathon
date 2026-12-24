//! The settings for the AI that makes the wishes (spec 04, "Settings of `control`").

use control::shell::settings::{
    AI_KEY, CLAUDE_ADDRESS, DATABASE_PASSWORD, DOORMAN_KEY, Outside, Problem, Real, Settings,
    SettingsError, VIRTAX_KEY, Way,
};
use control::wiring::{WiringError, live};
use serde_json::{Map, Value, json};
use std::cell::RefCell;
use std::ffi::OsString;
use std::fs;
use std::path::PathBuf;
use yours_core::ports::model::{ModelError, Question};

const LIVE: &str = include_str!("../../profiles/live.json");
const ADDRESS: &str = "hunter2@example.org";
const KEY: &str = "synthetic-ai-key-hunter2";

fn secrets(name: &str) -> Option<OsString> {
    let value = match name {
        DOORMAN_KEY | DATABASE_PASSWORD => "invented-invented-invented-invented-invented",
        VIRTAX_KEY => "synthetic",
        AI_KEY => KEY,
        CLAUDE_ADDRESS => ADDRESS,
        _ => return None,
    };
    Some(value.into())
}

fn profile(ai: &str) -> Map<String, Value> {
    let mut fields: Map<String, Value> = serde_json::from_str(LIVE).unwrap();
    fields.insert("ai".into(), json!(ai));
    let all = [
        ("ai_model", json!("a-model")),
        ("ai_max_answer_tokens", json!(16_000)),
        ("ai_at_once", json!(2)),
        ("ai_input_price", json!(4_000_000)),
        ("ai_output_price", json!(20_000_000)),
        ("ai_cap", json!(5_000_000)),
        ("ai_folder", json!("ai")),
    ];
    let of_claude = [
        ("claude_program", json!("/usr/bin/a-claude")),
        ("claude_scratch", json!("/srv/scratch")),
        ("claude_config", json!("/srv/sign-in")),
    ];
    let more = if ai == "claude" { &of_claude[..] } else { &[] };
    let more = all.iter().chain(more).cloned();
    fields.extend(more.map(|(field, value)| (field.to_owned(), value)));
    fields
}

fn read(fields: &Map<String, Value>) -> Result<Real, SettingsError> {
    let settings = Settings::read(&json!(fields).to_string(), &secrets)?;
    match settings.outside {
        Outside::Real(real) => Ok(*real),
        Outside::Fakes => panic!("live must never get the fakes"),
    }
}

fn names(field: &str, problem: Problem) -> SettingsError {
    let field = field.to_owned();
    SettingsError::Field { field, problem }
}

#[test]
fn it_is_off_in_our_profile_and_then_nothing_else_is_said_about_it() {
    let asked = RefCell::new(Vec::new());
    let settings = Settings::read(LIVE, &|name| {
        asked.borrow_mut().push(name.to_owned());
        secrets(name)
    });
    let Outside::Real(real) = settings.unwrap().outside else {
        panic!("live must never get the fakes")
    };
    assert!(real.ai.is_none());
    let asked = asked.into_inner();
    assert!(
        !asked
            .iter()
            .any(|name| name == AI_KEY || name == CLAUDE_ADDRESS),
        "{asked:?}"
    );
    let error = read(&profile("off")).unwrap_err();
    assert!(matches!(
        error,
        SettingsError::Field {
            problem: Problem::Unknown,
            ..
        }
    ));
}

#[test]
fn each_way_gets_what_it_needs_and_no_secret_is_shown() {
    for way in ["key", "claude"] {
        let ai = read(&profile(way)).unwrap().ai.unwrap();
        let shown = format!("{ai:?}");
        assert!(!shown.contains("hunter2"), "{shown}");
        assert_eq!(
            (ai.model.as_str(), ai.max_answer_tokens),
            ("a-model", 16_000)
        );
        assert_eq!((ai.input_price, ai.output_price), (4_000_000, 20_000_000));
        assert_eq!((ai.at_once, ai.cap), (2, 5_000_000));
        match ai.way {
            Way::Key(key) => assert_eq!((way, key.expose().as_str()), ("key", KEY)),
            Way::Claude {
                program,
                scratch,
                config,
                address,
            } => {
                assert_eq!((way, address.expose().as_str()), ("claude", ADDRESS));
                let paths = ["/usr/bin/a-claude", "/srv/scratch", "/srv/sign-in"];
                assert_eq!([program, scratch, config], paths.map(PathBuf::from));
            }
        }
    }
}

#[test]
fn every_field_of_a_way_is_needed_and_looked_at() {
    for way in ["key", "claude"] {
        let good = profile(way);
        for field in good
            .keys()
            .filter(|field| field.contains("ai_") || field.contains("claude_"))
        {
            let mut less = good.clone();
            less.remove(field);
            assert_eq!(read(&less).unwrap_err(), names(field, Problem::Missing));
            for wrong in [Value::Null, json!(0), json!("")] {
                let mut changed = good.clone();
                changed.insert(field.clone(), wrong);
                assert_eq!(read(&changed).unwrap_err(), names(field, Problem::Wrong));
            }
        }
    }
    for field in ["claude_program", "claude_scratch", "claude_config"] {
        let mut changed = profile("claude");
        changed.insert(field.into(), json!("not/the/whole/path"));
        assert_eq!(read(&changed).unwrap_err(), names(field, Problem::Wrong));
        let mut more = profile("key");
        more.insert(field.into(), json!("/srv"));
        assert_eq!(read(&more).unwrap_err(), names(field, Problem::Unknown));
    }
    assert_eq!(
        read(&profile("yes")).unwrap_err(),
        names("ai", Problem::Wrong)
    );
}

#[test]
fn the_secret_of_a_way_is_named_when_it_is_missing() {
    for (way, secret) in [("key", AI_KEY), ("claude", CLAUDE_ADDRESS)] {
        let without = |name: &str| secrets(name).filter(|_| name != secret);
        let read = Settings::read(&json!(profile(way)).to_string(), &without);
        assert_eq!(read.unwrap_err(), names(secret, Problem::Missing));
    }
}

/// A personal sign-in is for the wishes of its owner. A name that others can reach is for others.
#[test]
fn claude_makes_wishes_only_where_nobody_else_comes() {
    for (host, scheme, fits) in [
        ("localhost", "http", true),
        ("yours.localhost", "https", true),
        ("yours.example", "https", false),
        ("localhost.example", "https", false),
    ] {
        for way in ["claude", "key"] {
            let mut fields = profile(way);
            fields.insert("host".into(), json!(host));
            fields.insert("scheme".into(), json!(scheme));
            match read(&fields) {
                Ok(_) => assert!(fits || way == "key", "{way} at {host}"),
                Err(error) => {
                    assert!(!fits && way == "claude", "{way} at {host}: {error}");
                    assert_eq!(error, names("ai", Problem::NotOnlyHere));
                }
            }
        }
    }
}

/// `host` is only what a request says, and anybody can write `app.localhost` there. So the address on which we listen
/// decides who comes.
#[test]
fn claude_and_plain_http_need_an_address_of_this_computer() {
    for (address, fits) in [
        ("127.0.0.1:8080", true),
        ("127.9.9.9:8080", true),
        ("[::1]:8080", true),
        ("0.0.0.0:8080", false),
        ("[::]:8080", false),
        ("192.0.2.7:8080", false),
        ("[2001:db8::7]:8080", false),
    ] {
        for (way, scheme, field) in [
            ("claude", "https", Some("ai")),
            ("claude", "http", Some("scheme")),
            ("key", "http", Some("scheme")),
            ("key", "https", None),
        ] {
            let mut fields = profile(way);
            fields.insert("public_address".into(), json!(address));
            fields.insert("scheme".into(), json!(scheme));
            let refused = field.filter(|_| !fits);
            let refused = refused.map(|field| names(field, Problem::NotOnlyHere));
            assert_eq!(read(&fields).err(), refused, "{way}, {scheme}, {address}");
        }
    }
}

/// The start says what a person has to do. A missing program stops only the wishes.
#[tokio::test]
async fn the_client_that_the_settings_describe_is_the_one_that_is_asked() {
    let folder =
        PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("ai-{}", std::process::id()));
    let place = |name: &str| folder.join(name).to_str().unwrap().to_owned();
    for name in ["scratch", "sign-in"] {
        fs::create_dir_all(folder.join(name)).unwrap();
    }
    let mut fields = profile("claude");
    for (field, name) in [
        ("ai_folder", ""),
        ("claude_program", "no-such-claude"),
        ("claude_scratch", "scratch"),
        ("claude_config", "sign-in"),
    ] {
        fields.insert(field.into(), json!(place(name)));
    }
    let settings = read(&fields).unwrap().ai.unwrap();
    let Err(WiringError::NotConnected { part, why }) = live::ai(&settings) else {
        panic!("nobody has written the first line of the ledger")
    };
    assert_eq!(part, "the AI");
    assert!(why.contains("spent.jsonl"), "{why}");

    let ledger = folder.join("spent.jsonl");
    fs::write(&ledger, "{\"spent_before_micro_dollars\":0}\n").unwrap();
    let ai = live::ai(&settings).unwrap();
    assert_eq!((ai.settings.model.as_str(), ai.at_once), ("a-model", 2));
    let question = Question {
        prompt: "a-prompt".to_owned(),
        prompt_version: 1,
        try_number: 1,
        model: ai.settings.model.clone(),
        max_answer_tokens: ai.settings.max_answer_tokens,
        instructions: "Answer.".to_owned(),
        input: "Anything?".to_owned(),
    };
    let answer = ai.model.ask(&question).await;
    let Err(ModelError::Unavailable { why }) = answer else {
        panic!("{answer:?}")
    };
    assert!(why.contains("no-such-claude"), "{why}");
    fs::remove_dir_all(&folder).unwrap();
}
