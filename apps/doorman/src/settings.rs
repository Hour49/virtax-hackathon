//! What the worker and the operator say at start. An error names the setting, never its value.

use std::net::{Ipv4Addr, SocketAddr};
use std::path::PathBuf;
use std::time::Duration;

use doorman::{Config, Limits};
use yours_core::secret::Secret;

/// virtax gives a host service these two arguments, after those of the cluster file.
const LISTEN: &str = "--listen=";
const WORKER: &str = "--worker=";
/// Where `control` waits for us, for example 127.0.0.1:9000.
const CONTROL: &str = "DOORMAN_CONTROL";
/// The same as control's `CONTROL_DOORMAN_KEY`. In the cluster file it is a secret of a store.
const KEY: &str = "DOORMAN_KEY";
/// What control accepts as a key.
const KEY_LENGTHS: std::ops::RangeInclusive<usize> = 32..=4096;
const PORT: u16 = 80;

/// The app waits 4 seconds for an answer. Two lookups and control take at most 3.5, so the app
/// hears from us that something failed, and does not have to guess.
const LIMITS: Limits = Limits {
    // A pass has at most 4 KiB, and the app sends a handful of short headers with it.
    header_bytes: 16 * 1024,
    // These two are in contracts/class-app-v1.
    body_bytes: 1024 * 1024,
    response_bytes: 5 * 1024 * 1024,
    // The app's Apache has 4 workers, and each asks one thing at a time.
    per_address_connections: 8,
    // 32 machines at their limit. If each held the largest request and the largest answer, that
    // would be 1.5 GiB. One machine can hold 48 MiB.
    total_connections: 256,
    // Mostly 0.2 ms, but up to 0.58 s while the worker makes and removes forks (results/README.md).
    // Two slow ones in one request are rare, so they share this.
    identity_timeout: Duration::from_millis(1500),
    // An app sends its request in one go. This leaves room for a machine on a busy server.
    request_timeout: Duration::from_secs(5),
    control_timeout: Duration::from_secs(2),
};

pub struct Settings {
    pub listen: SocketAddr,
    pub worker: PathBuf,
    pub config: Config,
}

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
#[error("{0} is missing or wrong")]
pub struct Wrong(&'static str);

impl Settings {
    pub fn read(
        arguments: impl Iterator<Item = String>,
        environment: &dyn Fn(&str) -> Option<String>,
    ) -> Result<Self, Wrong> {
        let (mut listen, mut worker) = (None, None);
        for argument in arguments {
            // The last one counts, because the worker adds its own at the end.
            if let Some(value) = argument.strip_prefix(LISTEN) {
                listen = Some(value.parse::<Ipv4Addr>().map_err(|_| Wrong(LISTEN))?);
            } else if let Some(value) = argument.strip_prefix(WORKER) {
                worker = Some(PathBuf::from(value));
            }
        }
        // The key travels as plain text, so control must be on this server.
        let control = environment(CONTROL)
            .and_then(|value| value.parse::<SocketAddr>().ok())
            .filter(|address| address.ip().is_loopback() && address.port() != 0)
            .ok_or(Wrong(CONTROL))?;
        let key = environment(KEY)
            .filter(|key| KEY_LENGTHS.contains(&key.len()))
            .filter(|key| key.bytes().all(|byte| byte.is_ascii_graphic()))
            .ok_or(Wrong(KEY))?;
        Ok(Self {
            listen: SocketAddr::from((listen.ok_or(Wrong(LISTEN))?, PORT)),
            worker: worker
                .filter(|path| path.is_absolute())
                .ok_or(Wrong(WORKER))?,
            config: Config {
                control,
                key: Secret::new(key),
                limits: LIMITS,
            },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GOOD_KEY: &str = "a-key-for-tests-with-32-letters!";
    const ARGUMENTS: [&str; 3] = [
        "/doorman",
        "--listen=10.64.255.201",
        "--worker=/run/worker.sock",
    ];

    fn read(
        arguments: &[&str],
        control: Option<&str>,
        key: Option<&str>,
    ) -> Result<Settings, Wrong> {
        let arguments = arguments.iter().map(|text| (*text).to_owned());
        Settings::read(arguments, &|name| {
            let value = match name {
                CONTROL => control,
                KEY => key,
                _ => None,
            };
            value.map(str::to_owned)
        })
    }

    #[test]
    fn good_settings_are_read_and_the_last_argument_counts() {
        let mut arguments = vec!["--listen=10.0.0.1"];
        arguments.extend(ARGUMENTS);
        let settings = read(&arguments, Some("127.0.0.1:9000"), Some(GOOD_KEY)).unwrap();
        assert_eq!(settings.listen, "10.64.255.201:80".parse().unwrap());
        assert_eq!(settings.worker, PathBuf::from("/run/worker.sock"));
        assert_eq!(settings.config.control, "127.0.0.1:9000".parse().unwrap());
        assert_eq!(settings.config.key.expose(), GOOD_KEY);
    }

    #[test]
    fn a_wrong_setting_is_named_and_its_value_is_not() {
        let control = Some("127.0.0.1:9000");
        let key = Some(GOOD_KEY);
        let long = "k".repeat(4097);
        let cases = [
            (vec!["--worker=/run/w.sock"], control, key, LISTEN),
            (
                vec!["--listen=private", "--worker=/run/w.sock"],
                control,
                key,
                LISTEN,
            ),
            (vec!["--listen=10.0.0.1"], control, key, WORKER),
            (
                vec!["--listen=10.0.0.1", "--worker=private"],
                control,
                key,
                WORKER,
            ),
            (ARGUMENTS.to_vec(), None, key, CONTROL),
            (ARGUMENTS.to_vec(), Some("private"), key, CONTROL),
            (ARGUMENTS.to_vec(), Some("127.0.0.1:0"), key, CONTROL),
            // Not on this server.
            (ARGUMENTS.to_vec(), Some("10.0.2.15:9000"), key, CONTROL),
            (ARGUMENTS.to_vec(), Some("0.0.0.0:9000"), key, CONTROL),
            (ARGUMENTS.to_vec(), control, None, KEY),
            (ARGUMENTS.to_vec(), control, Some("private"), KEY),
            (ARGUMENTS.to_vec(), control, Some(&long), KEY),
            (
                ARGUMENTS.to_vec(),
                control,
                Some("private key with spaces, 36 letters.."),
                KEY,
            ),
        ];
        for (arguments, control, key, name) in cases {
            let Err(error) = read(&arguments, control, key) else {
                panic!("accepted: {arguments:?} {control:?} {key:?}");
            };
            assert_eq!(error, Wrong(name));
            assert_eq!(error.to_string(), format!("{name} is missing or wrong"));
        }
    }

    #[test]
    fn the_app_hears_from_us_before_it_stops_waiting() {
        let at_most = LIMITS.identity_timeout + LIMITS.control_timeout;
        assert!(at_most <= Duration::from_millis(3500));
    }
}
