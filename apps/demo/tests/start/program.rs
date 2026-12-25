//! The demo in this process, on the stand-in for Docker.

use crate::browser::between;
use crate::docker::StandIn;
use control::frame::escape;
use demo::MOST_NEW;
use demo::cast::SAYS;
use demo::recorded::{FAMILY, Recorded};
use demo::run::Run;
use demo::start::{Failed, LEAST_MEMORY, READY, Settings, run};
use std::io;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{Notify, watch};
use tokio::task::JoinHandle;
use tokio::time::timeout;
use yours_core::access::Role;
use yours_core::formats::check::Check;

/// This process, but begun at another time: a program that has ended.
pub fn over() -> Run {
    let process = std::process::id();
    Run {
        process,
        started: 1,
    }
}

/// A process that still runs, as the label has to name it.
pub fn run_of(process: u32) -> Run {
    let stat = std::fs::read_to_string(format!("/proc/{process}/stat")).unwrap();
    // The state comes after the name and is field 3. The start time is field 22.
    let (_, fields) = stat.rsplit_once(") ").unwrap();
    let started = fields.split(' ').nth(19).unwrap().parse().unwrap();
    Run { process, started }
}

/// This test program.
pub fn alive() -> Run {
    run_of(std::process::id())
}

pub fn settings(run: Run) -> Settings {
    Settings {
        run,
        port: 0,
        check: false,
        app: PathBuf::from(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../guests/class-app"
        )),
        system: "linux",
        free_memory: Some(LEAST_MEMORY),
        recorded: recorded(),
        owner_checks: vec![owner_check(
            r#"{"expect_text":{"target":{"page":true},"contains":"Hello, Toma Brin."}}"#,
        )],
        most_new: MOST_NEW,
    }
}

/// A check of the owner that fits the app of the stand-in: this is so on Toma's first page.
pub fn owner_check(expect: &str) -> Check {
    let check = format!(
        r#"{{"version":1,"names":{{"links":[],"headings":[],"labels":[],"records":[]}},"scenes":[{{"as":"teacher-2","steps":[{{"open":"/"}},{expect}]}}]}}"#
    );
    serde_json::from_str(&check).unwrap()
}

/// What each wish of these tests adds to the first page.
pub const PARROT: &str = "It can talk.";

/// The answers of `demo::recorded::recorded` need the real app. These fit the one of the stand-in.
pub fn recorded() -> Vec<Recorded> {
    let wish = |role, person: &str, words: &str| {
        let steps = format!(
            r#"{{"open":"/"}},{{"expect_text":{{"target":{{"heading":"Parrot"}},"contains":"{PARROT}"}}}}"#
        );
        Recorded {
            role,
            words: words.to_owned(),
            check: format!(
                r#"{{"says":"The test looks for the parrot.","check":{{"version":1,"names":{{"links":[],"headings":["Parrot"],"labels":[],"records":[]}},"scenes":[{{"as":"{person}","steps":[{steps}]}}]}}}}"#
            ),
            code: format!(
                "CHANGE 1\nNEW pages/wish.php\nCONTENT\n<section><h2>Parrot</h2><p>{PARROT}</p>\n{}</section>\nEND\nDONE",
                if role == Role::Pupil {
                    format!("<p>kept under {FAMILY}</p>\n")
                } else {
                    String::new()
                }
            ),
        }
    };
    vec![
        wish(Role::Pupil, "pupil-3", "Give me a parrot for my tasks."),
        wish(Role::Teacher, "teacher-2", "Give me a parrot for my class."),
        wish(Role::Parent, "parent-1", "Give me a parrot for the week."),
    ]
}

/// The sentence on top of each page of ours, as it stands in the HTML: an apostrophe is written in another way there.
pub fn on_top() -> String {
    escape(SAYS)
}

struct Said(watch::Sender<String>);

impl io::Write for Said {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let text = std::str::from_utf8(bytes).map_err(io::Error::other)?;
        self.0.send_modify(|said| said.push_str(text));
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

pub struct Demo {
    task: JoinHandle<Result<(), Failed>>,
    stop: Arc<Notify>,
    pub said: watch::Receiver<String>,
}

pub fn begin(docker: StandIn, settings: Settings) -> Demo {
    let (says, said) = watch::channel(String::new());
    let (stop, killed) = (docker.stop.clone(), docker.killed.clone());
    let task = {
        let stop = stop.clone();
        tokio::spawn(async move {
            let mut says = Said(says);
            let whole = run(settings, Arc::new(docker), &mut says, stop.notified());
            tokio::select! {
                ended = whole => ended,
                // Nothing of it goes on, not even its cleanup.
                () = killed.notified() => Ok(()),
            }
        })
    };
    Demo { task, stop, said }
}

impl Demo {
    /// Until it says what to open. If it ends before that, the test ends here.
    pub async fn is_ready(&mut self) -> SocketAddr {
        // An error: the program has ended, and nothing more will be said.
        let ready = self.said.wait_for(|said| said.contains(READY)).await;
        let is_ready = ready.is_ok();
        drop(ready);
        let said = self.says();
        if !is_ready {
            let ended = (&mut self.task).await.unwrap();
            panic!("it ended with {ended:?} and was never ready. It said: {said:?}");
        }
        let port = between(&said, "http://app.localhost:", " ").parse();
        SocketAddr::from(([127, 0, 0, 1], port.unwrap()))
    }

    /// Until it has said this.
    pub async fn waits_for(&mut self, text: &str) {
        let said = self.said.wait_for(|said| said.contains(text));
        let said = timeout(Duration::from_secs(60), said).await;
        let is_said = matches!(said, Ok(Ok(_)));
        drop(said);
        assert!(is_said, "no {text:?} in {}", self.says());
    }

    pub fn says(&self) -> String {
        self.said.borrow().clone()
    }

    /// How many lines stand there with an "ok".
    pub fn oks(&self) -> usize {
        self.says()
            .lines()
            .filter(|line| line.starts_with("  ok  "))
            .count()
    }

    /// The time is only there so that a fault ends the test.
    pub async fn ends(&mut self) -> Result<(), Failed> {
        let ended = timeout(Duration::from_secs(60), &mut self.task).await;
        ended.expect("it does not end").unwrap()
    }

    /// Without being asked to. A demo that gets ready would wait for Ctrl-C.
    pub async fn ends_by_itself(&mut self) -> Result<(), Failed> {
        // It is never told: the program ended before.
        let ready = self.said.wait_for(|said| said.contains(READY)).await;
        assert!(ready.is_err(), "it is ready, and had to end");
        drop(ready);
        self.ends().await
    }

    /// Ctrl-C.
    pub async fn stops(&mut self) -> Result<(), Failed> {
        self.stop.notify_one();
        self.ends().await
    }
}
