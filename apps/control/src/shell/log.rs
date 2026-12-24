//! What may be in the log.

use tracing_subscriber::filter::{LevelFilter, filter_fn};
use tracing_subscriber::fmt::{MakeWriter, layer};
use tracing_subscriber::layer::SubscriberExt;

/// They read pages of people, and write the words of a page to the log.
const NEVER: [&str; 4] = ["html5ever", "markup5ever", "scraper", "selectors"];

/// The log of the program, with nothing from `NEVER`, however much is asked for.
pub fn log<W>(most: LevelFilter, writer: W) -> impl tracing::Subscriber + Send + Sync
where
    W: for<'a> MakeWriter<'a> + Send + Sync + 'static,
{
    tracing_subscriber::registry()
        .with(most)
        .with(filter_fn(|line| {
            let from = line.target().split("::").next().unwrap_or_default();
            !NEVER.contains(&from)
        }))
        .with(layer().without_time().with_ansi(false).with_writer(writer))
}
