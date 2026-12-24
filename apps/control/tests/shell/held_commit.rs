//! A data request waits for no commit of somebody else. In run 12 of the update a page failed because its read
//! stood behind the commits of the update for 1.5 seconds, and the database itself took none.
//!
//! The ledger is the real one, on a file. One commit stands still on purpose: its transaction is open and its
//! pages are written, as while the disk syncs. It goes on only when the test says so.
//!
//! "Answered" means here: at the first look, without waiting for any other thread. That is how the test can do
//! without a clock, and not a rule. A ledger that answers from a second thread beside the commit would be right
//! too, and would need another test.

use crate::stage::{Classroom, MESSAGE, classroom_with};
use control::router::{Ended, Passes, Saves};
use control::shell::site::{Answered, Site};
use http::Method;
use std::future::poll_fn;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::task::Poll;
use tokio::sync::oneshot;
use tokio::task::JoinHandle;
use yours_access as access;
use yours_adapter_sqlite::{SqliteLedger, WriteProbe};
use yours_core::formats::class_app_v1::Read;
use yours_core::ids::{RequestId, UpdateId};
use yours_core::machine::{MachineRecord, MachineState};
use yours_core::operation::{Operation, OperationState, PlannedStep, StepState};
use yours_core::ports::ledger::{Ledger, LedgerError, OperationLog};
use yours_core::secret::Secret;
use yours_core::version::{UpdateRecord, UpdateState};
use yours_testkit::build::{Visitor, built, machine, operation, release};

/// Of one stage only, and gone after it.
struct Folder(PathBuf);

impl Folder {
    fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let number = NEXT.fetch_add(1, Ordering::Relaxed);
        let name = format!("yours-held-commit-{}-{number}", std::process::id());
        let path = std::env::temp_dir().join(name);
        std::fs::create_dir(&path).unwrap();
        Self(path)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The next commit stands still, if somebody waits to hear of it.
#[derive(Default)]
struct Disk(Mutex<Option<(oneshot::Sender<()>, mpsc::Receiver<()>)>>);

impl WriteProbe for Disk {
    fn uncommitted(&self) {
        let next = self.0.lock().unwrap().take();
        if let Some((stands, go_on)) = next {
            stands.send(()).unwrap();
            // An error is a test that is over.
            let _ = go_on.recv();
        }
    }

    fn committed(&self) -> Result<(), LedgerError> {
        Ok(())
    }
}

/// What an update writes while people use their versions. None of it is about the page of this classroom.
#[derive(Debug, Clone, Copy)]
enum Commit {
    StepOfAnOperation,
    OtherMachine,
    OtherVersion,
    Update,
}

const COMMITS: [Commit; 4] = [
    Commit::StepOfAnOperation,
    Commit::OtherMachine,
    Commit::OtherVersion,
    Commit::Update,
];

fn other_machine() -> MachineRecord {
    MachineRecord {
        id: machine("machine-of-a-test"),
        ..Visitor::new("teacher-1").machine()
    }
}

fn plan() -> Operation {
    Operation {
        id: operation("fork-of-a-test"),
        kind: "make-fork".to_owned(),
        input: serde_json::Value::Null,
        steps: vec![PlannedStep {
            name: "network".to_owned(),
            state: StepState::Waiting,
        }],
        state: OperationState::Open,
    }
}

fn update() -> UpdateRecord {
    UpdateRecord {
        id: UpdateId::new("update-1").unwrap(),
        from: release("release-1"),
        to: release("release-2"),
        state: UpdateState::Planned,
        switch: None,
        versions: [].into(),
        used_before: Default::default(),
        lost_switches: 0,
        later_copies: 0,
        without_the_owner: false,
        why_stopped: None,
        cleared_up: false,
    }
}

impl Commit {
    async fn write(self, ledger: &SqliteLedger) -> Result<(), LedgerError> {
        match self {
            Self::StepOfAnOperation => {
                let started = StepState::Started;
                ledger.set_step(&plan().id, 0, &started).await
            }
            Self::OtherMachine => {
                let mut row = other_machine();
                row.state = MachineState::Retiring;
                ledger.save_machine(&row).await
            }
            Self::OtherVersion => ledger.save_version(&built("version-of-a-test")).await,
            Self::Update => ledger.save_update(&update()).await,
        }
    }
}

struct Stage {
    room: Classroom,
    ledger: Arc<SqliteLedger>,
    disk: Arc<Disk>,
    _folder: Folder,
}

/// A commit that stands still until `finish`, or until the test ends.
struct Standing {
    go_on: mpsc::Sender<()>,
    write: JoinHandle<Result<(), LedgerError>>,
}

impl Standing {
    async fn finish(self) {
        self.go_on.send(()).unwrap();
        self.write.await.unwrap().unwrap();
    }
}

impl Stage {
    async fn new() -> Self {
        let folder = Folder::new();
        let disk = Arc::new(Disk::default());
        let path = folder.0.join("ledger.sqlite");
        let ledger = SqliteLedger::open_with_probe(&path, disk.clone()).await;
        let ledger = Arc::new(ledger.unwrap());
        ledger.add_operation(&plan()).await.unwrap();
        ledger.save_machine(&other_machine()).await.unwrap();
        let room = classroom_with("pupil-1", ledger.clone(), |live| live).await;
        let stage = Self {
            room,
            ledger,
            disk,
            _folder: folder,
        };
        // The page has been used before, as in run 12. Without a time limit: this one may wait for the disk.
        let pass = Secret::new(stage.room.pass.clone());
        let me = access::Operation::Read(Read::Me);
        let (access, id) = (&stage.room.access, machine("machine-1"));
        access.execute(&id, Some(&pass), &me).await.unwrap();
        stage
    }

    /// Comes back when this commit stands still.
    async fn hold(&self, commit: Commit) -> Standing {
        let (stands, reached) = oneshot::channel();
        let (go_on, wait) = mpsc::channel();
        *self.disk.0.lock().unwrap() = Some((stands, wait));
        let ledger = self.ledger.clone();
        let write = tokio::spawn(async move { commit.write(&ledger).await });
        reached.await.unwrap();
        Standing { go_on, write }
    }

    fn send(&self, what: What) -> Answered<'_> {
        self.room.endpoint.answer(match what {
            What::Read => self.room.read("/v1/me"),
            What::Save => self.room.save(Method::POST, "/v1/messages", MESSAGE),
        })
    }
}

#[derive(Debug, Clone, Copy)]
enum What {
    Read,
    Save,
}

#[tokio::test]
async fn a_data_request_is_answered_while_the_commit_of_somebody_else_stands_still() {
    let mut waited = Vec::new();
    for commit in COMMITS {
        for (what, good) in [(What::Read, 200), (What::Save, 201)] {
            let stage = Stage::new().await;
            let standing = stage.hold(commit).await;
            let mut request = stage.send(what);
            let first = poll_fn(|context| Poll::Ready(request.as_mut().poll(context))).await;
            standing.finish().await;
            match first {
                Poll::Ready(answer) => assert_eq!(answer.status(), good, "{what:?}, {commit:?}"),
                Poll::Pending => {
                    let status = request.await.status().as_u16();
                    waited.push(format!("{what:?} behind {commit:?}: {status} after it"));
                }
            }
        }
    }
    assert!(waited.is_empty(), "they waited for the commit: {waited:#?}");
}

/// What a person got in run 12: the app had no data, and showed its own error. Tokio's clock stands still and
/// jumps when everything waits, so the read is given up at once if it needs the commit.
#[tokio::test]
async fn a_page_is_not_refused_its_data_because_an_update_writes() {
    let stage = Stage::new().await;
    let standing = stage.hold(Commit::StepOfAnOperation).await;
    tokio::time::pause();
    let status = stage.send(What::Read).await.status().as_u16();
    let page = RequestId::new("request-1").unwrap();
    let ended = Passes::close(&*stage.room.access, &page);
    let in_time = Ended {
        saves: Saves::Known,
        data_took_too_long: false,
    };
    assert_eq!((status, ended), (200, in_time));
    standing.finish().await;
}
