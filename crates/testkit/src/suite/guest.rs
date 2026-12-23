//! The suite for `Workspace` and `Dialer`, which both reach into one machine.

use super::cases;
use crate::build::machine;
use std::sync::Arc;
use std::time::Duration;
use yours_core::formats::change::{FilePath, SourceFile};
use yours_core::ids::MachineId;
use yours_core::ports::guest::{DialError, Dialer, Limits, Method, Page, PageRequest, Workspace};
use yours_core::ports::platform::PlatformError;

/// What the real side tests on a running virtax.
pub const NOT_PROVEN: [&str; 4] = [
    "a call ends at its time limit, also when the guest sends one byte at a time",
    "a guest that sends too much is cut off before all of it is in our memory",
    "a file that the guest made into a link does not lead us out of the app's folder",
    "a request goes to the right machine when its address was used by another one before",
];

/// A machine with the app, for this case alone.
pub struct Setup {
    pub workspace: Arc<dyn Workspace>,
    pub dialer: Arc<dyn Dialer>,
    pub machine: MachineId,
    /// One that sleeps.
    pub asleep: MachineId,
    /// The app shows the text of this file at `address`. The file does not exist yet.
    pub file: FilePath,
    pub address: String,
    /// It succeeds if the file is fine, and fails if its text is `broken`. It prints something.
    pub check: Vec<String>,
    pub broken: String,
}

/// Runs every case.
pub async fn run(make: impl AsyncFn() -> Setup) {
    cases! { make;
        a_written_file_is_shown_at_once
        files_are_read_and_removed
        a_command_says_how_it_ended
        an_answer_over_the_limit_is_an_error
        a_machine_that_does_not_run_is_not_reached
    }
}

const LIMITS: Limits = Limits {
    time: Duration::from_secs(10),
    bytes: 1 << 20,
};

pub(crate) fn get(path: &str) -> PageRequest {
    PageRequest {
        method: Method::Get,
        path: path.to_owned(),
        headers: vec![],
        body: vec![],
    }
}

pub(crate) fn shows(page: &Page, text: &str) -> bool {
    String::from_utf8_lossy(&page.body).contains(text)
}

impl Setup {
    async fn page(&self) -> Page {
        let request = get(&self.address);
        let page = self.dialer.send(&self.machine, &request, LIMITS).await;
        page.unwrap()
    }

    async fn write(&self, text: &str) {
        let file = SourceFile {
            path: self.file.clone(),
            content: text.as_bytes().to_vec(),
        };
        let written = self.workspace.write(&self.machine, &[file]).await;
        written.unwrap();
    }
}

/// Twice in a row, because PHP keeps a file that has the same time as before.
async fn a_written_file_is_shown_at_once(setup: Setup) {
    for text in ["the first text", "the other text"] {
        setup.write(text).await;
        let page = setup.page().await;
        assert_eq!(page.status, 200);
        assert!(shows(&page, text), "{text}");
    }
}

async fn files_are_read_and_removed(setup: Setup) {
    let read = async || {
        let all = setup.workspace.read_all(&setup.machine).await.unwrap();
        let mut files = all.into_iter();
        files
            .find(|file| file.path == setup.file)
            .map(|file| file.content)
    };
    assert_eq!(read().await, None);
    setup.write("ă\n\n").await;
    assert_eq!(read().await, Some("ă\n\n".as_bytes().to_vec()));
    let removed = setup.workspace.remove(&setup.machine, &setup.file).await;
    removed.unwrap();
    assert_eq!(read().await, None);
}

async fn a_command_says_how_it_ended(setup: Setup) {
    let check = async |limits| {
        let result = setup
            .workspace
            .run(&setup.machine, &setup.check, limits)
            .await;
        result.unwrap()
    };
    setup.write("a text").await;
    let fine = check(LIMITS).await;
    assert_eq!((fine.exit_code, fine.truncated), (0, false));
    assert!(!fine.output.is_empty());
    setup.write(&setup.broken).await;
    assert_ne!(check(LIMITS).await.exit_code, 0);

    let short = check(Limits { bytes: 3, ..LIMITS }).await;
    assert_eq!((short.output.len(), short.truncated), (3, true));
}

async fn an_answer_over_the_limit_is_an_error(setup: Setup) {
    setup.write(&"x".repeat(5000)).await;
    let limits = Limits {
        bytes: 1000,
        ..LIMITS
    };
    let request = get(&setup.address);
    let page = setup.dialer.send(&setup.machine, &request, limits).await;
    assert_eq!(page, Err(DialError::TooLarge));
}

async fn a_machine_that_does_not_run_is_not_reached(setup: Setup) {
    let gone = machine("no-such-machine");
    let request = get(&setup.address);
    for machine in [&setup.asleep, &gone] {
        let page = setup.dialer.send(machine, &request, LIMITS).await;
        assert!(matches!(page, Err(DialError::NotReached { .. })));
        setup.workspace.read_all(machine).await.unwrap_err();
        setup.workspace.write(machine, &[]).await.unwrap_err();
    }
    let files = setup.workspace.read_all(&gone).await;
    assert_eq!(files, Err(PlatformError::Gone));
}
