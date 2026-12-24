//! The real machine, network, disk, point, room, workspace and page ports, on the virtax SDK. This is the only code
//! that talks to virtax.
//!
//! - Every call has a time limit. When it is over, the answer is `Unknown`.
//! - Before a thing is touched, it is read, and refused if it does not have our mark: virtax itself
//!   checks no labels.
//! - `error.rs` is the one place that turns an error of virtax into one of ours.

mod dial;
mod error;
mod files;
mod http;
mod labels;
mod machines;
mod points;
mod room;
mod stand;
mod stores;
mod stream;

use crate::error::{platform, refused, unknown};
use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::AtomicU64;
use std::time::Duration;
use tokio::sync::Mutex;
use yours_core::ports::platform::{PlatformError, Tag};
use yours_core::secret::Secret;

pub use crate::stream::MachineStream;

#[derive(Debug, Clone)]
pub struct Settings {
    /// The address of virtax's API.
    pub api: String,
    pub key: Secret<String>,
    /// The value of the label that says that a thing is ours. Two systems on one server need two
    /// marks, or they clean up each other's machines.
    pub mark: String,
    /// For a call that virtax answers at once.
    pub short: Duration,
    /// For a call that waits: until an image is fetched, a machine runs or sleeps, a point is ready.
    /// At least a minute: a removal can wait a sixth of it for a machine that falls asleep, and a
    /// stop after that takes half a minute.
    pub long: Duration,
    pub app: App,
}

/// Where the app is in every machine.
#[derive(Debug, Clone)]
pub struct App {
    /// The folder with `pages`, `lib` and `public`, without a `/` at its end.
    pub folder: String,
    pub port: u16,
}

/// Cloning it is cheap: all clones share one connection.
#[derive(Debug, Clone)]
pub struct Virtax {
    client: virtax::Client,
    mark: String,
    short: Duration,
    long: Duration,
    /// Held while virtax makes a disk from an image. When two disks need the same new image at the
    /// same moment, virtax 0.1.19 sometimes writes its layer twice, and then no machine can read it.
    image: Arc<Mutex<()>>,
    app: App,
    /// The time that the last written files got, in seconds. It only goes up.
    file_time: Arc<AtomicU64>,
}

impl Virtax {
    /// Nothing is sent yet, so a wrong key shows on the first call.
    pub async fn connect(settings: Settings) -> Result<Self, PlatformError> {
        if settings.mark.is_empty() {
            return Err(refused("the mark is empty"));
        }
        let api: virtax::Api = settings
            .api
            .parse()
            .map_err(|_| refused("the address of the API is not valid"))?;
        let key: virtax::ApiKey = settings
            .key
            .expose()
            .parse()
            .map_err(|_| refused("the API key is not valid"))?;
        let client = within(settings.short, async {
            virtax::Client::connect(&api, key).await.map_err(platform)
        });
        Ok(Self {
            client: client.await?,
            mark: settings.mark,
            short: settings.short,
            long: settings.long,
            image: Arc::default(),
            app: settings.app,
            file_time: Arc::default(),
        })
    }

    fn labels(&self, tag: &Tag) -> BTreeMap<String, String> {
        labels::of(&self.mark, tag)
    }

    fn check_ours(&self, labels: &BTreeMap<String, String>) -> Result<(), PlatformError> {
        if labels::is_ours(&self.mark, labels) {
            Ok(())
        } else {
            Err(refused("it is not ours"))
        }
    }
}

/// The call is dropped at its limit, but virtax may already have it, so the answer is `Unknown`.
async fn within<T>(
    limit: Duration,
    call: impl Future<Output = Result<T, PlatformError>>,
) -> Result<T, PlatformError> {
    match tokio::time::timeout(limit, call).await {
        Ok(answer) => answer,
        Err(_) => Err(unknown(format!("nothing within {limit:?}"))),
    }
}

/// Removing something that is gone is a success.
fn or_gone(answer: Result<(), PlatformError>) -> Result<(), PlatformError> {
    match answer {
        Err(PlatformError::Gone) => Ok(()),
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app() -> App {
        App {
            folder: "/app".to_owned(),
            port: 80,
        }
    }

    #[tokio::test(start_paused = true)]
    async fn a_call_without_an_answer_is_unknown() {
        let never = std::future::pending::<Result<(), PlatformError>>();
        let answer = within(Duration::from_secs(5), never).await;
        assert_eq!(answer, Err(unknown("nothing within 5s")));
    }

    #[test]
    fn only_what_is_gone_counts_as_removed() {
        assert_eq!(or_gone(Err(PlatformError::Gone)), Ok(()));
        let lost = Err(unknown("no answer"));
        assert_eq!(or_gone(lost.clone()), lost);
    }

    /// The worst mistake would be an empty list.
    #[tokio::test]
    async fn a_server_that_is_not_there_is_never_an_empty_list() {
        use yours_core::ports::platform::{Capacity, Disks, Machines, Networks, Points, Which};
        let settings = Settings {
            // Nothing listens on this address of our own computer.
            api: "127.0.0.2".to_owned(),
            key: Secret::new("key".to_owned()),
            mark: "mark".to_owned(),
            short: Duration::from_millis(200),
            long: Duration::from_millis(200),
            app: app(),
        };
        let virtax = Virtax::connect(settings).await.unwrap();
        let all = &Which::AllOurs;
        let (machines, points, networks, disks, room) = tokio::join!(
            Machines::list(&virtax, all),
            Points::list(&virtax, all),
            Networks::list(&virtax, all),
            Disks::list(&virtax, all),
            virtax.room(),
        );
        assert!(matches!(machines, Err(PlatformError::Unknown { .. })));
        assert!(matches!(points, Err(PlatformError::Unknown { .. })));
        assert!(matches!(networks, Err(PlatformError::Unknown { .. })));
        assert!(matches!(disks, Err(PlatformError::Unknown { .. })));
        assert!(matches!(room, Err(PlatformError::Unknown { .. })));
    }

    #[tokio::test]
    async fn wrong_settings_are_refused_without_showing_the_key() {
        let settings = |mark: &str, key: &str| Settings {
            api: "127.0.0.1".to_owned(),
            key: Secret::new(key.to_owned()),
            mark: mark.to_owned(),
            short: Duration::from_secs(1),
            long: Duration::from_secs(1),
            app: app(),
        };
        for settings in [settings("", "key"), settings("mark", "not a key")] {
            let error = Virtax::connect(settings).await.unwrap_err();
            assert!(matches!(error, PlatformError::Refused { .. }));
            assert!(!error.to_string().contains("not a key"));
        }
    }
}
