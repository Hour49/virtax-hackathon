//! The real class app in the machines. It keeps nothing in memory, so all machines with the same files share a
//! container, and the first visit to other files starts another one.

use crate::docker::{Container, Docker};
use crate::wire::Line;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tokio::sync::Mutex;
use yours_core::Answer;
use yours_core::formats::change::FilePath;
use yours_core::ids::Hash;
use yours_core::ports::guest::{CommandResult, DialError, Page};
use yours_testkit::guest::{GuestApp, Inside, PlainApp, Visit};

/// Where the image has the app, and what of it.
const FOLDER: &str = "/var/www/html";
const PARTS: [&str; 3] = ["lib", "pages", "public"];
const ANSWERS: [&str; 3] = [
    "php",
    "-r",
    "exit(@file_get_contents('http://127.0.0.1/health') ? 0 : 1);",
];

type Files = BTreeMap<FilePath, Vec<u8>>;

#[derive(Clone)]
pub struct ClassApp {
    pub image: String,
    pub docker: Arc<Docker>,
    /// Only for the files that go into a container.
    pub scratch: PathBuf,
    pub line: Arc<Line>,
    pub running: Arc<Mutex<BTreeMap<Hash, Container>>>,
}

/// The source of an app, with the names that its image has.
pub fn source(guest: &str) -> Files {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../guests");
    let root = root.join(guest);
    let mut files = Files::new();
    let mut folders = PARTS.map(|part| root.join(part)).to_vec();
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                folders.push(path);
                continue;
            }
            let name = path.strip_prefix(&root).unwrap().to_str().unwrap();
            let content = fs::read(&path).unwrap();
            files.insert(FilePath::new(name).unwrap(), content);
        }
    }
    files
}

impl ClassApp {
    async fn address(&self, files: &Files) -> String {
        let all = files
            .iter()
            .map(|(path, content)| (path, Hash::of(content)));
        let name = Hash::of(format!("{:?}", all.collect::<Vec<_>>()).as_bytes());
        let mut running = self.running.lock().await;
        if let Some(there) = running.get(&name) {
            return there.address.clone();
        }
        let folder = self.scratch.join(name.as_str());
        for (path, content) in files {
            let path = folder.join(path.as_str());
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, content).unwrap();
        }
        let container = self.docker.create(&self.image).await;
        let all = format!("{}/.", folder.display());
        self.docker.copy_in(&container, &all, FOLDER).await;
        let container = self.docker.start(container, &ANSWERS).await;
        let address = container.address.clone();
        running.insert(name, container);
        address
    }
}

impl GuestApp for ClassApp {
    fn answer<'a>(&'a self, visit: Visit<'a>) -> Answer<'a, Page, DialError> {
        Box::pin(async move {
            let files = visit.inside.lock().unwrap().files.clone();
            // Whoever visits may give up before the container runs, and the next visit needs it.
            let app = self.clone();
            let address = tokio::spawn(async move { app.address(&files).await });
            let address = address.await.unwrap();
            Ok(self.line.asks((address.as_str(), 80), &visit).await)
        })
    }

    fn command(&self, inside: &mut Inside, command: &[String]) -> CommandResult {
        PlainApp.command(inside, command)
    }
}
