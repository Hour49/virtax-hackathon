//! What a test needs around `claude`: a folder with a ledger, and a program that plays it.

use crate::tests::log::Log;
use crate::tests::world::{Folder, PLENTY, Time, prices, reserved as reserved_for_one};
use crate::{Claude, Client, OpenError, Paid, Settings, Way};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::time::Duration;
use tokio::io::AsyncReadExt;
use tokio::net::unix::pipe;
use tracing::subscriber::DefaultGuard;
use yours_core::ports::model::Question;
use yours_core::secret::Secret;

/// Of the account that `claude` is signed in with.
pub const ADDRESS: &str = "owner@must-stay-hidden.example";
/// Only a test that would fail anyway waits so long. What it waits for is done by real processes, so there
/// is no clock to stop.
pub const TOO_LONG: Duration = Duration::from_secs(10);

/// What the real program (2.1.358) wrote after a tiny question, with other numbers, names and text.
const ANSWER: &str = include_str!("answer.json");

/// That output, with these fields changed.
pub fn output(changes: Value) -> Value {
    let mut output: Value = serde_json::from_str(ANSWER).unwrap();
    let Value::Object(changes) = changes else {
        panic!("not an object: {changes}");
    };
    output.as_object_mut().unwrap().extend(changes);
    output
}

/// The output after an error, from the runs against a small server that we made on 24 December. Nothing is
/// counted.
pub fn failure(status: Option<u16>, api_error: Option<&str>, result: &str) -> Value {
    output(json!({
        "is_error": true, "stop_reason": "stop_sequence", "terminal_reason": "api_error",
        "api_error_status": status, "api_error": api_error, "result": result,
        "total_cost_usd": 0, "modelUsage": {},
    }))
}

/// Shell code: it prints this and ends with this code.
pub fn prints(output: &str, code: u8) -> String {
    format!("cat <<'THE_END'\n{output}\nTHE_END\nexit {code}\n")
}

/// The real program ends with 1 after an error.
pub fn says(output: &Value) -> String {
    prints(&output.to_string(), u8::from(output["is_error"] == true))
}

pub fn answers() -> String {
    says(&output(json!({})))
}

/// It says `begun` and then nothing more. It has a child, and neither of them ends when it is asked to.
/// A pipe stays open until both are gone. They end by themselves after half a minute, for a test that fails.
pub fn hangs() -> String {
    let lines = [
        "trap '' TERM INT HUP",
        r#"exec 9>"$here/alive""#,
        "sleep 30 >/dev/null 2>&1 &",
        "echo begun >&9",
        "sleep 30",
    ];
    lines.join("\n")
}

/// One run of the program, as it saw it.
#[derive(Debug)]
pub struct Run {
    pub arguments: Vec<String>,
    pub environment: BTreeMap<String, String>,
    pub folder: PathBuf,
    /// In the three folders that it knows.
    pub files: String,
    pub mode: String,
    pub instructions: String,
    pub input: String,
}

/// The other end of the pipe that `hangs` holds.
pub struct Alive(pipe::Receiver);

impl Alive {
    /// Waits until one more run hangs.
    pub async fn begun(&mut self) {
        let mut line = [0; 6];
        self.0.read_exact(&mut line).await.unwrap();
        assert_eq!(&line, b"begun\n");
    }

    /// Every process of every run is gone.
    pub async fn assert_gone(&mut self, case: &str) {
        let mut rest = Vec::new();
        let read = tokio::time::timeout(TOO_LONG, self.0.read_to_end(&mut rest)).await;
        assert!(read.is_ok(), "{case}: a process is still there");
    }
}

pub struct World {
    pub time: Arc<Time>,
    pub log: Log,
    folder: Folder,
    _guard: DefaultGuard,
}

impl World {
    /// The first run does the first of these, and so on. All later ones give a whole answer.
    pub fn playing(acts: &[String]) -> Self {
        let world = Self::with_program("fake.sh");
        fs::write(world.path("act"), answers()).unwrap();
        for (number, act) in (1..).zip(acts) {
            fs::write(world.path(&format!("act-{number}")), act).unwrap();
        }
        world
    }

    /// The program is a link to this file next to the tests.
    pub fn with_program(file: &str) -> Self {
        let (log, _guard) = Log::start();
        let world = Self {
            time: Arc::new(Time::new()),
            log,
            folder: Folder::new(),
            _guard,
        };
        let tests = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/tests/claude");
        symlink(tests.join(file), world.path("claude")).unwrap();
        fs::create_dir(world.path("scratch")).unwrap();
        fs::create_dir(world.path("config")).unwrap();
        fs::write(
            world.path("spent.jsonl"),
            "{\"spent_before_micro_dollars\":0}\n",
        )
        .unwrap();
        world
    }

    pub fn path(&self, name: &str) -> PathBuf {
        self.folder.0.join(name)
    }

    pub fn claude(&self) -> Claude {
        Claude {
            program: self.path("claude"),
            config: self.path("config"),
            address: Secret::new(ADDRESS.to_owned()),
            scratch: self.path("scratch"),
        }
    }

    pub fn settings(&self, way: Way, cap_micro_dollars: u64) -> Settings {
        Settings {
            folder: self.folder.0.clone(),
            paid: Some(Paid {
                way,
                prices: prices(),
                cap_micro_dollars,
            }),
        }
    }

    pub fn open(&self, settings: Settings) -> Result<Client, OpenError> {
        // Nobody listens there. No question may go to the API.
        Client::open_with(settings, "http://127.0.0.1:9", self.time.clone())
    }

    pub fn client(&self) -> Client {
        self.open(self.settings(Way::Claude(self.claude()), PLENTY))
            .unwrap()
    }

    pub fn alive(&self) -> Alive {
        let path = self.path("alive");
        assert!(
            Command::new("mkfifo")
                .arg(&path)
                .status()
                .unwrap()
                .success()
        );
        Alive(pipe::OpenOptions::new().open_receiver(path).unwrap())
    }

    pub fn runs(&self) -> Vec<Run> {
        let folders = (1..).map(|number| self.path(&format!("run-{number}")));
        folders
            .take_while(|run| run.exists())
            .map(|run| read(&run))
            .collect()
    }

    /// What counts as spent, from the file itself.
    pub fn spent(&self) -> u64 {
        let ledger = fs::read_to_string(self.path("spent.jsonl")).unwrap();
        let mut amounts = BTreeMap::new();
        for line in ledger.lines().skip(1) {
            let line: Value = serde_json::from_str(line).unwrap();
            let amount = line.get("cost").unwrap_or_else(|| &line["reserved"]);
            amounts.insert(line["call"].as_u64().unwrap(), amount.as_u64().unwrap());
        }
        amounts.values().sum()
    }

    /// Waits until no run has a folder any more. A dying process can hold it up a little.
    pub async fn assert_tidy(&self, case: &str) {
        let is_empty = || fs::read_dir(self.path("scratch")).unwrap().next().is_none();
        let waiting = async {
            while !is_empty() {
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        };
        let done = tokio::time::timeout(TOO_LONG, waiting).await;
        assert!(done.is_ok(), "{case}: a folder is still there");
    }
}

fn read(run: &Path) -> Run {
    // What is missing is empty, so that a test can say what it misses.
    let text = |name: &str| fs::read_to_string(run.join(name)).unwrap_or_default();
    let words = |name: &str| -> Vec<String> {
        let text = text(name);
        let words = text.split_terminator('\0');
        words.map(str::to_owned).collect()
    };
    let environment = words("environment").into_iter().map(|pair| {
        let (name, value) = pair.split_once('=').unwrap();
        (name.to_owned(), value.to_owned())
    });
    Run {
        arguments: words("arguments"),
        environment: environment.collect(),
        folder: text("folder").trim_end().into(),
        files: text("files"),
        mode: text("mode").trim_end().to_owned(),
        instructions: text("instructions"),
        input: text("input"),
    }
}

/// The most that one request can cost, in dollars, as the program gets it.
pub fn budget(question: &Question) -> String {
    let most = reserved_for_one(question);
    format!("{}.{:06}", most / 1_000_000, most % 1_000_000)
}

/// The program can ask a second time before it sees its limit, with the first answer in the input.
pub fn reserved(question: &Question) -> u64 {
    let price = prices()[&question.model];
    let again = u64::from(question.max_answer_tokens) * price.input;
    // Both prices of the model in these tests are whole micro-dollars for a token.
    assert_eq!((price.input % 1_000_000, price.output % 1_000_000), (0, 0));
    2 * reserved_for_one(question) + again / 1_000_000
}
