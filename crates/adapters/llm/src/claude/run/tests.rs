//! What the tests of the whole way (`src/tests/claude`) don't show: what is left alone, and who else can hold
//! a run up.

use super::*;
use crate::{Claude, Client, OpenError, Paid, Settings, Way};
use std::collections::BTreeMap;
use std::os::unix::fs::symlink;
use yours_core::secret::Secret;

/// Only a test that would fail anyway waits so long.
const TOO_LONG: Duration = Duration::from_secs(10);

/// Goes away with the test.
struct Place(PathBuf);

impl Place {
    fn new(name: &str) -> Self {
        let name = format!("yours-run-{}-{name}", std::process::id());
        let path = std::env::temp_dir().join(name);
        fs::create_dir(&path).unwrap();
        fs::create_dir(path.join("scratch")).unwrap();
        Self(path)
    }

    fn scratch(&self) -> PathBuf {
        self.0.join("scratch")
    }

    fn settings(&self) -> Settings {
        let claude = Claude {
            program: "/nothing/claude".into(),
            config: self.0.join("config"),
            address: Secret::new("ana@example.com".to_owned()),
            scratch: self.scratch(),
        };
        Settings {
            folder: self.0.clone(),
            paid: Some(Paid {
                way: Way::Claude(claude),
                prices: BTreeMap::new(),
                cap_micro_dollars: 0,
            }),
        }
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn shell(code: &str) -> Command {
    let mut command = Command::new("/bin/sh");
    command.args(["-c", code]);
    command
}

#[test]
fn a_start_removes_only_our_own_folders() {
    let place = Place::new("clearing");
    let (outside, scratch) = (place.0.join("outside"), place.scratch());
    fs::create_dir(&outside).unwrap();
    fs::write(outside.join("precious"), "").unwrap();
    // The name of a run, but we never make links.
    symlink(&outside, scratch.join("ask-1")).unwrap();
    // A run of ours, with a way out in it.
    fs::create_dir_all(scratch.join("ask-2/work")).unwrap();
    symlink(&outside, scratch.join("ask-2/work/out")).unwrap();
    fs::write(scratch.join("ask-3"), "a file").unwrap();
    for name in ["ask-", "ask-+4", "ask-4x", "ask-٤", "task-5"] {
        fs::create_dir(scratch.join(name)).unwrap();
    }

    assert_eq!(open(&scratch), Ok(scratch.canonicalize().unwrap()));
    assert!(outside.join("precious").exists(), "it went through a link");
    let left = fs::read_dir(&scratch).unwrap();
    let mut left: Vec<_> = left.map(|entry| entry.unwrap().file_name()).collect();
    left.sort();
    let others = [
        "ask-", "ask-+4", "ask-1", "ask-3", "ask-4x", "ask-٤", "task-5",
    ];
    assert_eq!(left, others);
}

/// A second `control`, started by mistake, must not remove what the first one is using.
#[test]
fn a_second_client_leaves_the_runs_of_the_first_alone() {
    let place = Place::new("second");
    let first_line = "{\"spent_before_micro_dollars\":0}\n";
    fs::write(place.0.join("spent.jsonl"), first_line).unwrap();
    let first = Client::open(place.settings()).unwrap();
    let running = place.scratch().join("ask-7");
    fs::create_dir(&running).unwrap();

    let second = Client::open(place.settings()).err();
    assert_eq!(second, Some(OpenError::InUse));
    assert!(running.exists());

    drop(first);
    Client::open(place.settings()).unwrap();
    assert!(!running.exists());
}

/// It has answered, and a child of it still holds the pipes. The answer must not wait for that child.
#[tokio::test]
async fn a_child_that_holds_the_pipes_doesnt_hold_up_the_answer() {
    let place = Place::new("pipes");
    let folder = Folder::new(&place.scratch(), "").unwrap();
    let command = shell("trap '' TERM; sleep 30 & echo answer; echo noise >&2; exit 3");
    // More than fits into a pipe, and nobody reads it.
    let input = vec![b'x'; 1 << 20];
    let run = tokio::time::timeout(TOO_LONG, run(command, folder, &input)).await;
    let ended = run.expect("the child holds it up").unwrap();
    assert_eq!(ended.output.unwrap(), b"answer\n");
    assert_eq!(ended.noise, b"noise\n");
    // Killing the rest doesn't change how it ended itself.
    assert_eq!(ended.status.unwrap().code(), Some(3));
    let left = fs::read_dir(place.scratch()).unwrap().count();
    assert_eq!(left, 0, "the folder is gone before the answer is there");
}

#[tokio::test]
async fn an_output_of_exactly_4_mib_is_whole() {
    let place = Place::new("size");
    for (bytes, is_whole) in [(MAX_OUTPUT, true), (MAX_OUTPUT + 1, false)] {
        let folder = Folder::new(&place.scratch(), "").unwrap();
        let command = shell(&format!("head -c {bytes} /dev/zero"));
        let ended = run(command, folder, b"").await.unwrap();
        assert_eq!(ended.output.is_ok(), is_whole, "{bytes}");
    }
}
