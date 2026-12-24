//! Why a wish has ended that stands on others, when one of them is gone or doesn't make its files any more. The person
//! reads that the owner has to look at it, and the owner finds the reason only in the log. A process of its own, because
//! the log belongs to the whole process.
#![allow(
    dead_code,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

// The stage of "Try it", with its first half. It names these as the crate does.
use yours_wishes::{accept, build, change};
#[path = "../src/accept/tests/outside.rs"]
mod outside;
#[path = "../src/accept/tests/stage.rs"]
mod stage;
#[path = "../src/versions_tests.rs"]
mod versions;

use accept::Problem;
use build::{End, No};
use stage::{Idea, Stage, ana, on_two_wishes};
use std::io::{self, Write};
use std::sync::{Arc, Mutex};
use tracing_subscriber::filter::LevelFilter;
use versions::{GONE, WRONG};
use yours_testkit::build::{version, wish};
use yours_testkit::run;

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

/// What this gives, and what the log has after it.
fn logged<T>(level: LevelFilter, work: impl FnOnce() -> T) -> (T, String) {
    let kept = Log::default();
    let writer = kept.clone();
    let log = tracing_subscriber::fmt()
        .with_max_level(level)
        .without_time()
        .with_ansi(false)
        .with_writer(move || writer.clone())
        .finish();
    let done = tracing::subscriber::with_default(log, work);
    let log = String::from_utf8(kept.0.lock().unwrap().clone()).unwrap();
    (done, log)
}

/// What happens to the versions below.
type Happens = Box<dyn Fn(&Stage)>;

/// Ana asks for `marks`, and the page of the wish asks once more how it stands. The answer: the reason for the owner.
fn a_first_build(stage: &Stage, idea: &Idea) -> String {
    let reason = |end: Result<End, build::NotYet>| match end {
        Ok(End::No(No::Owner { why })) => why,
        other => panic!("{other:?}"),
    };
    let why = reason(stage.ask(idea));
    let again = run(stage.builder().go_on(&version(idea.id)));
    assert_eq!(reason(again), why);
    why
}

/// `marks` has passed its check by then. Ana clicks twice on "Try it", and looks at the page of the wish.
fn try_it(happens: &Happens) -> String {
    let stage = on_two_wishes(false);
    stage.build(&Idea::marks());
    happens(&stage);
    let (trials, marks) = (stage.program(), version("marks"));
    let answers = [
        run(trials.start(&ana(), &marks)).map(drop),
        run(trials.start(&ana(), &marks)).map(drop),
        run(trials.look(&ana(), &marks)).map(drop),
    ];
    let [first, second, look] = answers.map(|answer| match answer {
        Err(Problem::Owner { why }) => why,
        other => panic!("{other:?}"),
    });
    assert_eq!([&second, &look], [&first; 2]);
    first
}

fn below() -> Vec<(String, Happens)> {
    let mut all: Vec<(String, Happens)> = vec![];
    for (what, goes) in GONE {
        let happens = move |stage: &Stage| stage.machines.change_version("steps", goes);
        all.push((format!("steps: {what}"), Box::new(happens)));
    }
    for (what, breaks) in WRONG {
        for id in ["steps", "plans"] {
            let happens = move |stage: &Stage| {
                let breaks = |row: &mut yours_core::version::VersionRecord| {
                    breaks(row.build.as_mut().unwrap());
                };
                stage.machines.change_version(id, breaks);
            };
            all.push((format!("{id}: {what}"), Box::new(happens)));
        }
    }
    all
}

/// One line has the wish and the whole reason, and nobody's code is in any other.
fn is_logged_once(what: &str, ends: &dyn Fn() -> String) {
    let (why, log) = logged(LevelFilter::INFO, ends);
    let is_it = |line: &&str| line.contains("marks") && line.contains(&why);
    let lines = log.lines().filter(is_it).count();
    assert_eq!(lines, 1, "{what}: {why:?}\n{log}");
    let (_, log) = logged(LevelFilter::TRACE, ends);
    assert!(!log.contains("secret"), "{what}:\n{log}");
}

#[test]
fn the_owner_finds_the_reason_in_the_log() {
    for (what, happens) in below() {
        is_logged_once(&format!("a first build, {what}"), &|| {
            let stage = on_two_wishes(false);
            happens(&stage);
            a_first_build(&stage, &Idea::marks())
        });
        is_logged_once(&format!("\"Try it\", {what}"), &|| try_it(&happens));
    }
    // Nothing has to be repaired then, and only the log can say so.
    is_logged_once("one wish too many", &|| {
        let stage = on_two_wishes(false);
        let mut parent = wish("plans");
        for number in 3..=32 {
            let id = format!("below-{number}");
            let page = format!("CHANGE 1\nNEW pages/{id}.php\nCONTENT\n{id}\nEND\nDONE\n");
            stage.machines.add_version(&id, parent, "release-1", &page);
            parent = wish(&id);
        }
        let idea = Idea {
            parent,
            ..Idea::marks()
        };
        a_first_build(&stage, &idea)
    });
}
