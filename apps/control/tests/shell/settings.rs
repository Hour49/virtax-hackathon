use control::frame::StartSteps;
use control::shell::settings::{
    DATABASE_PASSWORD, DATABASE_URL, DOORMAN_KEY, LiveSchool, Outside, Problem, Restarts, Settings,
    SettingsError, VIRTAX_KEY, database_url,
};
use control::wiring::{WiringError, connect};
use serde_json::{Map, Value, json};
use std::cell::Cell;
use std::ffi::OsString;
use std::time::Duration;

const OFFLINE: &str = include_str!("../../profiles/offline.json");
const LIVE: &str = include_str!("../../profiles/live.json");
const KEY: &str = "synthetic-doorman-key-for-tests-0001";
const VIRTAX: &str = "synthetic-virtax-key-hunter2";
const DATABASE: &str = "synthetic-database-password-hunter2-01";

fn no_environment(_: &str) -> Option<OsString> {
    None
}

fn secrets(name: &str) -> Option<OsString> {
    match name {
        DOORMAN_KEY => Some(KEY.into()),
        DATABASE_PASSWORD => Some(DATABASE.into()),
        VIRTAX_KEY => Some(VIRTAX.into()),
        _ => None,
    }
}

fn fields(profile: &str) -> Map<String, Value> {
    serde_json::from_str(profile).unwrap()
}

/// Both profiles with their environment.
type Environment = fn(&str) -> Option<OsString>;
const PROFILES: [(&str, Environment); 2] = [(OFFLINE, no_environment), (LIVE, secrets)];

fn assert_field(result: Result<Settings, SettingsError>, field: &str, problem: Problem) {
    let error = result.err().unwrap();
    let expected = SettingsError::Field {
        field: field.into(),
        problem,
    };
    assert_eq!(error, expected);
    assert!(error.to_string().contains(field), "{error}");
}

#[test]
fn the_offline_profile_needs_no_keys_and_asks_for_none() {
    let asked = Cell::new(0);
    let settings = Settings::read(OFFLINE, &|_| {
        asked.set(asked.get() + 1);
        None
    })
    .unwrap();
    assert!(matches!(settings.outside, Outside::Fakes));
    assert_eq!(asked.get(), 0);
    assert_eq!(settings.host, "localhost");
    assert_eq!(settings.public_address, "127.0.0.1:8080".parse().unwrap());
    assert_eq!(settings.data_address, "127.0.0.1:8081".parse().unwrap());
    assert_eq!(settings.limits.request_time, Duration::from_secs(10));
    assert_eq!(settings.limits.stop_time, Duration::from_secs(20));
    let restarts = Restarts {
        most: 5,
        within: Duration::from_secs(60),
    };
    assert_eq!(settings.limits.restarts, restarts);
}

#[test]
fn the_live_profile_gets_its_secrets_from_the_environment() {
    let settings = Settings::read(LIVE, &secrets).unwrap();
    let shown = format!("{settings:?}");
    let Outside::Real(real) = settings.outside else {
        panic!("live must never get the fakes")
    };
    assert_eq!(real.doorman_key.expose(), KEY);
    assert_eq!(real.database_password.expose(), DATABASE);
    assert_eq!(real.ledger_file, std::path::Path::new("ledger.sqlite"));
    assert_eq!(real.virtax.key.expose(), VIRTAX);
    assert!(!shown.contains(KEY) && !shown.contains("hunter2"));
}

#[test]
fn the_live_profile_says_where_virtax_is_and_which_app_is_ours() {
    let image = format!("registry.example/class-app@sha256:{}", "5".repeat(64));
    let mut changed = fields(LIVE);
    changed.insert("virtax_api".into(), json!("https://virtax.example"));
    changed.insert("virtax_mark".into(), json!("yours-demo"));
    changed.insert("virtax_long_seconds".into(), json!(240));
    changed.insert("release".into(), json!("release-7"));
    changed.insert("app_image".into(), json!(image));
    let postgres = format!("registry.example/postgres@sha256:{}", "6".repeat(64));
    changed.insert("database_image".into(), json!(postgres));
    changed.insert("releases".into(), json!("/srv/releases"));
    let read = Settings::read(&Value::Object(changed).to_string(), &secrets);
    let Outside::Real(real) = read.unwrap().outside else {
        panic!("live must never get the fakes")
    };
    assert_eq!(real.virtax.api, "https://virtax.example");
    assert_eq!(real.virtax.mark, "yours-demo");
    assert_eq!(real.virtax.long, Duration::from_secs(240));
    assert_eq!(real.release.as_str(), "release-7");
    assert_eq!(real.app_image.as_str(), image);
    assert_eq!(real.database_image.as_str(), postgres);
    assert_eq!(real.releases, std::path::Path::new("/srv/releases"));
}

#[test]
fn every_missing_field_is_named() {
    for (profile, environment) in PROFILES {
        assert!(Settings::read(profile, &environment).is_ok());
        // Without `owners`, nobody is one: see owners.rs.
        for field in fields(profile).keys().filter(|field| *field != "owners") {
            let mut less = fields(profile);
            less.remove(field);
            let read = Settings::read(&Value::Object(less).to_string(), &environment);
            assert_field(read, field, Problem::Missing);
        }
    }
}

#[test]
fn every_wrong_value_is_named() {
    let wrong = [
        ("profile", json!("Live")),
        ("profile", json!("fakes")),
        ("host", json!("")),
        ("host", json!("v.localhost:8080")),
        ("host", json!("https://v.localhost")),
        ("scheme", json!("HTTP")),
        ("scheme", json!("ftp")),
        ("public_address", json!("localhost")),
        ("public_address", json!(8080)),
        ("data_address", json!("127.0.0.1")),
        // Only this server may reach the data endpoint.
        ("data_address", json!("0.0.0.0:8081")),
        ("data_address", json!("192.168.1.4:8081")),
        ("data_address", json!("[::]:8081")),
        // The same socket as the public one.
        ("data_address", json!("127.0.0.1:8080")),
        ("request_seconds", json!(0)),
        ("request_seconds", json!("10")),
        ("stop_seconds", json!(0)),
        ("stop_seconds", json!(-1)),
        ("work_restarts", json!(1.5)),
        ("work_restarts_within_seconds", json!(0)),
        // 5 restarts with a pause of a second each: the first one is forgotten before the sixth
        // failure, so the work would be started again for ever.
        ("work_restarts_within_seconds", json!(5)),
    ];
    for (profile, environment) in PROFILES {
        assert!(Settings::read(profile, &environment).is_ok());
        for (field, value) in &wrong {
            let mut changed = fields(profile);
            changed.insert((*field).into(), value.clone());
            let read = Settings::read(&Value::Object(changed).to_string(), &environment);
            assert_field(read, field, Problem::Wrong);
        }
        for field in fields(profile).keys() {
            let mut changed = fields(profile);
            changed.insert(field.clone(), Value::Null);
            let read = Settings::read(&Value::Object(changed).to_string(), &environment);
            assert_field(read, field, Problem::Wrong);
        }
    }
    let wrong_live = [
        ("ledger_file", json!("")),
        ("virtax_api", json!("")),
        ("virtax_api", json!("two words")),
        // A key does not belong into the file, also not in an address.
        ("virtax_api", json!("https://user:key@virtax.example")),
        ("virtax_mark", json!("")),
        ("virtax_mark", json!("two words")),
        ("virtax_mark", json!(1)),
        // The adapter needs a minute at least.
        ("virtax_long_seconds", json!(59)),
        ("virtax_long_seconds", json!("300")),
        ("release", json!("")),
        ("release", json!("Release 1")),
        // Without a digest, the same name can be another image tomorrow.
        ("app_image", json!("class-app:latest")),
        ("app_image", json!("class-app@sha256:abc")),
        ("database_image", json!("postgres:17-alpine")),
    ];
    for (field, value) in wrong_live {
        let mut changed = fields(LIVE);
        changed.insert(field.into(), value);
        let read = Settings::read(&Value::Object(changed).to_string(), &secrets);
        assert_field(read, field, Problem::Wrong);
    }
}

#[test]
fn the_folder_of_the_releases_has_a_name() {
    let mut changed = fields(LIVE);
    changed.insert("releases".into(), json!(""));
    let read = Settings::read(&Value::Object(changed).to_string(), &secrets);
    assert_field(read, "releases", Problem::Wrong);
}

#[test]
fn the_shortest_window_that_can_fill_is_fine() {
    let mut changed = fields(LIVE);
    changed.insert("work_restarts_within_seconds".into(), json!(6));
    let read = Settings::read(&Value::Object(changed).to_string(), &secrets);
    assert!(read.is_ok(), "{read:?}");
}

/// Only `load-school` asks for it.
#[test]
fn the_address_of_a_database_is_checked_and_never_shown() {
    let read = |url: Option<&str>| {
        let url = url.map(OsString::from);
        database_url(&|name| {
            if name == DATABASE_URL {
                url.clone()
            } else {
                None
            }
        })
    };
    for url in [
        "postgres://db/live",
        "postgresql://control:pw@[::1]:5432/live",
    ] {
        assert_eq!(read(Some(url)).unwrap().expose(), url);
    }
    let field = DATABASE_URL.to_owned();
    let missing = SettingsError::Field {
        field: field.clone(),
        problem: Problem::Missing,
    };
    assert_eq!(read(None).err(), Some(missing));
    for url in [
        "",
        "hunter2-is-no-address",
        "postgres://control:hunter2@127.0.0.1:65536/live",
        "postgres://control:hunter2@127.0.0.1:0/live",
        "postgres://control:hunter2@[::1]:/live",
    ] {
        let error = read(Some(url)).err().unwrap();
        assert!(!format!("{error} {error:?}").contains("hunter2"));
        let field = field.clone();
        let problem = Problem::Wrong;
        assert_eq!(error, SettingsError::Field { field, problem }, "{url}");
    }
}

/// JSON itself allows it and would keep the last one. Which one was meant?
#[test]
fn a_field_that_is_there_twice_is_named() {
    for (profile, environment) in PROFILES {
        for (field, value) in fields(profile) {
            let twice = profile.replacen('{', &format!("{{\"{field}\": {value},"), 1);
            assert_field(Settings::read(&twice, &environment), &field, Problem::Twice);
        }
    }
}

/// Browsers would send our cookies over the net for all to read, or refuse them.
#[test]
fn only_names_on_this_computer_do_without_a_certificate() {
    for (host, scheme, fits) in [
        ("localhost", "http", true),
        ("V.LOCALHOST", "http", true),
        ("yours.example", "https", true),
        ("yours.example", "http", false),
        ("notlocalhost", "http", false),
    ] {
        let mut changed = fields(OFFLINE);
        changed.insert("host".into(), json!(host));
        changed.insert("scheme".into(), json!(scheme));
        let read = Settings::read(&Value::Object(changed).to_string(), &no_environment);
        if fits {
            assert!(read.is_ok(), "{host}: {read:?}");
        } else {
            assert_field(read, "scheme", Problem::NotOnlyHere);
        }
    }
}

/// Whoever says nothing gets the school that the tests know.
#[test]
fn a_profile_can_ask_for_the_school_of_the_demo() {
    for (profile, environment) in PROFILES {
        let with = |school: Value| {
            let mut more = fields(profile);
            more.insert("school".into(), school);
            Settings::read(&Value::Object(more).to_string(), &environment)
        };
        let without = Settings::read(profile, &environment).unwrap();
        assert_eq!(without.school, LiveSchool::Test);
        assert_eq!(with(json!("test")).unwrap().school, LiveSchool::Test);
        assert_eq!(with(json!("demo")).unwrap().school, LiveSchool::Demo);
        for wrong in [json!("Demo"), json!(""), json!(true), Value::Null] {
            assert_field(with(wrong), "school", Problem::Wrong);
        }
    }
}

#[test]
fn an_unknown_field_is_named() {
    let cases = [
        (OFFLINE, "hots"),
        // Whoever gives `offline` something real to connect to has mixed up the profiles.
        (OFFLINE, "ledger_file"),
        (OFFLINE, "virtax_api"),
        (OFFLINE, "app_image"),
        (LIVE, "hots"),
        // A secret does not belong into a file that is committed.
        (LIVE, DOORMAN_KEY),
        (LIVE, "database_url"),
        (LIVE, "database_password"),
        (LIVE, "virtax_key"),
    ];
    for (profile, field) in cases {
        let mut more = fields(profile);
        more.insert(field.into(), json!("ledger.sqlite"));
        let read = Settings::read(&Value::Object(more).to_string(), &secrets);
        assert_field(read, field, Problem::Unknown);
    }
}

#[test]
fn a_missing_or_wrong_secret_is_named_and_never_shown() {
    let cases = [
        (DOORMAN_KEY, None, Problem::Missing),
        (DOORMAN_KEY, Some(""), Problem::Wrong),
        (DOORMAN_KEY, Some("hunter2-too-short"), Problem::Wrong),
        (
            DOORMAN_KEY,
            Some("hunter2 with a line end, which no header can hold\n"),
            Problem::Wrong,
        ),
        (DATABASE_PASSWORD, None, Problem::Missing),
        (DATABASE_PASSWORD, Some(""), Problem::Wrong),
        (DATABASE_PASSWORD, Some("hunter2-too-short"), Problem::Wrong),
        (
            DATABASE_PASSWORD,
            Some("hunter2 with a line end, which nobody would see\n"),
            Problem::Wrong,
        ),
        (VIRTAX_KEY, None, Problem::Missing),
        (VIRTAX_KEY, Some(""), Problem::Wrong),
        (
            VIRTAX_KEY,
            Some("hunter2 with a line end\n"),
            Problem::Wrong,
        ),
    ];
    for (name, value, problem) in cases {
        let environment = |asked: &str| {
            if asked == name {
                value.map(OsString::from)
            } else {
                secrets(asked)
            }
        };
        let read = Settings::read(LIVE, &environment);
        let error = read.as_ref().err().unwrap();
        assert!(!format!("{error} {error:?}").contains("hunter2"));
        assert_field(read, name, problem);
    }
}

#[test]
fn a_file_that_is_no_object_is_an_error() {
    for file in ["", "[]", "null", "{\"profile\": \"offline\"", "{} {}"] {
        let read = Settings::read(file, &secrets);
        assert_eq!(read.unwrap_err(), SettingsError::NotAnObject, "{file}");
    }
}

/// Nothing listens at this address of our own computer. If the fakes stepped in, this would be `Ok`.
#[tokio::test(start_paused = true)]
async fn live_without_virtax_does_not_start_with_fakes() {
    let mut changed = fields(LIVE);
    changed.insert("virtax_api".into(), json!("127.0.0.2"));
    // It is opened first, because it knows our mark.
    let folder = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let ledger = folder.path().join("ledger.sqlite");
    changed.insert("ledger_file".into(), json!(ledger));
    let settings = Settings::read(&Value::Object(changed).to_string(), &secrets).unwrap();
    let error = connect(&settings, 8080, &StartSteps::default()).await.err();
    let Some(WiringError::NotConnected { part, why }) = error else {
        panic!("{error:?}")
    };
    assert_eq!(part, "virtax");
    assert!(!why.contains("hunter2"), "{why}");
}

#[tokio::test]
async fn offline_connects_without_anything_outside_and_with_a_new_key_each_time() {
    let settings = Settings::read(OFFLINE, &no_environment).unwrap();
    let first = connect(&settings, 8080, &StartSteps::default())
        .await
        .map(|parts| parts.doorman_key().clone());
    let second = connect(&settings, 8080, &StartSteps::default())
        .await
        .map(|parts| parts.doorman_key().clone());
    let (first, second) = (first.unwrap(), second.unwrap());
    assert!(first.expose().len() >= 32);
    assert_ne!(first.expose(), second.expose());
}
