//! The settings, read once at start. A profile is a JSON file. Secrets come only from the
//! environment.

mod ai;

pub use ai::{AI_KEY, AiSettings, CLAUDE_ADDRESS, Way};

use super::work::PAUSE;
use ai::Choice;
use serde::de::{Deserialize, Deserializer, MapAccess, Visitor};
use serde_json::{Map, Value};
use std::ffi::OsString;
use std::fmt;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::time::Duration;
use yours_core::formats::release::ImageRef;
use yours_core::ids::{PersonId, ReleaseId};
use yours_core::secret::Secret;

/// The three secrets of the `live` profile.
pub const DOORMAN_KEY: &str = "CONTROL_DOORMAN_KEY";
/// The password of our databases in machines.
pub const DATABASE_PASSWORD: &str = "CONTROL_MACHINE_DATABASE_PASSWORD";
/// A database at an address, only for `load-school`. With the password in it.
pub const DATABASE_URL: &str = "CONTROL_DATABASE_URL";
/// The key of virtax's API.
pub const VIRTAX_KEY: &str = "CONTROL_VIRTAX_KEY";
/// The shortest key that the doorman and our databases may have, in characters.
pub const SHORTEST_KEY: usize = 32;

#[derive(Debug, Clone)]
pub struct Settings {
    /// What comes after `app.`, `try.`, `manage.` and the random labels. Without a port.
    pub host: String,
    pub scheme: Scheme,
    pub public_address: SocketAddr,
    /// Where the doorman asks. Always an address of this server only.
    pub data_address: SocketAddr,
    pub limits: Limits,
    /// Who may see the owner's pages. Empty if the setting is missing: then nobody is the owner.
    pub owners: Vec<PersonId>,
    /// What a new live database begins with. One that is there already keeps what it has.
    pub school: LiveSchool,
    /// The folders of an app package (spec 10), also in `Real`: one for each data contract, the oldest first. None: the
    /// class app.
    pub package: Vec<PathBuf>,
    pub outside: Outside,
}

/// Test worlds always have the first one, whatever this says.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LiveSchool {
    /// `contracts/seed.json`
    #[default]
    Test,
    /// `contracts/demo-school.json`
    Demo,
}

/// How a browser reaches us.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scheme {
    /// Straight at `public_address`. Only for names and addresses of this computer: browsers trust those without a
    /// certificate and accept our cookies there.
    Http,
    /// Something in front of us has the certificate, on the usual port.
    Https,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// How long a request may take to arrive.
    pub request_time: Duration,
    /// How long a clean stop may take, all of it together.
    pub stop_time: Duration,
    pub restarts: Restarts,
}

/// How often one piece of background work is started again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Restarts {
    pub most: u32,
    pub within: Duration,
}

/// The real side of the ports or the fakes, never a mix. Nothing here has a default, so `live`
/// without a secret is an error and not a start with fakes.
#[derive(Debug, Clone)]
pub enum Outside {
    /// The `offline` profile. It names no address to connect to.
    Fakes,
    /// The `live` profile.
    Real(Box<Real>),
}

#[derive(Debug, Clone)]
pub struct Real {
    pub ledger_file: PathBuf,
    /// The same as in `Settings`.
    pub package: Vec<PathBuf>,
    pub doorman_key: Secret<String>,
    pub database_password: Secret<String>,
    /// Postgres, with nothing in it. The live database and the test schools begin with it.
    pub database_image: ImageRef,
    pub virtax: Virtax,
    /// The release that this image is. We can make its base. Those of later releases come from updates.
    pub release: ReleaseId,
    pub app_image: ImageRef,
    /// The folder with the owner's releases (`releases/make --to` fills it).
    pub releases: PathBuf,
    /// `None`: `"ai": "off"`. Nobody can make a wish then, and everything else works.
    pub ai: Option<AiSettings>,
}

#[derive(Debug, Clone)]
pub struct Virtax {
    pub api: String,
    pub key: Secret<String>,
    /// The label on everything we make there. In the profile it is a name for people, and `live::marked` adds the
    /// name of the ledger.
    pub mark: String,
    /// For calls that wait. The first disk from a new image took up to 146 s.
    pub long: Duration,
}

/// It names the field and never shows its value.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SettingsError {
    #[error("the settings are not a JSON object")]
    NotAnObject,
    /// For a secret, `field` is the name of the environment variable.
    #[error("setting {field}: {problem}")]
    Field { field: String, problem: Problem },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum Problem {
    #[error("missing")]
    Missing,
    #[error("not a value that fits")]
    Wrong,
    #[error("this profile has no such setting")]
    Unknown,
    #[error("there twice")]
    Twice,
    /// Others could use what is only for whoever sits at this computer.
    #[error(
        "this value is only for a `control` that no other computer reaches: `host` has to be localhost or end with \
         .localhost, and `public_address` has to begin with 127. or [::1]"
    )]
    NotOnlyHere,
}

impl Settings {
    /// `environment` is asked for the names above and for the one that the way to the AI needs, and only by the
    /// `live` profile.
    pub fn read(
        file: &str,
        environment: &dyn Fn(&str) -> Option<OsString>,
    ) -> Result<Self, SettingsError> {
        let Fields(pairs) = serde_json::from_str(file).map_err(|_| SettingsError::NotAnObject)?;
        let mut fields = Map::new();
        for (field, value) in pairs {
            if fields.insert(field.clone(), value).is_some() {
                let problem = Problem::Twice;
                return Err(SettingsError::Field { field, problem });
            }
        }
        let profile = word(&fields, "profile")?;
        if !matches!(profile, "offline" | "live") {
            return Err(wrong("profile"));
        }
        known_fields(&fields, profile)?;
        let host = word(&fields, "host")?.to_ascii_lowercase();
        if !dns_name(&host) {
            return Err(wrong("host"));
        }
        let public_address = address(&fields, "public_address")?;
        let data_address = address(&fields, "data_address")?;
        if !data_address.ip().is_loopback()
            || (data_address.port() != 0 && data_address == public_address)
        {
            return Err(wrong("data_address"));
        }
        let only_here = only_here(&host, public_address);
        Ok(Self {
            scheme: scheme(&fields, only_here)?,
            public_address,
            data_address,
            limits: Limits {
                request_time: seconds(&fields, "request_seconds")?,
                stop_time: seconds(&fields, "stop_seconds")?,
                restarts: restarts(&fields)?,
            },
            owners: owners(&fields)?,
            school: school(&fields)?,
            package: package(&fields)?,
            outside: if profile == "offline" {
                Outside::Fakes
            } else {
                Outside::Real(Box::new(real(&fields, environment, only_here)?))
            },
            host,
        })
    }
}

/// The fields of an object as they stand there. `Map` would keep the last of two with one name.
struct Fields(Vec<(String, Value)>);

impl<'de> Deserialize<'de> for Fields {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Pairs;
        impl<'de> Visitor<'de> for Pairs {
            type Value = Fields;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("an object")
            }

            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Fields, A::Error> {
                let mut pairs = Vec::new();
                while let Some(pair) = map.next_entry()? {
                    pairs.push(pair);
                }
                Ok(Fields(pairs))
            }
        }
        deserializer.deserialize_map(Pairs)
    }
}

fn wrong(field: &str) -> SettingsError {
    SettingsError::Field {
        field: field.into(),
        problem: Problem::Wrong,
    }
}

fn not_only_here(field: &str) -> SettingsError {
    SettingsError::Field {
        field: field.into(),
        problem: Problem::NotOnlyHere,
    }
}

fn known_fields(fields: &Map<String, Value>, profile: &str) -> Result<(), SettingsError> {
    const COMMON: &[&str] = &[
        "profile",
        "host",
        "scheme",
        "public_address",
        "data_address",
        "request_seconds",
        "stop_seconds",
        "work_restarts",
        "work_restarts_within_seconds",
        "owners",
        "school",
        "package",
    ];
    const LIVE: &[&str] = &[
        "ledger_file",
        "virtax_api",
        "virtax_mark",
        "virtax_long_seconds",
        "release",
        "app_image",
        "database_image",
        "releases",
        "ai",
    ];
    let ai = match profile {
        "live" => Choice::read(fields)?,
        _ => Choice::Off,
    };
    for field in fields.keys() {
        if !COMMON.contains(&field.as_str())
            && !(profile == "live" && LIVE.contains(&field.as_str()))
            && !ai.has(field)
        {
            return Err(SettingsError::Field {
                field: field.clone(),
                problem: Problem::Unknown,
            });
        }
    }
    Ok(())
}

fn value<'a>(fields: &'a Map<String, Value>, field: &str) -> Result<&'a Value, SettingsError> {
    fields.get(field).ok_or_else(|| SettingsError::Field {
        field: field.into(),
        problem: Problem::Missing,
    })
}

fn word<'a>(fields: &'a Map<String, Value>, field: &str) -> Result<&'a str, SettingsError> {
    value(fields, field)?
        .as_str()
        .filter(|s| !s.is_empty())
        .ok_or_else(|| wrong(field))
}

fn number(fields: &Map<String, Value>, field: &str) -> Result<u32, SettingsError> {
    value(fields, field)?
        .as_u64()
        .and_then(|n| n.try_into().ok())
        .ok_or_else(|| wrong(field))
}

fn seconds(fields: &Map<String, Value>, field: &str) -> Result<Duration, SettingsError> {
    let seconds = number(fields, field)?;
    if seconds == 0 {
        return Err(wrong(field));
    }
    Ok(Duration::from_secs(u64::from(seconds)))
}

/// There is a pause before each restart. If all of them don't fit into the window, the first is
/// forgotten before the last, and work that always fails would be started again for ever.
fn restarts(fields: &Map<String, Value>) -> Result<Restarts, SettingsError> {
    let most = number(fields, "work_restarts")?;
    let within = seconds(fields, "work_restarts_within_seconds")?;
    if within <= PAUSE * most {
        return Err(wrong("work_restarts_within_seconds"));
    }
    Ok(Restarts { most, within })
}

/// It may be missing: then nobody is the owner.
fn owners(fields: &Map<String, Value>) -> Result<Vec<PersonId>, SettingsError> {
    let Some(value) = fields.get("owners") else {
        return Ok(vec![]);
    };
    let mut owners = Vec::new();
    for id in value.as_array().ok_or_else(|| wrong("owners"))? {
        let id = id.as_str().and_then(|id| PersonId::new(id).ok());
        let id = id.filter(|id| !owners.contains(id));
        owners.push(id.ok_or_else(|| wrong("owners"))?);
    }
    Ok(owners)
}

/// Whether only this computer reaches us. Browsers look for these names on their own computer, but the name is only
/// what a request says, and anybody can write it there. So the address on which we listen has to be one of this
/// computer too. We can't see a tunnel or a proxy that lets others in here.
fn only_here(host: &str, public_address: SocketAddr) -> bool {
    (host == "localhost" || host.ends_with(".localhost")) && public_address.ip().is_loopback()
}

/// It may be missing: then it is the school that the tests know.
fn school(fields: &Map<String, Value>) -> Result<LiveSchool, SettingsError> {
    match fields.get("school").map(Value::as_str) {
        None | Some(Some("test")) => Ok(LiveSchool::Test),
        Some(Some("demo")) => Ok(LiveSchool::Demo),
        Some(_) => Err(wrong("school")),
    }
}

/// It may be missing: then the class app runs. A package brings its own data, so there is no school to choose.
/// With the next contract of its app, it is a list.
fn package(fields: &Map<String, Value>) -> Result<Vec<PathBuf>, SettingsError> {
    let folders = match fields.get("package") {
        None => return Ok(Vec::new()),
        Some(Value::Array(folders)) if !folders.is_empty() => folders.as_slice(),
        Some(folder) => std::slice::from_ref(folder),
    };
    if fields.contains_key("school") {
        return Err(wrong("school"));
    }
    let folders = folders.iter().map(|folder| {
        let folder = folder.as_str().filter(|folder| !folder.is_empty());
        folder.map(PathBuf::from).ok_or_else(|| wrong("package"))
    });
    folders.collect()
}

fn scheme(fields: &Map<String, Value>, only_here: bool) -> Result<Scheme, SettingsError> {
    match word(fields, "scheme")? {
        "https" => Ok(Scheme::Https),
        "http" if only_here => Ok(Scheme::Http),
        "http" => Err(not_only_here("scheme")),
        _ => Err(wrong("scheme")),
    }
}

fn address(fields: &Map<String, Value>, field: &str) -> Result<SocketAddr, SettingsError> {
    word(fields, field)?.parse().map_err(|_| wrong(field))
}

pub(crate) fn dns_name(name: &str) -> bool {
    name.len() <= 253
        && name.split('.').all(|label| {
            !label.is_empty()
                && label.len() <= 63
                && label.starts_with(|c: char| c.is_ascii_alphanumeric())
                && label.ends_with(|c: char| c.is_ascii_alphanumeric())
                && label
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || c == b'-')
        })
}

fn secret(
    environment: &dyn Fn(&str) -> Option<OsString>,
    field: &str,
) -> Result<String, SettingsError> {
    let value = environment(field).ok_or_else(|| SettingsError::Field {
        field: field.into(),
        problem: Problem::Missing,
    })?;
    value.into_string().map_err(|_| wrong(field))
}

/// No port, or one that exists.
fn port_fits(url: &http::Uri) -> bool {
    let Some(authority) = url.authority() else {
        return false;
    };
    let port = authority
        .as_str()
        .rsplit('@')
        .next()
        .and_then(|address| address.strip_prefix(authority.host()));
    match port {
        Some("") => true,
        Some(port) => port
            .strip_prefix(':')
            .and_then(|port| port.parse::<u16>().ok())
            .is_some_and(|port| port != 0),
        None => false,
    }
}

fn real(
    fields: &Map<String, Value>,
    environment: &dyn Fn(&str) -> Option<OsString>,
    only_here: bool,
) -> Result<Real, SettingsError> {
    let ledger_file = word(fields, "ledger_file")?;
    Ok(Real {
        ledger_file: ledger_file.into(),
        package: package(fields)?,
        doorman_key: key(environment, DOORMAN_KEY, SHORTEST_KEY)?,
        database_password: key(environment, DATABASE_PASSWORD, SHORTEST_KEY)?,
        virtax: Virtax {
            api: virtax_api(fields)?,
            mark: virtax_mark(fields)?,
            long: virtax_long(fields)?,
            key: key(environment, VIRTAX_KEY, 1)?,
        },
        release: ReleaseId::new(word(fields, "release")?).map_err(|_| wrong("release"))?,
        app_image: image(fields, "app_image")?,
        database_image: image(fields, "database_image")?,
        releases: word(fields, "releases")?.into(),
        ai: ai::read(fields, environment, only_here)?,
    })
}

fn image(fields: &Map<String, Value>, field: &str) -> Result<ImageRef, SettingsError> {
    ImageRef::new(word(fields, field)?).map_err(|_| wrong(field))
}

/// It goes into a header, so it has no spaces and no line ends.
fn key(
    environment: &dyn Fn(&str) -> Option<OsString>,
    field: &str,
    shortest: usize,
) -> Result<Secret<String>, SettingsError> {
    let key = secret(environment, field)?;
    if !(shortest..=4096).contains(&key.len()) || !key.bytes().all(|c| c.is_ascii_graphic()) {
        return Err(wrong(field));
    }
    Ok(Secret::new(key))
}

/// For `load-school`, which reads nothing else.
pub fn database_url(
    environment: &dyn Fn(&str) -> Option<OsString>,
) -> Result<Secret<String>, SettingsError> {
    let database_url = secret(environment, DATABASE_URL)?;
    let parsed = database_url
        .parse::<http::Uri>()
        .map_err(|_| wrong(DATABASE_URL))?;
    if !matches!(parsed.scheme_str(), Some("postgres" | "postgresql"))
        || parsed.host().is_none_or(str::is_empty)
        || !port_fits(&parsed)
        || parsed.path().len() <= 1
    {
        return Err(wrong(DATABASE_URL));
    }
    Ok(Secret::new(database_url))
}

/// A name or an address, with or without `https://`. The adapter has the last word.
fn virtax_api(fields: &Map<String, Value>) -> Result<String, SettingsError> {
    let api = word(fields, "virtax_api")?;
    let parsed = api.parse::<http::Uri>().ok();
    let authority = parsed.as_ref().and_then(http::Uri::authority);
    if authority.is_none_or(|place| place.as_str().contains('@')) {
        return Err(wrong("virtax_api"));
    }
    Ok(api.to_owned())
}

fn virtax_mark(fields: &Map<String, Value>) -> Result<String, SettingsError> {
    let mark = word(fields, "virtax_mark")?;
    if mark.contains('.') || !dns_name(mark) {
        return Err(wrong("virtax_mark"));
    }
    Ok(mark.to_owned())
}

/// The adapter needs a minute at least.
fn virtax_long(fields: &Map<String, Value>) -> Result<Duration, SettingsError> {
    let long = seconds(fields, "virtax_long_seconds")?;
    if long < Duration::from_secs(60) {
        return Err(wrong("virtax_long_seconds"));
    }
    Ok(long)
}
