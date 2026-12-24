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
use demo::cast::{ANA, DORIAN, MIRA, TOMA};
use demo::start::READY;
use std::io::{BufRead, BufReader, Read};
use std::net::SocketAddr;
use std::process::{Child, ChildStdout, Command, Stdio};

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
    let door = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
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

/// What Docker says about the four containers and their networks.
fn is_closed_from_outside(ids: &[&str]) {
    let look = |id: &str, what: &str| docker(&["inspect", "-f", what, id]);
    let mut networks: Vec<_> = Vec::new();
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
        let names = "{{range $name, $_ := .NetworkSettings.Networks}}{{$name}} {{end}}";
        networks.push(look(id, names));
    }
    networks.sort();
    networks.dedup();
    assert_eq!(networks.len(), 4, "{networks:?}");
    for network in &networks {
        let network = network.trim();
        assert_eq!(
            docker(&["network", "inspect", "-f", "{{.Internal}}", network]),
            "true"
        );
    }
}

/// Rules 2 and 3 of the spec, looked at from outside and from inside.
#[tokio::test]
#[ignore = "needs Docker: demo/test"]
async fn a_version_is_shut_in() {
    let program = Program::start();
    let filter = format!("label={}", program.label());
    let ids = docker(&["ps", "-q", "--filter", &filter]);
    let ids: Vec<_> = ids.lines().collect();
    assert_eq!(
        ids.len(),
        4,
        "the normal app, Ana's, Mira's and the hostile one"
    );
    is_closed_from_outside(&ids);

    // The way in is there, so "no" below is a wall and not a broken test.
    let hostile = ids.iter().find(|id| {
        let there = "echo file_exists('/var/www/html/pages/hostile.php') ? 'yes' : 'no';";
        php(id, there) == "yes"
    });
    let hostile = hostile.expect("the hostile version has a container");
    assert!(reaches(hostile, "127.0.0.1", "80"));
    assert!(
        !reaches(hostile, "1.1.1.1", "80"),
        "it reaches the internet"
    );
    for other in ids.iter().filter(|id| *id != hostile) {
        let address = "{{range .NetworkSettings.Networks}}{{.IPAddress}}{{end}}";
        let other = docker(&["inspect", "-f", address, other]);
        assert!(
            !reaches(hostile, &other, "80"),
            "it reaches another version"
        );
    }
    let data = php(hostile, "echo getenv('APP_DATA_URL');");
    let (host, port) = data
        .strip_prefix("http://")
        .unwrap()
        .split_once(':')
        .unwrap();
    assert!(reaches(hostile, host, port), "it can't ask for data");
    let public = program.public.port().to_string();
    assert!(
        !reaches(hostile, host, &public),
        "it reaches the visitors' address"
    );

    let page = Browser::sign_in(program.public, DORIAN).await;
    let page = page.app_page("/hostile?do=ask&path=/v1/me").await;
    assert!(page.contains("<pre id=\"got\">200 "), "{page}");
    assert_eq!(program.ends_with("-TERM"), Some(0));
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
        8,
        "four containers and four networks"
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
