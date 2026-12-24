//! No name of a real person leaves the comparison: not in its reason, not in the log and not in what the update stores
//! (spec 05, "Names of people"). A process of its own, because the log belongs to the whole process.
#![allow(
    dead_code,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

#[path = "../run/held.rs"]
mod held;
#[path = "../run/held_fleet.rs"]
mod held_fleet;
#[path = "../run/outside.rs"]
mod outside;
#[path = "../record/site.rs"]
mod site;
#[path = "../run/stage.rs"]
mod stage;
#[path = "../run/turnstile.rs"]
mod turnstile;

use serde_json::json;
use site::{A, A_PLUS, B_PLUS};
use stage::{GOOD, a_wish};
use std::io::{self, Write};
use std::sync::{Arc, Mutex};
use tracing_subscriber::filter::LevelFilter;
use yours_core::ports::live::StoreError;
use yours_core::ports::updates::Compared;
use yours_core::ports::versions::CheckError;
use yours_core::version::Verdict;
use yours_updates::compare::compare;

#[derive(Clone, Default)]
struct Log(Arc<Mutex<Vec<u8>>>);

impl Write for Log {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(bytes);
        Ok(bytes.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// Everything that the log hears meanwhile, at the lowest level.
fn logged<T>(act: impl FnOnce() -> T) -> (T, String) {
    let kept = Log::default();
    let writer = kept.clone();
    let log = tracing_subscriber::fmt()
        .with_max_level(LevelFilter::TRACE)
        .with_ansi(false)
        .with_writer(move || writer.clone())
        .finish();
    let done = tracing::subscriber::with_default(log, || {
        tracing::trace!("the log hears us");
        act()
    });
    let kept = String::from_utf8(kept.0.lock().unwrap().clone()).unwrap();
    assert!(kept.contains("the log hears us"), "{kept}");
    (done, kept)
}

/// The school of the copy. Nico is in our own test school too, and Zoe is not.
const COPY: [(&str, &str); 3] = [
    ("pupil-1", "Ana Mără"),
    ("pupil-4", "Nico Fenn"),
    ("pupil-7", "Zoe Quill"),
];

fn names_nobody(text: &str, what: &str) {
    for (id, name) in COPY {
        // Bytes that are printed as they are look like this.
        let bytes = format!("{:?}", name.as_bytes());
        let mut private = vec![name, bytes.trim_matches(['[', ']'])];
        // The first one plays the journey, and a step may say who does it.
        private.extend((id != "pupil-1").then_some(id));
        for private in private {
            assert!(!text.contains(private), "{what} has {private}: {text}");
        }
    }
}

/// The old version shows a page of the wish, and the new one shows this too.
fn compares(shown: &str, school: Option<StoreError>) -> Result<Compared, CheckError> {
    let mut stage = site::stage(json!([{ "open": "/" }]));
    stage.compare = compare;
    stage.school_of(A, school.map_or(Ok(site::people(&COPY)), Err));
    stage.all("GET /", site::html("<h1>Page unavailable</h1>"));
    stage.at(A_PLUS, "GET /", site::html("<h1>Deadline</h1>"));
    let page = site::html(&format!("<h1>Due date</h1>{shown}"));
    stage.at(B_PLUS, "GET /", page);
    stage.compares()
}

/// One test, so that nothing else runs in this process meanwhile.
#[test]
fn no_name_is_in_a_reason_or_in_the_log_or_in_what_the_update_stores() {
    for (id, name) in &COPY[1..] {
        let shown = format!("<!-- {name}, {id} -->");
        let (stopped, log) = logged(|| compares(&shown, None).unwrap());
        names_nobody(&log, "the log of the comparison");
        names_nobody(&format!("{stopped:?}"), "what the comparison says");
        assert_eq!(stopped.verdict, Verdict::Failed, "{name}");
        assert!(stopped.failure.is_some(), "the next try has to hear why");

        // The whole update, with this answer of the comparison.
        let stage = stage::Stage::new(&[a_wish("steps", &["pupil-1"], &[GOOD, GOOD], None)]);
        stage.four_way.says.next((), stopped);
        let (_, log) = logged(|| stage.updates());
        names_nobody(&log, "the log of the update");
        let orders = format!("{:?}", stage.builds.orders());
        assert!(
            orders.contains("it names a person"),
            "the AI hears the reason: {orders}"
        );
        names_nobody(&orders, "what the AI hears");
        names_nobody(&format!("{:?}", stage.record()), "the row of the update");
    }

    // The question itself fails. Then nobody knows whom the version names.
    let away = StoreError::Failed {
        why: "the database is away".to_owned(),
    };
    let shown = "<!-- Zoe Quill, pupil-7 -->";
    let (ended, log) = logged(|| compares(shown, Some(away)));
    names_nobody(&log, "the log after a failure");
    names_nobody(&format!("{ended:?}"), "the error");
    assert!(ended.is_err(), "nobody was asked: {ended:?}");
}
