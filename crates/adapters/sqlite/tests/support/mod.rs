#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

pub mod files;
pub mod fixtures;
pub mod reply;

use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::process::ExitStatusExt;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use tempfile::TempDir;
use yours_adapter_sqlite::SqliteLedger;

pub struct Database {
    pub directory: TempDir,
    pub path: PathBuf,
}

impl Database {
    pub fn new() -> Self {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("ledger.sqlite");
        Self { directory, path }
    }

    pub async fn seeded(&self) {
        let ledger = SqliteLedger::open(&self.path)
            .await
            .expect("open real ledger for seed");
        fixtures::seed(&ledger).await.expect("store baseline rows");
    }

    pub async fn open(&self) -> SqliteLedger {
        SqliteLedger::open(&self.path)
            .await
            .expect("reopen real ledger")
    }
}

pub struct Process {
    child: Child,
    input: ChildStdin,
    output: BufReader<ChildStdout>,
}

impl Process {
    pub fn spawn(path: &Path, mode: &str, action: &str) -> Self {
        // Cargo's example uses dev-dependencies and has no test-runner stdout.
        let executable = std::env::current_exe().unwrap();
        let worker = std::env::var_os("LEDGER_TEST_WORKER")
            .map(PathBuf::from)
            .or_else(|| {
                executable
                    .ancestors()
                    .map(|parent| parent.join("examples/ledger-worker"))
                    .find(|candidate| candidate.is_file())
            })
            .expect("build the worker first: bash crates/adapters/sqlite/tests/run.sh");
        let mut child = Command::new(worker)
            .arg(path)
            .arg(mode)
            .arg(action)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("build the worker first: bash crates/adapters/sqlite/tests/run.sh");
        let input = child.stdin.take().unwrap();
        let output = BufReader::new(child.stdout.take().unwrap());
        Self {
            child,
            input,
            output,
        }
    }

    pub fn expect(&mut self, message: &str) {
        let mut line = String::new();
        let count = self.output.read_line(&mut line).unwrap();
        if count == 0 {
            let mut error = String::new();
            self.child
                .stderr
                .take()
                .unwrap()
                .read_to_string(&mut error)
                .unwrap();
            panic!("worker exited before {message:?}: {error}");
        }
        assert_eq!(line.trim_end(), message, "child protocol");
    }

    pub fn send(&mut self, message: &str) {
        writeln!(self.input, "{message}").unwrap();
        self.input.flush().unwrap();
    }

    pub fn kill(&mut self) {
        self.child.kill().expect("SIGKILL the still-running writer");
        assert_eq!(self.child.wait().unwrap().signal(), Some(9));
    }

    pub fn finish(&mut self) {
        self.send("exit");
        assert!(self.child.wait().unwrap().success(), "worker exit");
    }
}

impl Drop for Process {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
