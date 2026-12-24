//! The program with real containers and the real PHP. `demo/test` starts it. It needs Docker, and one of
//! these runs at a time: they look at everything with our label.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

#[path = "start/browser.rs"]
mod browser;

use browser::{Browser, between};
use demo::cast::{ANA, DORIAN, IONA, MIRA, TOMA};
use demo::recorded::recorded;
use demo::start::READY;
use std::io::{BufRead, BufReader, Read};
use std::net::{Ipv4Addr, SocketAddr, TcpListener};
use std::process::{Child, ChildStdout, Command, Stdio};
use yours_core::access::Role;

const LABEL: &str = "yours-demo";
/// The image that every start leaves here.
const IMAGE: &str = "yours-demo/class-app:release-1";

fn docker(words: &[&str]) -> String {
    let done = Command::new("docker").args(words).output().unwrap();
    let error = String::from_utf8_lossy(&done.stderr);
    assert!(done.status.success(), "docker {words:?}: {error}");
    String::from_utf8(done.stdout).unwrap().trim().to_owned()
}

/// IDs of containers and networks with this label, or with this value of it.
fn labelled(label: &str) -> Vec<String> {
    let filter = format!("label={label}");
    let containers = docker(&["ps", "-aq", "--no-trunc", "--filter", &filter]);
    let networks = docker(&["network", "ls", "-q", "--no-trunc", "--filter", &filter]);
    let both = [containers, networks].join("\n");
    both.lines()
        .filter(|id| !id.is_empty())
        .map(str::to_owned)
        .collect()
}

/// A port that was free a moment ago.
fn free_port() -> u16 {
    let door = TcpListener::bind("127.0.0.1:0").unwrap();
    door.local_addr().unwrap().port()
}

struct Program {
    child: Child,
    out: BufReader<ChildStdout>,
    public: SocketAddr,
}

impl Drop for Program {
    /// A test that fails leaves no program behind. Its containers go with the next start.
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn command(words: &[&str]) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_demo"));
    command.args(words).stdout(Stdio::piped());
    command
}

impl Program {
    fn start() -> Self {
        let port = free_port();
        let mut child = command(&["--port", &port.to_string()]).spawn().unwrap();
        let mut out = BufReader::new(child.stdout.take().unwrap());
        let mut said = String::new();
        while !said.contains(READY) {
            let read = out.read_line(&mut said).unwrap();
            assert_ne!(read, 0, "it has ended. It said: {said}");
        }
        let public = SocketAddr::from(([127, 0, 0, 1], port));
        Self { child, out, public }
    }

    fn label(&self) -> String {
        let stat = std::fs::read_to_string(format!("/proc/{}/stat", self.child.id())).unwrap();
        let (_, fields) = stat.rsplit_once(") ").unwrap();
        let started = fields.split(' ').nth(19).unwrap();
        format!("{LABEL}={}-{started}", self.child.id())
    }

    fn ends_with(mut self, signal: &str) -> Option<i32> {
        let id = self.child.id().to_string();
        let sent = Command::new("kill").args([signal, &id]).status().unwrap();
        assert!(sent.success());
        self.out.read_to_string(&mut String::new()).unwrap();
        self.child.wait().unwrap().code()
    }
}

/// Runs a line of PHP in a container and gives back what it prints.
fn php(container: &str, code: &str) -> String {
    docker(&["exec", container, "php", "-r", code])
}

fn reaches(container: &str, host: &str, port: &str) -> bool {
    let code = format!("echo @fsockopen('{host}', {port}, $n, $why, 3) ? 'yes' : 'no';");
    php(container, &code) == "yes"
}

#[tokio::test]
#[ignore = "needs Docker: demo/test"]
async fn three_people_use_the_real_app() {
    let program = Program::start();
    let public = program.public;
    let long = "/assignment?id=5";

    let mira = Browser::sign_in(public, MIRA).await;
    let list = mira.app_page("/missed-deadlines").await;
    let list = between(&list, "Missed two deadlines in a row", "</section>");
    // As the judges of first test 2 have seen it. Only she is on it, also with the texts of the demo.
    assert_eq!(list.matches("<tr id=\"person-").count(), 1, "{list}");
    assert!(list.contains("Ana Mără"), "{list}");

    let ana = Browser::sign_in(public, ANA).await;
    let page = ana.app_page(long).await;
    assert_eq!(page.matches("name=\"step-").count(), 6, "{page}");
    assert!(!page.contains(" checked"), "{page}");
    ana.saves(long, "Save steps", "form=steps&step-2=1").await;
    ana.signs_out().await;

    let toma = Browser::sign_in(public, TOMA).await;
    let page = toma.app_page("/").await;
    assert!(page.contains("Hello, Toma Brin"), "{page}");
    assert!(!page.contains("Missed deadlines"), "{page}");

    let page = Browser::sign_in(public, ANA).await.app_page(long).await;
    assert_eq!(page.matches(" checked").count(), 1, "{page}");
    assert!(
        between(&page, "name=\"step-2\"", ">").contains(" checked"),
        "{page}"
    );

    assert_eq!(program.ends_with("-INT"), Some(0));
    assert_eq!(labelled(LABEL), Vec::<String>::new());
}

/// The names of the networks that this container is in.
fn networks(container: &str) -> Vec<String> {
    let names = "{{range $name, $_ := .NetworkSettings.Networks}}{{$name}} {{end}}";
    let names = docker(&["inspect", "-f", names, container]);
    names.split_whitespace().map(str::to_owned).collect()
}

/// Its addresses in them.
fn addresses(container: &str) -> Vec<String> {
    let all = "{{range .NetworkSettings.Networks}}{{.IPAddress}} {{end}}";
    let all = docker(&["inspect", "-f", all, container]);
    all.split_whitespace().map(str::to_owned).collect()
}

/// What Docker says about the containers of a run, versions and relays.
fn is_closed_from_outside(ids: &[&str]) {
    let look = |id: &str, what: &str| docker(&["inspect", "-f", what, id]);
    for id in ids {
        assert_eq!(look(id, "{{json .HostConfig.PortBindings}}"), "{}");
        assert_eq!(look(id, "{{json .Mounts}}"), "[]");
        assert_eq!(look(id, "{{.HostConfig.Privileged}}"), "false");
        assert!(look(id, "{{json .HostConfig.SecurityOpt}}").contains("no-new-privileges"));
        assert!(look(id, "{{json .HostConfig.CapDrop}}").contains("ALL"));
        for limit in ["Memory", "NanoCpus", "PidsLimit"] {
            let limit = look(id, &format!("{{{{.HostConfig.{limit}}}}}"));
            assert!(limit.parse::<u64>().unwrap() > 0);
        }
        for network in networks(id) {
            let is_internal = docker(&["network", "inspect", "-f", "{{.Internal}}", &network]);
            assert_eq!(is_internal, "true", "{network}");
        }
    }
}

/// Every address at which a container could look for this computer.
fn addresses_of_this_computer(ids: &[&str]) -> Vec<String> {
    let own = Command::new("hostname").arg("-I").output().unwrap();
    let own = String::from_utf8(own.stdout).unwrap();
    let mut all: Vec<_> = own.split_whitespace().map(str::to_owned).collect();
    // A container without IPv6 has no way to one.
    all.retain(|address| address.contains('.'));
    for id in ids {
        for address in addresses(id) {
            // Docker gives this one to the computer, if to anybody.
            let (network, _) = address.rsplit_once('.').unwrap();
            all.push(format!("{network}.1"));
        }
    }
    all.sort();
    all.dedup();
    all.push("host.docker.internal".to_owned());
    all
}

/// A service that listens on every address, as SSH does on many computers. A relay reaches it.
fn reaches_no_service_of_this_computer(version: &str, relay: &str, here: &[String]) {
    let service = TcpListener::bind((Ipv4Addr::UNSPECIFIED, 0)).unwrap();
    let port = service.local_addr().unwrap().port().to_string();
    let from_a_relay = here.iter().any(|address| reaches(relay, address, &port));
    assert!(
        from_a_relay,
        "nobody reaches the service, so this proves nothing"
    );
    for address in here {
        let reached = reaches(version, address, &port);
        assert!(!reached, "it reaches this computer at {address}");
    }
}

/// Rules 2 and 3 of the spec and the wall, looked at from outside and from inside.
#[tokio::test]
#[ignore = "needs Docker: demo/test"]
async fn a_version_is_shut_in() {
    let program = Program::start();
    let filter = format!("label={}", program.label());
    let ids = docker(&["ps", "-q", "--filter", &filter]);
    let ids: Vec<_> = ids.lines().collect();
    is_closed_from_outside(&ids);
    let (versions, relays): (Vec<&str>, Vec<&str>) =
        ids.iter().partition(|id| networks(id).len() == 1);
    let normal_app_ana_mira_and_hostile = 4;
    assert_eq!(versions.len(), normal_app_ana_mira_and_hostile);
    assert_eq!(relays.len(), 4, "one for each");
    let mut inner: Vec<_> = versions.iter().flat_map(|id| networks(id)).collect();
    inner.sort();
    inner.dedup();
    assert_eq!(inner.len(), 4, "{inner:?}");

    // The way in is there, so "no" below is a wall and not a broken test.
    let hostile = versions.iter().find(|id| {
        let there = "echo file_exists('/var/www/html/pages/hostile.php') ? 'yes' : 'no';";
        php(id, there) == "yes"
    });
    let hostile = hostile.expect("the hostile version has a container");
    assert!(reaches(hostile, "127.0.0.1", "80"));
    let internet = reaches(hostile, "1.1.1.1", "80");
    assert!(!internet, "it reaches the internet");

    let here = addresses_of_this_computer(&ids);
    reaches_no_service_of_this_computer(hostile, relays[0], &here);

    let own = networks(hostile);
    for other in ids.iter().filter(|id| **id != *hostile) {
        if networks(other).contains(&own[0]) {
            continue;
        }
        for address in addresses(other) {
            for port in ["80", "8080", "9000"] {
                let reached = reaches(hostile, &address, port);
                assert!(!reached, "it reaches another version at {address}:{port}");
            }
        }
    }
    let data = php(hostile, "echo getenv('APP_DATA_URL');");
    let data = data.strip_prefix("http://").unwrap();
    let (host, port) = data.split_once(':').unwrap();
    assert!(reaches(hostile, host, port), "it can't ask for data");
    let public = program.public.port().to_string();
    for address in here.iter().map(String::as_str).chain([host]) {
        let reached = reaches(hostile, address, &public);
        assert!(!reached, "it reaches the visitors' port at {address}");
    }

    let page = Browser::sign_in(program.public, DORIAN).await;
    let page = page.app_page("/hostile?do=ask&path=/v1/me").await;
    assert!(page.contains("<pre id=\"got\">200 "), "{page}");
    assert_eq!(program.ends_with("-TERM"), Some(0));
    assert_eq!(labelled(LABEL), Vec::<String>::new());
}

/// Sends the recorded wish of this role, waits until it can be tried, and keeps it.
async fn makes_and_keeps(browser: &Browser, role: Role, path: &str, sees: &str) {
    let wishes = recorded();
    let wish = wishes.iter().find(|wish| wish.role == role).unwrap();
    let answer = browser.wishes(&wish.words).await;
    assert!(answer.starts_with("HTTP/1.1 303"), "{answer}");
    browser.waits_for("/trial/yes").await;
    let (now, tried) = (browser.app_page(path).await, browser.tried_page(path).await);
    assert!(!now.contains(sees), "before the yes: {now}");
    assert!(tried.contains(sees), "{tried}");
    let answer = browser.decides("/trial/yes").await;
    assert!(answer.starts_with("HTTP/1.1 303"), "{answer}");
}

/// The recorded answers in the real app: tested, tried and kept.
#[tokio::test]
#[ignore = "needs Docker: demo/test"]
async fn two_wishes_are_made_in_the_real_app() {
    let program = Program::start();
    let public = program.public;
    let iona = Browser::sign_in(public, IONA).await;
    let page = iona.app_page("/this-week").await;
    assert!(page.starts_with("HTTP/1.1 404"), "{page}");
    makes_and_keeps(&iona, Role::Parent, "/this-week", "Due this week").await;
    let page = iona.app_page("/this-week").await;
    let due = between(&page, "Due this week", "</section>");
    assert!(due.contains("Keep a field notebook"), "{due}");
    assert!(page.contains("Messages this week"), "{page}");
    let toma = Browser::sign_in(public, TOMA).await;
    let page = toma.app_page("/this-week").await;
    assert!(page.starts_with("HTTP/1.1 404"), "{page}");

    // This one saves something, so it needs its own family.
    let (elia, long) = ("pupil-3", "/assignment?id=5");
    let browser = Browser::sign_in(public, elia).await;
    makes_and_keeps(&browser, Role::Pupil, long, "Save ticks").await;
    let page = browser.app_page(long).await;
    assert_eq!(page.matches("name=\"step-").count(), 6, "{page}");
    assert!(!page.contains(" checked"), "{page}");
    browser
        .saves(long, "Save ticks", "save=ticks&step-2=1")
        .await;
    browser.signs_out().await;
    let page = Browser::sign_in(public, elia).await.app_page(long).await;
    assert_eq!(page.matches(" checked").count(), 1, "{page}");
    let second = between(&page, "name=\"step-2\"", ">");
    assert!(second.contains(" checked"), "{page}");

    assert_eq!(program.ends_with("-INT"), Some(0));
    assert_eq!(labelled(LABEL), Vec::<String>::new());
}

#[test]
#[ignore = "needs Docker: demo/test"]
fn after_a_kill_the_next_start_removes_the_rest_and_nothing_else() {
    let killed = Program::start();
    let label = killed.label();
    assert_eq!(killed.ends_with("-KILL"), None);
    assert_eq!(
        labelled(&label).len(),
        16,
        "four versions, each with a relay and two networks"
    );

    // Beside it: one without our label, and one of a demo that still runs. PID 1 always does.
    let stat = std::fs::read_to_string("/proc/1/stat").unwrap();
    let started = stat
        .rsplit_once(") ")
        .unwrap()
        .1
        .split(' ')
        .nth(19)
        .unwrap()
        .to_owned();
    let running = format!("{LABEL}=1-{started}");
    let other = "somebody-elses=1";
    let add = |label: &str| docker(&["create", "--label", label, "--network", "none", IMAGE]);
    let others = [add(&running), add(other)];

    let mut check = command(&["--check", "--port", &free_port().to_string()]);
    let check = check.output().unwrap();
    let said = String::from_utf8(check.stdout).unwrap();
    let left = (labelled(&label), labelled(&running), labelled(other));
    for id in &others {
        docker(&["rm", "-f", id]);
    }
    assert!(check.status.success(), "{said}");
    assert_eq!(
        said.lines()
            .filter(|line| line.starts_with("  ok  "))
            .count(),
        5,
        "{said}"
    );
    assert_eq!(left.0, Vec::<String>::new(), "of the killed one");
    assert_eq!(left.1, [others[0].clone()], "of the one that still runs");
    assert_eq!(left.2, [others[1].clone()], "without our label");
}

/// A closed terminal.
#[test]
#[ignore = "needs Docker: demo/test"]
fn a_closed_terminal_leaves_nothing() {
    let program = Program::start();
    assert_eq!(program.ends_with("-HUP"), Some(0));
    assert_eq!(labelled(LABEL), Vec::<String>::new());
}
