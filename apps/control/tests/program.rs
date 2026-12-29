//! The real program with the `offline` profile. The only test that starts a process, uses sockets
//! and waits in real time: it waits for an answer, never for a time.
#![cfg(target_os = "linux")]
#![allow(clippy::unwrap_used, clippy::panic)]

use control::wiring::alone::Alone;
use std::collections::{BTreeMap, HashSet};
use std::ffi::OsStr;
use std::fs;
use std::io::{BufRead, BufReader, ErrorKind, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdout, Command, Stdio};
use tempfile::TempDir;

const OFFLINE: &str = include_str!("../profiles/offline.json");

/// It does not outlive the test, also when that fails.
struct Program(Child);

impl Drop for Program {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// Empty, and of this test only: another run in the same target folder can go on at the same time. It is gone after the
/// test, also when that fails.
fn own_folder() -> TempDir {
    tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap()
}

fn profile(folder: &TempDir, name: &str, text: &str) -> PathBuf {
    let file = folder.path().join(name);
    fs::write(&file, text).unwrap();
    file
}

/// Without any variable of ours, so that a key on this computer changes nothing.
fn control(profile: &PathBuf) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_control"));
    command.arg(profile).env_clear();
    command
}

fn free_address() -> String {
    let free = TcpListener::bind("127.0.0.1:0").unwrap();
    free.local_addr().unwrap().to_string()
}

/// virtax takes each call and never answers, so a live `control` stays where it is after its first call.
struct Silent {
    address: String,
    virtax: TcpListener,
}

impl Silent {
    fn new() -> Self {
        // The port of virtax is always this one. So each test takes an address of our own computer that is free.
        let mut addresses = (1..=254).map(|last| format!("127.77.0.{last}"));
        let bound = addresses.find_map(|address| {
            let virtax = TcpListener::bind((address.as_str(), 7400)).ok()?;
            Some(Self { address, virtax })
        });
        let silent = bound.unwrap();
        silent.virtax.set_nonblocking(true).unwrap();
        silent
    }

    /// A live profile with addresses that nobody else has.
    fn settings(&self, ledger: &Path) -> serde_json::Value {
        let mut settings: serde_json::Value =
            serde_json::from_str(include_str!("../profiles/live.json")).unwrap();
        let ours = [
            ("virtax_api", self.address.as_str()),
            ("public_address", "127.0.0.1:0"),
            ("data_address", "127.0.0.1:0"),
            ("ledger_file", ledger.to_str().unwrap()),
        ];
        let fields = settings.as_object_mut().unwrap();
        fields.extend(ours.map(|(name, value)| (name.to_owned(), value.into())));
        settings
    }

    /// From then on it waits for virtax.
    fn is_called_by(&self, program: &mut Program) -> TcpStream {
        loop {
            match self.virtax.accept() {
                Ok((called, _)) => return called,
                Err(error) => assert_eq!(error.kind(), ErrorKind::WouldBlock),
            }
            let ended = program.0.try_wait().unwrap();
            assert!(ended.is_none(), "it ended before it asked virtax");
            std::thread::yield_now();
        }
    }
}

fn with_secrets(mut command: Command) -> Command {
    let long = "synthetic-secret-for-tests-0123456789";
    command.env("CONTROL_DOORMAN_KEY", long);
    command.env("CONTROL_MACHINE_DATABASE_PASSWORD", long);
    command.env("CONTROL_VIRTAX_KEY", "synthetic");
    command
}

fn ask(address: &str, host: &str) -> String {
    let request = format!("GET / HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\n\r\n");
    send(address, &request)
}

fn send(address: &str, request: &str) -> String {
    let mut stream = TcpStream::connect(address).unwrap();
    // Longer than it may take, so that no answer is a failure and not a test that never ends.
    let limit = Some(std::time::Duration::from_secs(5));
    stream.set_read_timeout(limit).unwrap();
    stream.write_all(request.as_bytes()).unwrap();
    let mut answer = String::new();
    stream.read_to_string(&mut answer).unwrap();
    answer
}

/// Keeps the cookies of each host and follows redirects.
struct Browser {
    address: String,
    /// By host, then by name.
    cookies: BTreeMap<String, BTreeMap<String, String>>,
}

impl Browser {
    fn new(address: &str) -> Self {
        Self {
            address: address.to_owned(),
            cookies: BTreeMap::new(),
        }
    }

    fn host(&self, label: &str) -> String {
        let port = self.address.rsplit(':').next().unwrap();
        format!("{label}.localhost:{port}")
    }

    fn open(&mut self, label: &str, path: &str) -> String {
        let host = self.host(label);
        self.follows(&host, path, None)
    }

    /// Presses the button of this form on this page. `more` comes after its hidden field.
    fn sends(&mut self, label: &str, page: &str, action: &str, more: &str) -> String {
        let page = self.open(label, page);
        let form = page.split_once(&format!("action=\"{action}\"")).unwrap().1;
        let field = form.split_once("name=\"_form_id\" value=\"").unwrap().1;
        let field = field.split_once('"').unwrap().0;
        let host = self.host(label);
        self.follows(&host, action, Some(format!("_form_id={field}&{more}")))
    }

    fn follows(&mut self, host: &str, path: &str, form: Option<String>) -> String {
        let (mut host, mut path, mut form) = (host.to_owned(), path.to_owned(), form);
        for _ in 0..8 {
            let answer = self.ask(&host, &path, form.take());
            let head = answer.split("\r\n\r\n").next().unwrap();
            let headers = head.lines().filter_map(|line| line.split_once(": "));
            let named = |wanted: &'static str| {
                let all = headers.clone();
                all.filter(move |(name, _)| name.eq_ignore_ascii_case(wanted))
                    .map(|(_, value)| value)
            };
            let jar = self.cookies.entry(host.clone()).or_default();
            for cookie in named("set-cookie") {
                let (name, value) = cookie.split(';').next().unwrap().split_once('=').unwrap();
                jar.insert(name.to_owned(), value.to_owned());
            }
            let Some(to) = named("location").next() else {
                return answer;
            };
            (host, path) = match to.strip_prefix("http://") {
                Some(rest) => {
                    let (host, path) = rest.split_once('/').unwrap();
                    (host.to_owned(), format!("/{path}"))
                }
                None => (host, to.to_owned()),
            };
        }
        panic!("too many redirects, the last one to {host}{path}")
    }

    fn ask(&self, host: &str, path: &str, form: Option<String>) -> String {
        let jar = self.cookies.get(host).into_iter().flatten();
        let cookies: Vec<_> = jar.map(|(name, value)| format!("{name}={value}")).collect();
        let cookies = cookies.join("; ");
        let (method, body) = form.map_or(("GET", String::new()), |form| ("POST", form));
        let length = body.len();
        send(
            &self.address,
            &format!(
                "{method} {path} HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\nCookie: {cookies}\r\n\
                 Origin: http://{host}\r\nContent-Type: application/x-www-form-urlencoded\r\n\
                 Content-Length: {length}\r\n\r\n{body}"
            ),
        )
    }
}

/// The sockets that the process holds, as (local port, state). `0A` is a listener.
fn sockets(process: u32) -> Vec<(String, String)> {
    let links = fs::read_dir(format!("/proc/{process}/fd")).unwrap();
    let held: HashSet<String> = links
        .filter_map(|link| fs::read_link(link.ok()?.path()).ok())
        .filter_map(|to| {
            Some(
                to.to_str()?
                    .strip_prefix("socket:[")?
                    .strip_suffix(']')?
                    .into(),
            )
        })
        .collect();
    let mut found = Vec::new();
    for table in ["tcp", "tcp6", "udp", "udp6"] {
        let rows = fs::read_to_string(format!("/proc/{process}/net/{table}")).unwrap_or_default();
        for row in rows.lines().skip(1) {
            let fields: Vec<_> = row.split_whitespace().collect();
            let [_, local, _, state, _, _, _, _, _, inode, ..] = fields[..] else {
                panic!("/proc has another format: {row}")
            };
            if held.contains(inode) {
                let port = local.rsplit(':').next().unwrap();
                found.push((port.to_owned(), state.to_owned()));
            }
        }
    }
    found
}

struct Started {
    program: Program,
    /// What it prints after "ready". Nobody may drop this while the program still prints.
    output: BufReader<ChildStdout>,
    public: String,
    data: String,
}

/// Starts the offline profile.
fn starts(name: &str) -> Started {
    // Port 0: the system picks one that is free, so two runs don't disturb each other.
    let text = OFFLINE
        .replace("127.0.0.1:8080", "127.0.0.1:0")
        .replace("127.0.0.1:8081", "127.0.0.1:0");
    let folder = own_folder();
    let mut command = control(&profile(&folder, name, &text));
    let mut program = Program(command.stdout(Stdio::piped()).spawn().unwrap());
    let mut ready = String::new();
    let mut output = BufReader::new(program.0.stdout.take().unwrap());
    output.read_line(&mut ready).unwrap();
    let words: Vec<_> = ready.split_whitespace().collect();
    let ["ready", public, data] = words[..] else {
        panic!("it did not start: {ready:?}")
    };
    Started {
        public: public.strip_prefix("public=").unwrap().to_owned(),
        data: data.strip_prefix("data=").unwrap().to_owned(),
        program,
        output,
    }
}

#[test]
fn the_offline_profile_starts_answers_a_page_and_stops() {
    let started = starts("offline-free-ports.json");
    let (public, data) = (started.public.as_str(), started.data.as_str());
    let (mut program, mut output) = (started.program, started.output);
    let port = public.rsplit(':').next().unwrap();
    let app = format!("http://app.localhost:{port}/");

    let page = ask(public, "app.localhost");
    assert!(page.starts_with("HTTP/1.1 200 "), "{page}");
    assert!(page.to_lowercase().contains("content-type: text/html"));
    assert!(
        page.contains(">Pupils<") && page.contains(">Ana Mără<"),
        "{page}"
    );
    // What the school says about them.
    for about in [
        "Class 7a",
        "Teaches 7a and 7b",
        "Teaches 7b",
        "Children: Ana Mără, Lina Mără",
        "Child: Élia Vânt",
    ] {
        assert!(page.contains(&format!(">{about}<")), "{about}: {page}");
    }
    let door = ask(public, &format!("localhost:{port}"));
    assert!(door.starts_with("HTTP/1.1 200 "), "{door}");
    assert!(door.contains(&format!("href=\"{app}\"")), "{door}");
    assert!(ask(public, "example.test").starts_with("HTTP/1.1 404 "));
    assert!(ask(data, "app.localhost").starts_with("HTTP/1.1 403 "));

    // It opened its two listeners and no connection of its own to anywhere.
    let ports: Vec<String> = [public, data]
        .iter()
        .map(|address| address.rsplit(':').next().unwrap().parse().unwrap())
        .map(|port: u16| format!("{port:04X}"))
        .collect();
    let sockets = sockets(program.0.id());
    let listeners = sockets.iter().filter(|(_, state)| state == "0A").count();
    assert_eq!(listeners, 2, "{sockets:?}");
    assert!(
        sockets.iter().all(|(port, _)| ports.contains(port)),
        "{sockets:?}"
    );

    let id = program.0.id().to_string();
    let told = Command::new("kill").args(["-TERM", &id]).status().unwrap();
    assert!(told.success());
    assert_eq!(program.0.wait().unwrap().code(), Some(0));
    // For a person: which address to open. `127.0.0.1` would show them nothing. It is read only now, because
    // a line that never comes would keep the test waiting for ever.
    let mut open = String::new();
    output.read_to_string(&mut open).unwrap();
    assert_eq!(open, format!("Open {app} in a browser.\n"));
}

/// Everything that somebody needs who only wants to see it: no key, no virtax.
#[test]
fn in_the_offline_profile_the_owner_begins_an_update_and_sees_it_on_the_map() {
    let started = starts("offline-owner.json");
    let mut pupil = Browser::new(&started.public);
    pupil.sends("app", "/", "/sign-in", "person=pupil-1");
    for path in ["/map", "/updates"] {
        let page = pupil.open("manage", path);
        assert!(page.starts_with("HTTP/1.1 404 "), "{path}: {page}");
    }

    let mut owner = Browser::new(&started.public);
    owner.sends("app", "/", "/sign-in", "person=teacher-1");
    let map = owner.open("manage", "/map");
    assert!(map.contains("offline-1 is live"), "{map}");
    let begin = ("/updates", "/updates/begin", "release=offline-2");
    let mut page = owner.sends("manage", begin.0, begin.1, begin.2);
    assert!(page.starts_with("HTTP/1.1 200 "), "{page}");
    let mut looks = 0;
    while !page.contains("No update is going on") {
        looks += 1;
        assert!(looks < 10_000, "it never ended: {page}");
        page = owner.open("manage", "/updates");
    }
    let over = "The update from offline-1 to offline-2 is over. The new release is live.";
    assert!(page.contains(over), "{page}");
    let map = owner.open("manage", "/map");
    assert!(map.contains("offline-2 is live"), "{map}");
}

/// The first start makes machines and takes minutes. Whoever comes meanwhile gets a page that says so,
/// and the owner can stop it. Here virtax takes the call and never answers.
#[test]
fn a_start_that_takes_long_says_so_and_can_be_stopped() {
    let silent = Silent::new();
    let public = free_address();
    let folder = own_folder();
    let mut settings = silent.settings(&folder.path().join("ledger.sqlite"));
    settings["public_address"] = public.clone().into();
    let file = profile(&folder, "live-silent.json", &settings.to_string());
    let mut command = with_secrets(control(&file));
    let mut program = Program(command.stdout(Stdio::piped()).spawn().unwrap());
    let _called = silent.is_called_by(&mut program);

    let page = ask(&public, "app.localhost");
    assert!(page.starts_with("HTTP/1.1 503 "), "{page}");
    let low = page.to_lowercase();
    for part in ["is starting", "refresh: ", "retry-after: ", "no-store"] {
        assert!(low.contains(part), "{part}: {page}");
    }
    assert!(ask(&public, "example.test").starts_with("HTTP/1.1 404 "));
    let door = ask(&public, "localhost");
    assert!(door.contains("is starting"), "{door}");
    // It waits for virtax, and says so.
    assert!(page.contains("Connecting to virtax"), "{page}");

    let id = program.0.id().to_string();
    let told = Command::new("kill").args(["-TERM", &id]).status().unwrap();
    assert!(told.success());
    assert_eq!(program.0.wait().unwrap().code(), Some(0));
    let mut said = String::new();
    let mut output = program.0.stdout.take().unwrap();
    output.read_to_string(&mut said).unwrap();
    assert_eq!(said, "", "it was never ready");
}

/// Each start finishes or takes back what is open in the ledger, so a second program would do that with the
/// work of the first one. Other addresses and another name for the same file change nothing.
#[test]
fn a_second_program_on_the_same_ledger_is_refused_until_the_first_one_has_ended() {
    let silent = Silent::new();
    let folder = own_folder();
    let ledger = folder.path().join("ledger.sqlite");
    let link = folder.path().join("link.sqlite");
    symlink(&ledger, &link).unwrap();
    // The same profile twice, so its address is taken too. The answer has to be about the ledger all the same.
    let mut settings = silent.settings(&ledger);
    settings["public_address"] = free_address().into();
    let by_name = profile(&folder, "live-one-ledger.json", &settings.to_string());
    let by_link = silent.settings(&link).to_string();
    let by_link = profile(&folder, "live-one-ledger-link.json", &by_link);
    let starts = |program: &str, profile: &PathBuf| {
        let mut command = Command::new(program);
        command.arg(profile).env_clear();
        with_secrets(command)
    };
    let (control, first_database) = (
        env!("CARGO_BIN_EXE_control"),
        env!("CARGO_BIN_EXE_first-database"),
    );
    let refused = |program: &str, profile: &PathBuf, ledger: &Path| {
        let output = starts(program, profile).output().unwrap();
        let error = String::from_utf8(output.stderr).unwrap();
        assert_eq!(output.status.code(), Some(1), "{program}: {error}");
        assert_eq!(output.stdout, b"", "{program}");
        let sentence = format!("the ledger {} is in use", ledger.display());
        // Whoever reads it can find the other program.
        let lock = fs::canonicalize(ledger).unwrap();
        let which = format!("`fuser {}.in-use`", lock.display());
        for part in [sentence, which] {
            assert!(error.contains(&part), "{part}: {program}: {error}");
        }
    };
    let runs = |program: &str| {
        // Calls of the one before, which is gone.
        while silent.virtax.accept().is_ok() {}
        let mut program = Program(starts(program, &by_name).spawn().unwrap());
        let called = silent.is_called_by(&mut program);
        (program, called)
    };

    let (mut first, _called) = runs(control);
    refused(control, &by_name, &ledger);
    refused(control, &by_link, &link);
    refused(first_database, &by_name, &ledger);
    // As after a crash: it can't give anything back itself.
    first.0.kill().unwrap();
    first.0.wait().unwrap();

    let (mut second, _called) = runs(control);
    let id = second.0.id().to_string();
    let told = Command::new("kill").args(["-TERM", &id]).status().unwrap();
    assert!(told.success());
    assert_eq!(second.0.wait().unwrap().code(), Some(0));

    let (third, _called) = runs(first_database);
    refused(control, &by_name, &ledger);
    drop(third);
}

/// The program of the live update takes the place of `control`, so the same holds for it. Its two ways to write into the
/// ledger end at once, and say why.
#[test]
fn the_program_of_the_live_update_is_refused_while_another_one_has_the_ledger() {
    // cargo builds the examples with all the tests, but names them to nobody. `--test program` alone builds none, and
    // then this can start an old one: run what the message below says first.
    let ours = std::env::current_exe().unwrap();
    let mut places = ours
        .ancestors()
        .map(|one| one.join("examples/golden-2-live"));
    let live = places.find(|one| one.is_file());
    let live = live.expect("build it first: cargo build -p control --example golden-2-live");
    let silent = Silent::new();
    let folder = own_folder();
    let ledger = folder.path().join("ledger.sqlite");
    let settings = silent.settings(&ledger).to_string();
    let profile = profile(&folder, "live-update.json", &settings);
    let _another = Alone::with(&ledger).unwrap();
    let hint = "Is it an old one? cargo build -p control --example golden-2-live";
    for what in ["serves", "wishes"] {
        let mut command = Command::new(&live);
        command.env_clear().arg(&profile).arg(what);
        command.arg(folder.path().join("file")).stdin(Stdio::null());
        command.stdout(Stdio::piped()).stderr(Stdio::piped());
        let mut program = Program(with_secrets(command).spawn().unwrap());
        // virtax never answers, so without the lock `serves` would stay there.
        while program.0.try_wait().unwrap().is_none() {
            assert!(
                silent.virtax.accept().is_err(),
                "{what} asked virtax. {hint}"
            );
            std::thread::yield_now();
        }
        let mut error = String::new();
        let mut output = program.0.stderr.take().unwrap();
        output.read_to_string(&mut error).unwrap();
        let code = program.0.wait().unwrap().code();
        assert_eq!(code, Some(1), "{what}: {error}{hint}");
        let sentence = format!("the ledger {} is in use", ledger.display());
        assert!(error.starts_with(&sentence), "{what}: {error}{hint}");
    }
}

/// Its databases are from that program too. This one can't read the people in them, so each page would fail.
#[test]
fn a_ledger_of_an_older_program_stops_the_start_and_stays_as_it_is() {
    let silent = Silent::new();
    let folder = own_folder();
    let ledger = folder.path().join("ledger.sqlite");
    let format_1 = include_str!("../../../crates/adapters/sqlite/src/schema.sql");
    let old = rusqlite::Connection::open(&ledger).unwrap();
    old.execute_batch(format_1).unwrap();
    old.close().unwrap();
    let before = fs::read(&ledger).unwrap();
    let settings = silent.settings(&ledger).to_string();
    let profile = profile(&folder, "live-old-ledger.json", &settings);
    for program in [
        env!("CARGO_BIN_EXE_control"),
        env!("CARGO_BIN_EXE_first-database"),
    ] {
        let mut command = Command::new(program);
        command.arg(&profile).env_clear();
        let output = with_secrets(command).output().unwrap();
        let error = String::from_utf8(output.stderr).unwrap();
        assert_eq!(output.status.code(), Some(1), "{program}: {error}");
        assert_eq!(output.stdout, b"", "{program} is not ready");
        let sentence = format!("the ledger {} is from an older control", ledger.display());
        // And what to do.
        for part in [sentence.as_str(), "`ledger_file`", "first-database"] {
            assert!(error.contains(part), "{part}: {program}: {error}");
        }
        assert!(fs::read(&ledger).unwrap() == before, "{program} changed it");
        assert!(silent.virtax.accept().is_err(), "{program} asked virtax");
    }
}

/// No `control` has ever made such a file: `ledger_file` names a wrong one.
#[test]
fn a_file_of_another_program_is_not_called_an_older_ledger() {
    let silent = Silent::new();
    let folder = own_folder();
    let ledger = folder.path().join("notes.sqlite");
    let other = rusqlite::Connection::open(&ledger).unwrap();
    other.execute_batch("CREATE TABLE notes (text)").unwrap();
    other.close().unwrap();
    let settings = silent.settings(&ledger).to_string();
    let profile = profile(&folder, "live-not-a-ledger.json", &settings);
    let output = with_secrets(control(&profile)).output().unwrap();
    let error = String::from_utf8(output.stderr).unwrap();
    assert_eq!(output.status.code(), Some(1), "{error}");
    assert!(error.contains("no connection to the ledger"), "{error}");
    assert!(!error.contains("older control"), "{error}");
}

#[test]
fn a_wrong_start_names_the_setting() {
    let text = OFFLINE.replace("\"host\"", "\"hots\"");
    let folder = own_folder();
    let output = control(&profile(&folder, "offline-wrong.json", &text)).output();
    let output = output.unwrap();
    assert_eq!(output.status.code(), Some(1));
    let error = String::from_utf8(output.stderr).unwrap();
    assert!(error.contains("host") || error.contains("hots"), "{error}");
}

/// Most often it is the same program, started twice. Nothing has been made then, and nobody is told to open
/// anything.
#[test]
fn a_port_that_is_taken_is_named_with_what_to_do() {
    let other = TcpListener::bind("127.0.0.1:0").unwrap();
    let taken = other.local_addr().unwrap().to_string();
    let folder = own_folder();
    for setting in ["public_address", "data_address"] {
        let mut settings: serde_json::Value = serde_json::from_str(OFFLINE).unwrap();
        for one in ["public_address", "data_address"] {
            settings[one] = "127.0.0.1:0".into();
        }
        settings[setting] = taken.clone().into();
        let text = settings.to_string();
        let file = profile(&folder, &format!("offline-taken-{setting}.json"), &text);
        let output = control(&file).output().unwrap();
        assert_eq!(output.status.code(), Some(1));
        assert_eq!(String::from_utf8(output.stdout).unwrap(), "");
        let error = String::from_utf8(output.stderr).unwrap();
        let what_to_do = format!("Stop the program that uses it, or change {setting} in");
        for part in [
            format!("{taken} is taken"),
            what_to_do,
            file.to_str().unwrap().to_owned(),
        ] {
            assert!(error.contains(&part), "{part}: {error}");
        }
    }
}

/// An address that this computer doesn't have (it is one for examples) is another mistake than a taken port.
#[test]
fn an_address_that_cannot_be_used_is_named_and_not_called_taken() {
    let text = OFFLINE.replace("127.0.0.1:8080", "192.0.2.1:8080");
    // Plain http is only for this computer.
    let text = text.replace("\"http\"", "\"https\"");
    let folder = own_folder();
    let output = control(&profile(&folder, "offline-foreign.json", &text)).output();
    let output = output.unwrap();
    assert_eq!(output.status.code(), Some(1));
    let error = String::from_utf8(output.stderr).unwrap();
    for part in ["public_address", "192.0.2.1:8080"] {
        assert!(error.contains(part), "{part}: {error}");
    }
    assert!(!error.contains("taken"), "{error}");
}

/// "missing" would send the owner looking in the wrong place.
#[test]
fn a_secret_that_is_not_text_does_not_fit() {
    let live = include_str!("../profiles/live.json");
    let folder = own_folder();
    let mut command = control(&profile(&folder, "live-odd-secret.json", live));
    command.env("CONTROL_DOORMAN_KEY", OsStr::from_bytes(&[0xff; 40]));
    let output = command.output().unwrap();
    assert_eq!(output.status.code(), Some(1));
    let error = String::from_utf8(output.stderr).unwrap();
    assert!(
        error.contains("setting CONTROL_DOORMAN_KEY: not a value that fits"),
        "{error}"
    );
}
