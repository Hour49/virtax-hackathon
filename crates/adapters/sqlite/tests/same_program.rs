//! What a read says in the program that writes: also when the write was cancelled, is still running or ended with
//! an error, and when the ledger's thread is gone. The answer has to be what a new start would read from the file,
//! for every write of the port that is not the journal of operations.
//!
//! The ledger may keep rows in memory. These are the ways in which an old one could come out of it.
//!
//! No clock: the ledger's thread stands still until the test lets it go.
#![allow(clippy::unwrap_used, clippy::panic)]

use std::collections::VecDeque;
use std::fmt::Debug;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::task::{Context, Poll, Wake, Waker};
use std::thread::{self, ThreadId};
use tempfile::TempDir;
use tokio::sync::OnceCell;
use yours_adapter_sqlite::{SqliteLedger, WriteProbe};
use yours_core::Answer;
use yours_core::formats::release::{AppSource, AssetPath};
use yours_core::ids::{BuildHash, Hash, UpdateId};
use yours_core::machine::{MachineRecord, MachineState};
use yours_core::ports::ledger::{Ledger, LedgerError};
use yours_core::sharing::{FactoryPart, FactoryReport, Open, Outcome, SharedWish};
use yours_core::version::{Approval, Base, Sharing, UpdateRecord, UpdateState, WishState};
use yours_testkit::build::{Visitor, asked, at, family, machine, person, point, release, version};

/// Where the ledger's thread stands still, once.
struct Stop {
    stands: mpsc::Sender<()>,
    go_on: mpsc::Receiver<()>,
}

/// The thread stands still from `stands` on, until this is dropped.
struct Standing {
    stands: mpsc::Receiver<()>,
    _go_on: mpsc::Sender<()>,
}

fn a_stop() -> (Stop, Standing) {
    let (stands, reached) = mpsc::channel();
    let (go_on, wait) = mpsc::channel();
    let stop = Stop {
        stands,
        go_on: wait,
    };
    let standing = Standing {
        stands: reached,
        _go_on: go_on,
    };
    (stop, standing)
}

impl Stop {
    fn here(self) {
        // Errors are a test that is over.
        let _ = self.stands.send(());
        let _ = self.go_on.recv();
    }
}

/// The next stops, one for each time that the thread comes by.
#[derive(Default)]
struct Gate(Mutex<VecDeque<Stop>>);

impl Gate {
    fn stops(&self) -> Standing {
        let (stop, standing) = a_stop();
        self.0.lock().unwrap().push_back(stop);
        standing
    }

    fn pass(&self) {
        let next = self.0.lock().unwrap().pop_front();
        if let Some(stop) = next {
            stop.here();
        }
    }
}

#[derive(Default)]
struct Disk {
    /// The transaction is open and its pages are written.
    in_the_commit: Gate,
    /// The row is on the disk, and nobody has heard of it.
    after_the_commit: Gate,
    loses_the_answer: AtomicBool,
    panics: AtomicBool,
}

impl WriteProbe for Disk {
    fn uncommitted(&self) {
        self.in_the_commit.pass();
    }

    fn committed(&self) -> Result<(), LedgerError> {
        self.after_the_commit.pass();
        assert!(!self.panics.load(Ordering::SeqCst), "a planned panic");
        match self.loses_the_answer.swap(false, Ordering::SeqCst) {
            true => Err(LedgerError::Failed {
                why: "the answer got lost".to_owned(),
            }),
            false => Ok(()),
        }
    }
}

/// Stops the ledger's thread at the moment when it answers a call: it wakes the caller itself.
struct StopsAtTheAnswer {
    caller: ThreadId,
    stop: Mutex<Option<Stop>>,
}

impl StopsAtTheAnswer {
    fn waker() -> (Waker, Standing) {
        let (stop, standing) = a_stop();
        let waker = Self {
            caller: thread::current().id(),
            stop: Mutex::new(Some(stop)),
        };
        (Arc::new(waker).into(), standing)
    }
}

impl Wake for StopsAtTheAnswer {
    fn wake(self: Arc<Self>) {
        if thread::current().id() == self.caller {
            return;
        }
        let stop = self.stop.lock().unwrap().take();
        if let Some(stop) = stop {
            stop.here();
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Write {
    AddMachine,
    SaveMachine,
    MachineIsGone,
    AddVersion,
    SaveVersion,
    ReplaceVersion,
    SetSharing,
    AddUpdate,
    SaveUpdate,
    ReplaceUpdate,
    AddApproval,
    ApproveAgain,
    TakeBack,
    AddBase,
    SaveBase,
    RemoveBase,
    AddSharedWish,
    SetFactoryReport,
    AddJoined,
    ChangeOpen,
}

use Write::*;

const ALL: [Write; 20] = [
    AddMachine,
    SaveMachine,
    MachineIsGone,
    AddVersion,
    SaveVersion,
    ReplaceVersion,
    SetSharing,
    AddUpdate,
    SaveUpdate,
    ReplaceUpdate,
    AddApproval,
    ApproveAgain,
    TakeBack,
    AddBase,
    SaveBase,
    RemoveBase,
    AddSharedWish,
    SetFactoryReport,
    AddJoined,
    ChangeOpen,
];

fn a_machine(id: &str, state: MachineState) -> MachineRecord {
    MachineRecord {
        id: machine(id),
        state,
        ..Visitor::new("ana").machine()
    }
}

fn an_update(id: &str, state: UpdateState) -> UpdateRecord {
    UpdateRecord {
        id: UpdateId::new(id).unwrap(),
        from: release("release-1"),
        to: release("release-2"),
        state,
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

fn build(id: &str) -> BuildHash {
    BuildHash(Hash::of(id.as_bytes()))
}

fn a_yes(id: &str, by: &str) -> Approval {
    Approval {
        build: build(id),
        by: person(by),
        at: at(1),
        taken_back: None,
    }
}

fn a_base(id: &str, clean: &str) -> Base {
    Base {
        release: release(id),
        app: AppSource::Source {
            path: AssetPath::new("app/main.tar").unwrap(),
            sha256: Hash::of(b"app"),
        },
        point: point(clean),
        school: point("a-school"),
    }
}

fn a_shared_wish(id: &str) -> SharedWish {
    SharedWish {
        family: family(id),
        wishes: Vec::new(),
        joined: [person("ana")].into(),
        factory: None,
        open: None,
    }
}

fn debug(answer: impl Debug) -> String {
    format!("{answer:?}")
}

impl Write {
    /// The row that it is about. "there" and "neighbour" are there before.
    fn row(self) -> &'static str {
        match self {
            AddMachine | AddVersion | AddUpdate | AddApproval | AddBase | AddSharedWish => "new",
            SaveMachine | MachineIsGone | SaveVersion | ReplaceVersion | SetSharing
            | SaveUpdate | ReplaceUpdate | ApproveAgain | TakeBack | SaveBase | RemoveBase
            | SetFactoryReport | AddJoined | ChangeOpen => "there",
        }
    }

    fn act(self, ledger: &SqliteLedger) -> Answer<'_, (), LedgerError> {
        let id = self.row();
        Box::pin(async move {
            let mut wish = asked(id);
            wish.state = WishState::Live;
            let next = an_update(id, UpdateState::Switching);
            match self {
                AddMachine | SaveMachine => {
                    let row = a_machine(id, MachineState::Retiring);
                    ledger.save_machine(&row).await
                }
                MachineIsGone => {
                    let row = a_machine(id, MachineState::Gone);
                    ledger.save_machine(&row).await
                }
                AddVersion => ledger.replace_version(None, &wish).await,
                SaveVersion => ledger.save_version(&wish).await,
                ReplaceVersion => ledger.replace_version(Some(&asked(id)), &wish).await,
                SetSharing => {
                    let (from, to) = (Sharing::Private, Sharing::Candidate);
                    ledger.set_sharing(&version(id), from, to).await
                }
                AddUpdate => ledger.replace_update(None, &next).await,
                SaveUpdate => ledger.save_update(&next).await,
                ReplaceUpdate => {
                    let was = an_update(id, UpdateState::Planned);
                    ledger.replace_update(Some(&was), &next).await
                }
                AddApproval | ApproveAgain => ledger.approve(&a_yes(id, "second-owner")).await,
                TakeBack => ledger.take_back(&build(id), at(9)).await,
                AddBase | SaveBase => ledger.save_base(&a_base(id, "point-2")).await,
                RemoveBase => ledger.remove_base(&release(id)).await,
                AddSharedWish => ledger.add_shared_wish(&a_shared_wish(id)).await,
                SetFactoryReport => {
                    let report = FactoryReport {
                        build: build(id),
                        found: [(FactoryPart::Attacks, Outcome::Passed)].into(),
                    };
                    ledger.set_factory_report(&family(id), &report).await
                }
                AddJoined => ledger.add_joined(&family(id), &person("ben")).await,
                ChangeOpen => {
                    let now = Open {
                        offered: Some(at(9)),
                        ..Open::default()
                    };
                    ledger.change_open(&family(id), None, &now).await
                }
            }
        })
    }

    /// Every read of the port that this write changes: the row, then the lists that it is in.
    fn reads(self, ledger: &SqliteLedger) -> Vec<Answer<'_, String, LedgerError>> {
        let id = self.row();
        match self {
            AddMachine | SaveMachine | MachineIsGone => vec![
                Box::pin(async move { ledger.machine(&machine(id)).await.map(debug) }),
                Box::pin(async move { ledger.machines().await.map(debug) }),
                Box::pin(async move { ledger.machines_there().await.map(debug) }),
            ],
            AddVersion | SaveVersion | ReplaceVersion | SetSharing => vec![
                Box::pin(async move { ledger.version(&version(id)).await.map(debug) }),
                Box::pin(async move { ledger.versions().await.map(debug) }),
            ],
            AddUpdate | SaveUpdate | ReplaceUpdate => vec![
                Box::pin(async move {
                    let id = UpdateId::new(id).unwrap();
                    ledger.update(&id).await.map(debug)
                }),
                Box::pin(async move { ledger.updates().await.map(debug) }),
            ],
            AddApproval | ApproveAgain | TakeBack => vec![Box::pin(async move {
                ledger.approval(&build(id)).await.map(debug)
            })],
            AddBase | SaveBase | RemoveBase => vec![
                Box::pin(async move { ledger.base(&release(id)).await.map(debug) }),
                Box::pin(async move { ledger.bases().await.map(debug) }),
            ],
            AddSharedWish | SetFactoryReport | AddJoined | ChangeOpen => vec![
                Box::pin(async move { ledger.shared_wish(&family(id)).await.map(debug) }),
                Box::pin(async move { ledger.shared_wishes().await.map(debug) }),
            ],
        }
    }
}

async fn all(reads: Vec<Answer<'_, String, LedgerError>>) -> Vec<String> {
    let mut answers = Vec::new();
    for read in reads {
        answers.push(read.await.unwrap());
    }
    answers
}

/// The file of a ledger with two rows of each kind. It is filled once, and each stage gets copies: every write into
/// a ledger waits for the disk several times.
async fn filled() -> &'static [u8] {
    static FILE: OnceCell<Vec<u8>> = OnceCell::const_new();
    let fill = async || {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("ledger.sqlite");
        fill(&SqliteLedger::open(&file).await.unwrap()).await;
        std::fs::read(file).unwrap()
    };
    FILE.get_or_init(fill).await
}

async fn fill(ledger: &SqliteLedger) {
    for id in ["there", "neighbour"] {
        let row = a_machine(id, MachineState::Running);
        ledger.save_machine(&row).await.unwrap();
        ledger.save_version(&asked(id)).await.unwrap();
        let row = an_update(id, UpdateState::Planned);
        ledger.save_update(&row).await.unwrap();
        ledger.approve(&a_yes(id, "owner")).await.unwrap();
        ledger.save_base(&a_base(id, "point-1")).await.unwrap();
        ledger.add_shared_wish(&a_shared_wish(id)).await.unwrap();
    }
}

async fn a_new_start_reads(file: &Path, write: Write) -> Vec<String> {
    let ledger = SqliteLedger::open(file).await.unwrap();
    all(write.reads(&ledger)).await
}

struct Stage {
    /// The last one of the test. It decides which reads are made.
    write: Write,
    folder: TempDir,
    disk: Arc<Disk>,
    ledger: SqliteLedger,
    /// What a new start reads before and after all writes of the test.
    before: Vec<String>,
    after: Vec<String>,
}

impl Stage {
    /// Nothing has been read or written since the ledger was opened. `earlier` are the writes of the test before
    /// its last one.
    async fn cold(earlier: &[Write], write: Write) -> Self {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("ledger.sqlite");
        let other = folder.path().join("other.sqlite");
        for file in [&file, &other] {
            std::fs::write(file, filled().await).unwrap();
        }
        let before = a_new_start_reads(&other, write).await;
        for write in earlier.iter().chain([&write]) {
            let ledger = SqliteLedger::open(&other).await.unwrap();
            write.act(&ledger).await.unwrap();
        }
        let after = a_new_start_reads(&other, write).await;
        for (before, after) in before.iter().zip(&after) {
            assert_ne!(before, after, "{write:?} would show nothing");
        }
        let disk = Arc::new(Disk::default());
        let ledger = SqliteLedger::open_with_probe(&file, disk.clone()).await;
        Self {
            write,
            folder,
            disk,
            ledger: ledger.unwrap(),
            before,
            after,
        }
    }

    /// Every row has been read.
    async fn warm(earlier: &[Write], write: Write) -> Self {
        let stage = Self::cold(earlier, write).await;
        assert_eq!(stage.reads().await, stage.before, "{write:?}");
        stage
    }

    async fn reads(&self) -> Vec<String> {
        all(self.write.reads(&self.ledger)).await
    }

    /// The thread stands still in the commit until the look is over. Otherwise the answer could be there already,
    /// and the thread would wake nobody.
    fn first_look(&self, writing: &mut Answer<'_, (), LedgerError>, waker: &Waker) {
        let standing = self.disk.in_the_commit.stops();
        let first = writing.as_mut().poll(&mut Context::from_waker(waker));
        assert!(first.is_pending());
        drop(standing);
    }

    /// Makes every read while the thread stands still in the commit, and lets it go. An answer before that would
    /// be an old row, or a new one that a crash could still take back.
    async fn reads_in_the_commit(&self, standing: Standing) -> Vec<String> {
        standing.stands.recv().unwrap();
        let mut reads = self.write.reads(&self.ledger);
        for read in &mut reads {
            let first = poll_once(read);
            assert!(first.is_pending(), "{:?}: too early: {first:?}", self.write);
        }
        drop(standing);
        all(reads).await
    }

    /// The same when the row is on the disk already: the reads may wait or see it.
    async fn no_old_row_after_the_commit(&self, standing: Standing, when: &str) {
        let mut reads = self.write.reads(&self.ledger);
        for (read, after) in reads.iter_mut().zip(&self.after) {
            if let Poll::Ready(answer) = poll_once(read) {
                assert_eq!(answer.as_ref(), Ok(after), "{:?}, {when}", self.write);
            }
        }
        drop(standing);
        assert_eq!(
            self.reads().await,
            self.after,
            "{:?}, {when}, later",
            self.write
        );
    }
}

/// The call is made with the first look.
fn poll_once<T>(call: &mut Answer<'_, T, LedgerError>) -> Poll<Result<T, LedgerError>> {
    let mut context = Context::from_waker(Waker::noop());
    call.as_mut().poll(&mut context)
}

fn has_failed(answer: &Result<impl Debug, LedgerError>) -> bool {
    matches!(answer, Err(LedgerError::Failed { .. }))
}

/// Two writes of one row.
const PAIRS: [(Write, Write); 7] = [
    (SaveMachine, MachineIsGone),
    (SaveVersion, SaveVersion),
    (SaveVersion, SetSharing),
    (SaveUpdate, SaveUpdate),
    (ApproveAgain, TakeBack),
    (SaveBase, RemoveBase),
    (SetFactoryReport, AddJoined),
];

#[tokio::test]
async fn a_read_sees_what_was_stored_before_it() {
    for write in ALL {
        let stage = Stage::warm(&[], write).await;
        write.act(&stage.ledger).await.unwrap();
        assert_eq!(stage.reads().await, stage.after, "{write:?}");
    }
}

#[tokio::test]
async fn a_read_of_a_row_that_is_being_written_waits_and_sees_the_new_one() {
    for write in ALL {
        let stage = Stage::warm(&[], write).await;
        let standing = stage.disk.in_the_commit.stops();
        let mut writing = write.act(&stage.ledger);
        assert!(poll_once(&mut writing).is_pending());
        let during = stage.reads_in_the_commit(standing).await;
        assert_eq!(during, stage.after, "{write:?}");
        writing.await.unwrap();
        assert_eq!(stage.reads().await, stage.after, "{write:?}, later");
    }
}

/// The ledger's thread still does it, although nobody waits for the answer.
#[tokio::test]
async fn a_read_after_a_cancelled_write_waits_and_sees_the_new_row() {
    for write in ALL {
        let stage = Stage::warm(&[], write).await;
        let standing = stage.disk.in_the_commit.stops();
        let mut cancelled = write.act(&stage.ledger);
        assert!(poll_once(&mut cancelled).is_pending());
        drop(cancelled);
        let during = stage.reads_in_the_commit(standing).await;
        assert_eq!(during, stage.after, "{write:?}");
        assert_eq!(stage.reads().await, stage.after, "{write:?}, later");
    }
}

/// The end of the first one does not free the row, also when a read stands between them and has the row of the
/// first one.
#[tokio::test]
async fn a_read_waits_for_both_of_two_writes_of_one_row() {
    for (first, second) in PAIRS {
        for has_a_read_between in [false, true] {
            let stage = Stage::warm(&[first], second).await;
            let in_the_first = stage.disk.in_the_commit.stops();
            let in_the_second = stage.disk.in_the_commit.stops();
            let mut one = first.act(&stage.ledger);
            assert!(poll_once(&mut one).is_pending());
            let mut between = match has_a_read_between {
                true => second.reads(&stage.ledger),
                false => Vec::new(),
            };
            for read in &mut between {
                assert!(poll_once(read).is_pending(), "{second:?}: too early");
            }
            let mut two = second.act(&stage.ledger);
            assert!(poll_once(&mut two).is_pending());
            drop(in_the_first);
            one.await.unwrap();
            all(between).await;
            let during = stage.reads_in_the_commit(in_the_second).await;
            assert_eq!(during, stage.after, "{first:?}, {second:?}");
            two.await.unwrap();
            assert_eq!(stage.reads().await, stage.after, "{second:?}, later");
        }
    }
}

/// First the row counts for every read, then the caller hears of it, also when what they hear is an error. The
/// thread stands still between the commit and the answer, and once more in the middle of the answer itself.
#[tokio::test]
async fn nobody_reads_an_old_row_once_the_new_one_is_stored() {
    for write in ALL {
        for loses in [false, true] {
            let stage = Stage::warm(&[], write).await;
            stage.disk.loses_the_answer.store(loses, Ordering::SeqCst);
            let standing = stage.disk.after_the_commit.stops();
            let mut writing = write.act(&stage.ledger);
            assert!(poll_once(&mut writing).is_pending());
            standing.stands.recv().unwrap();
            assert!(poll_once(&mut writing).is_pending(), "{write:?}: too early");
            let when = "before the answer";
            stage.no_old_row_after_the_commit(standing, when).await;
            assert_eq!(has_failed(&writing.await), loses, "{write:?}");

            let stage = Stage::warm(&[], write).await;
            stage.disk.loses_the_answer.store(loses, Ordering::SeqCst);
            let (waker, standing) = StopsAtTheAnswer::waker();
            let mut writing = write.act(&stage.ledger);
            stage.first_look(&mut writing, &waker);
            standing.stands.recv().unwrap();
            assert_eq!(has_failed(&writing.await), loses, "{write:?}");
            let when = "at the answer";
            stage.no_old_row_after_the_commit(standing, when).await;
        }
    }
}

#[tokio::test]
async fn a_read_after_an_error_sees_what_was_stored_all_the_same() {
    for write in ALL {
        let stage = Stage::warm(&[], write).await;
        stage.disk.loses_the_answer.store(true, Ordering::SeqCst);
        let answer = write.act(&stage.ledger).await;
        assert!(has_failed(&answer), "{write:?}: {answer:?}");
        assert_eq!(stage.reads().await, stage.after, "{write:?}");
    }
}

/// The file refuses the write itself, before any commit.
#[tokio::test]
async fn a_read_after_a_write_that_failed_sees_the_old_row() {
    for write in ALL {
        let stage = Stage::warm(&[], write).await;
        let file = stage.folder.path().join("ledger.sqlite");
        let raw = rusqlite::Connection::open(file).unwrap();
        let tables = [
            "machines",
            "versions",
            "updates",
            "approvals",
            "bases",
            "shared_wishes",
        ];
        let acts = ["INSERT", "DELETE"];
        for (table, act) in tables.iter().flat_map(|table| acts.map(|act| (table, act))) {
            let sql = format!(
                "CREATE TRIGGER no_{act}_{table} BEFORE {act} ON {table}
                 BEGIN SELECT RAISE(ABORT, 'refused'); END"
            );
            raw.execute_batch(&sql).unwrap();
        }
        let answer = write.act(&stage.ledger).await;
        assert!(has_failed(&answer), "{write:?}: {answer:?}");
        assert_eq!(stage.reads().await, stage.before, "{write:?}");
        for (table, act) in tables.iter().flat_map(|table| acts.map(|act| (table, act))) {
            let sql = format!("DROP TRIGGER no_{act}_{table}");
            raw.execute_batch(&sql).unwrap();
        }
        write.act(&stage.ledger).await.unwrap();
        assert_eq!(stage.reads().await, stage.after, "{write:?}, again");
    }
}

/// Who hears `Changed` reads the row again, and has to get what somebody else wrote.
#[tokio::test]
async fn after_changed_the_row_comes_from_the_file() {
    for write in [ReplaceVersion, ReplaceUpdate] {
        let stage = Stage::warm(&[], write).await;
        let file = stage.folder.path().join("ledger.sqlite");
        let other = SqliteLedger::open(&file).await.unwrap();
        write.act(&other).await.unwrap();
        let answer = write.act(&stage.ledger).await;
        assert_eq!(answer, Err(LedgerError::Changed), "{write:?}");
        assert_eq!(stage.reads().await, stage.after, "{write:?}");
    }
}

/// The read has its answer from the file, but its caller looks at it only when a later write is stored. What it
/// brings is old by then, and may not stay. First with rows that nobody has read yet, then after an error.
#[tokio::test]
async fn a_read_that_is_looked_at_late_leaves_no_old_row_behind() {
    for write in ALL {
        let stage = Stage::cold(&[], write).await;
        late(&stage).await;
    }
    for (first, second) in PAIRS {
        let stage = Stage::warm(&[first], second).await;
        stage.disk.loses_the_answer.store(true, Ordering::SeqCst);
        assert!(has_failed(&first.act(&stage.ledger).await), "{first:?}");
        late(&stage).await;
    }
}

async fn late(stage: &Stage) {
    let write = stage.write;
    let mut reads = write.reads(&stage.ledger);
    let first: Vec<_> = reads.iter_mut().map(poll_once).collect();
    // The thread takes the calls in order, so the reads are done too.
    write.act(&stage.ledger).await.unwrap();
    for (read, first) in reads.into_iter().zip(first) {
        if first.is_pending() {
            read.await.unwrap();
        }
    }
    assert_eq!(stage.reads().await, stage.after, "{write:?}");
}

/// A list is never put together from the rows that happen to be known.
#[tokio::test]
async fn a_list_is_whole_and_in_order_when_only_one_row_was_read() {
    for write in [SaveMachine, SaveVersion, SaveUpdate, SaveBase] {
        // Reads the row first and then the lists.
        let stage = Stage::cold(&[], write).await;
        assert_eq!(stage.reads().await, stage.before, "{write:?}");

        // The row that is there first is forgotten and read again, and the other one has not been read.
        let stage = Stage::cold(&[], write).await;
        stage.disk.loses_the_answer.store(true, Ordering::SeqCst);
        assert!(has_failed(&write.act(&stage.ledger).await), "{write:?}");
        assert_eq!(stage.reads().await, stage.after, "{write:?}, forgotten");
    }
}

/// Without its thread the ledger knows nothing any more: nobody can say what the last write has done.
#[tokio::test]
async fn when_the_thread_is_gone_every_read_is_an_error() {
    for write in ALL {
        let stage = Stage::warm(&[], write).await;
        for other in ALL {
            all(other.reads(&stage.ledger)).await;
        }
        stage.disk.panics.store(true, Ordering::SeqCst);
        // It stands still in the middle of its end, when the caller hears of it.
        let (waker, standing) = StopsAtTheAnswer::waker();
        let mut writing = write.act(&stage.ledger);
        stage.first_look(&mut writing, &waker);
        standing.stands.recv().unwrap();
        assert!(has_failed(&writing.await), "{write:?}");
        for read in &mut write.reads(&stage.ledger) {
            let first = poll_once(read);
            let is_row = matches!(first, Poll::Ready(Ok(_)));
            assert!(!is_row, "{write:?}, at the end: {first:?}");
        }
        drop(standing);
        for other in ALL {
            for read in other.reads(&stage.ledger) {
                let answer = read.await;
                assert!(has_failed(&answer), "{write:?}, {other:?}: {answer:?}");
            }
        }
    }
}

/// Only bases are ever removed.
#[tokio::test]
async fn a_removed_row_is_gone_until_it_is_saved_again() {
    let stage = Stage::warm(&[], RemoveBase).await;
    let (ledger, there) = (&stage.ledger, release("there"));
    let neighbour = a_base("neighbour", "point-1");
    ledger.remove_base(&there).await.unwrap();
    assert_eq!(ledger.base(&there).await, Ok(None));
    assert_eq!(ledger.bases().await, Ok(vec![neighbour.clone()]));
    let again = a_base("there", "point-3");
    ledger.save_base(&again).await.unwrap();
    assert_eq!(ledger.base(&there).await, Ok(Some(again.clone())));
    // Added again, so it is the youngest now.
    assert_eq!(ledger.bases().await, Ok(vec![neighbour, again]));
}
