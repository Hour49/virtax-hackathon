//! The real program with the `offline` profile. The only test that starts a process, uses sockets
//! and waits in real time: it waits for an answer, never for a time.
#![cfg(target_os = "linux")]
#![allow(clippy::unwrap_used, clippy::panic)]

use std::collections::HashSet;
use std::ffi::OsStr;
use std::fs;
use std::io::{BufRead, BufReader, ErrorKind, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

const OFFLINE: &str = include_str!("../profiles/offline.json");

/// It does not outlive the test, also when that fails.
struct Program(Child);

impl Drop for Program {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn profile(name: &str, text: &str) -> PathBuf {
    let file = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    fs::write(&file, text).unwrap();
    file
}

/// Empty, and of this run only.
fn own_folder(name: &str) -> PathBuf {
    let folder = format!("{name}-{}", std::process::id());
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(folder);
    fs::create_dir(&folder).unwrap();
    folder
}

/// Without any variable of ours, so that a key on this computer changes nothing.
fn control(profile: &PathBuf) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_control"));
    command.arg(profile).env_clear();
    command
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
        settings["virtax_api"] = self.address.clone().into();
        settings["public_address"] = "127.0.0.1:0".into();
        settings["data_address"] = "127.0.0.1:0".into();
        settings["ledger_file"] = ledger.to_str().unwrap().into();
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
    let mut stream = TcpStream::connect(address).unwrap();
    // Longer than it may take, so that no answer is a failure and not a test that never ends.
    let limit = Some(std::time::Duration::from_secs(5));
    stream.set_read_timeout(limit).unwrap();
    let request = format!("GET / HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\n\r\n");
    stream.write_all(request.as_bytes()).unwrap();
    let mut answer = String::new();
    stream.read_to_string(&mut answer).unwrap();
    answer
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

#[test]
fn the_offline_profile_starts_answers_a_page_and_stops() {
    // Port 0: the system picks one that is free, so two runs don't disturb each other.
    let text = OFFLINE
        .replace("127.0.0.1:8080", "127.0.0.1:0")
        .replace("127.0.0.1:8081", "127.0.0.1:0");
    let mut command = control(&profile("offline-free-ports.json", &text));
    let mut program = Program(command.stdout(Stdio::piped()).spawn().unwrap());
    let mut ready = String::new();
    let mut output = BufReader::new(program.0.stdout.take().unwrap());
    output.read_line(&mut ready).unwrap();
    let words: Vec<_> = ready.split_whitespace().collect();
    let ["ready", public, data] = words[..] else {
        panic!("it did not start: {ready:?}")
    };
    let public = public.strip_prefix("public=").unwrap();
    let data = data.strip_prefix("data=").unwrap();
    let port = public.rsplit(':').next().unwrap();
    let app = format!("http://app.localhost:{port}/");

    let page = ask(public, "app.localhost");
    assert!(page.starts_with("HTTP/1.1 200 "), "{page}");
    assert!(page.to_lowercase().contains("content-type: text/html"));
    assert!(
        page.contains(">Pupils<") && page.contains(">Ana Mără<"),
        "{page}"
    );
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

/// The first start makes machines and takes minutes. Whoever comes meanwhile gets a page that says so,
/// and the owner can stop it. Here virtax takes the call and never answers.
#[test]
fn a_start_that_takes_long_says_so_and_can_be_stopped() {
    let silent = Silent::new();
    let free = TcpListener::bind("127.0.0.1:0").unwrap();
    let public = free.local_addr().unwrap().to_string();
    drop(free);
    let folder = own_folder("silent");
    let mut settings = silent.settings(&folder.join("ledger.sqlite"));
    settings["public_address"] = public.clone().into();
    let file = profile("live-silent.json", &settings.to_string());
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

    let id = program.0.id().to_string();
    let told = Command::new("kill").args(["-TERM", &id]).status().unwrap();
    assert!(told.success());
    assert_eq!(program.0.wait().unwrap().code(), Some(0));
    let mut said = String::new();
    let mut output = program.0.stdout.take().unwrap();
    output.read_to_string(&mut said).unwrap();
    assert_eq!(said, "", "it was never ready");
    fs::remove_dir_all(folder).unwrap();
}

/// Each start finishes or takes back what is open in the ledger, so a second program would do that with the
/// work of the first one. Other addresses and another name for the same file change nothing.
#[test]
fn a_second_program_on_the_same_ledger_is_refused_until_the_first_one_has_ended() {
    let silent = Silent::new();
    let folder = own_folder("one-ledger");
    let (ledger, link) = (folder.join("ledger.sqlite"), folder.join("link.sqlite"));
    symlink(&ledger, &link).unwrap();
    let of = |name: &str, ledger: &Path| profile(name, &silent.settings(ledger).to_string());
    let by_name = of("live-one-ledger.json", &ledger);
    let by_link = of("live-one-ledger-link.json", &link);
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
        assert!(error.contains(&sentence), "{program}: {error}");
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
    fs::remove_dir_all(folder).unwrap();
}

#[test]
fn a_wrong_start_names_the_setting() {
    let text = OFFLINE.replace("\"host\"", "\"hots\"");
    let output = control(&profile("offline-wrong.json", &text)).output();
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
    for setting in ["public_address", "data_address"] {
        let mut settings: serde_json::Value = serde_json::from_str(OFFLINE).unwrap();
        for one in ["public_address", "data_address"] {
            settings[one] = "127.0.0.1:0".into();
        }
        settings[setting] = taken.clone().into();
        let text = settings.to_string();
        let file = profile(&format!("offline-taken-{setting}.json"), &text);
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
    let output = control(&profile("offline-foreign.json", &text)).output();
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
    let mut command = control(&profile("live-odd-secret.json", live));
    command.env("CONTROL_DOORMAN_KEY", OsStr::from_bytes(&[0xff; 40]));
    let output = command.output().unwrap();
    assert_eq!(output.status.code(), Some(1));
    let error = String::from_utf8(output.stderr).unwrap();
    assert!(
        error.contains("setting CONTROL_DOORMAN_KEY: not a value that fits"),
        "{error}"
    );
}
