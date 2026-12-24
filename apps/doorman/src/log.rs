//! Writes our own lines to standard error, which the worker keeps in a file. What the libraries
//! say stays out, because it can hold parts of a request.

use std::fmt::{Debug, Write as _};
use std::io::Write as _;
use std::time::{SystemTime, UNIX_EPOCH};

use tracing::field::{Field, Visit};
use tracing::span::{Attributes, Id, Record};
use tracing::{Event, Level, Metadata, Subscriber};

/// Our crate's name, in the library and in this program.
const OURS: &str = "doorman";

pub struct Lines<W>(pub W);

/// A log that cannot be written must not stop the doorman.
pub fn to_stderr(line: &str) {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    let _ = writeln!(std::io::stderr(), "{} {line}", now.as_secs());
}

impl<W: Fn(&str) + 'static> Subscriber for Lines<W>
where
    Self: Send + Sync,
{
    fn enabled(&self, of: &Metadata<'_>) -> bool {
        of.is_event() && *of.level() <= Level::INFO && of.target().split("::").next() == Some(OURS)
    }

    fn event(&self, event: &Event<'_>) {
        let mut line = Line(event.metadata().level().to_string());
        event.record(&mut line);
        (self.0)(&line.0);
    }

    // We use no spans.
    fn new_span(&self, _: &Attributes<'_>) -> Id {
        Id::from_u64(1)
    }
    fn record(&self, _: &Id, _: &Record<'_>) {}
    fn record_follows_from(&self, _: &Id, _: &Id) {}
    fn enter(&self, _: &Id) {}
    fn exit(&self, _: &Id) {}
}

struct Line(String);

impl Visit for Line {
    fn record_debug(&mut self, field: &Field, value: &dyn Debug) {
        // Writing to a text cannot fail.
        let _ = match field.name() {
            "message" => write!(self.0, " {value:?}"),
            name => write!(self.0, " {name}={value:?}"),
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    #[test]
    fn only_our_own_lines_are_written() {
        let written = Arc::new(Mutex::new(Vec::new()));
        let lines = written.clone();
        let subscriber = Lines(move |line: &str| lines.lock().unwrap().push(line.to_owned()));
        tracing::subscriber::with_default(subscriber, || {
            tracing::warn!(why = "a reason", "refused");
            tracing::warn!(target: "doorman::door", "ours too");
            tracing::debug!("too detailed");
            tracing::error!(target: "hyper::proto", header = "private", "a library");
            tracing::error!(target: "doorman_like", "somebody else");
        });
        assert_eq!(
            *written.lock().unwrap(),
            [r#"WARN refused why="a reason""#, "WARN ours too"]
        );
    }
}
