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
use demo::docker::{Cli, Docker, Image};
use demo::recorded::recorded;
use demo::start::READY;
use std::io::{BufRead, BufReader, Read};
use std::net::{SocketAddr, TcpListener};
use std::path::Path;
use std::process::{Child, ChildStdout, Command, Stdio};
use yours_core::access::Role;

const LABEL: &str = "yours-demo";

fn docker(words: &[&str]) -> String {
    let done = Command::new("docker").args(words).output().unwrap();
    let error = String::from_utf8_lossy(&done.stderr);
    assert!(done.status.success(), "docker {words:?}: {error}");
    String::from_utf8(done.stdout).unwrap().trim().to_owned()
}

/// IDs of the containers with this label, or with this value of it.
fn labelled(label: &str) -> Vec<String> {
    let filter = format!("label={label}");
    let ids = docker(&["ps", "-aq", "--no-trunc", "--filter", &filter]);
    ids.lines().map(str::to_owned).collect()
}

/// On a computer with Tailscale, each one that is made or removed can break the internet for a moment.
fn networks() -> String {
    docker(&["network", "ls", "-q", "--no-trunc"])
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
    let before = networks();
    let program = Program::start();
    assert_eq!(networks(), before, "it has made a network");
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

/// What Docker says about every container of the demo.
fn is_closed_from_outside(id: &str) {
    let look = |what: &str| docker(&["inspect", "-f", what, id]);
    assert_eq!(look("{{json .HostConfig.PortBindings}}"), "{}");
    assert_eq!(look("{{json .Mounts}}"), "[]");
    assert_eq!(look("{{.HostConfig.Privileged}}"), "false");
    assert!(look("{{json .HostConfig.SecurityOpt}}").contains("no-new-privileges"));
    assert!(look("{{json .HostConfig.CapDrop}}").contains("ALL"));
    // A version could fill the disk with one.
    assert_eq!(look("{{.HostConfig.LogConfig.Type}}"), "none");
    for limit in ["Memory", "NanoCpus", "PidsLimit"] {
        let limit = look(&format!("{{{{.HostConfig.{limit}}}}}"));
        assert!(limit.parse::<u64>().unwrap() > 0);
    }
}

/// Rules 2 and 3 of the spec and the wall, looked at from outside and from inside.
#[tokio::test]
#[ignore = "needs Docker: demo/test"]
async fn a_version_is_shut_in() {
    let program = Program::start();
    let ids = labelled(&program.label());
    ids.iter().for_each(|id| is_closed_from_outside(id));
    let network = |id: &str| docker(&["inspect", "-f", "{{.HostConfig.NetworkMode}}", id]);
    let (versions, relays): (Vec<_>, Vec<_>) = ids.iter().partition(|id| network(id) == "none");
    assert_eq!(
        versions.len(),
        4,
        "the normal app, Ana's, Mira's and the hostile one"
    );
    // Each relay is in the closed network of one of them.
    let mut inside: Vec<_> = relays.iter().map(|id| network(id)).collect();
    let mut wanted: Vec<_> = versions
        .iter()
        .map(|id| format!("container:{id}"))
        .collect();
    inside.sort();
    wanted.sort();
    assert_eq!(inside, wanted);

    let hostile = versions.iter().find(|id| {
        let there = "echo file_exists('/var/www/html/pages/hostile.php') ? 'yes' : 'no';";
        php(id, there) == "yes"
    });
    let hostile = hostile.expect("the hostile version has a container");
    // Some kernels give every network a few more, which are down and have no address.
    let up = "echo implode(' ', array_keys(array_filter(net_get_interfaces(), fn ($one) => $one['up'])));";
    assert_eq!(php(hostile, up), "lo");
    // The way in is there, so "no" below is a wall and not a broken test.
    assert!(reaches(hostile, "127.0.0.1", "80"));
    let data = php(hostile, "echo getenv('APP_DATA_URL');");
    let data = data.strip_prefix("http://").unwrap().split_once(':');
    let (host, port) = data.unwrap();
    assert!(reaches(hostile, host, port), "it can't ask for data");
    assert!(
        !reaches(hostile, "1.1.1.1", "80"),
        "it reaches the internet"
    );
    let public = program.public.port().to_string();
    let gateway = "{{(index .IPAM.Config 0).Gateway}}";
    let here = docker(&["network", "inspect", "-f", gateway, "bridge"]);
    for address in ["127.0.0.1", &here] {
        assert!(
            !reaches(hostile, address, &public),
            "it reaches the visitors' address at {address}"
        );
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
    // The relays end by themselves, because nobody holds their pipes any more.
    let versions = labelled(&label);
    assert!(versions.len() >= 4, "the four versions");
    let image = docker(&["inspect", "-f", "{{.Config.Image}}", &versions[0]]);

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
    let add = |label: &str| docker(&["create", "--label", label, "--network", "none", &image]);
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

/// Somebody starts the demo a second time, or that of another checkout, while this one runs.
#[tokio::test]
#[ignore = "needs Docker: demo/test"]
async fn another_build_does_not_change_what_a_demo_starts_next() {
    let app = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../guests/class-app");
    let other = Path::new(env!("CARGO_TARGET_TMPDIR")).join("another-app");
    std::fs::create_dir_all(&other).unwrap();
    let copy = Command::new("cp")
        .arg("-r")
        .arg(app.join("."))
        .arg(&other)
        .status();
    assert!(copy.unwrap().success());
    std::fs::write(other.join("public/app.css"), "/* of another checkout */").unwrap();

    let id = |image: &Image| docker(&["image", "inspect", "-f", "{{.Id}}", &image.0]);
    let ours = Cli.build(&app).await.unwrap();
    let before = id(&ours);
    let theirs = Cli.build(&other).await.unwrap();
    assert_eq!(Cli.build(&app).await.unwrap(), ours);
    assert_eq!(id(&ours), before, "the same files were built again");

    // The next container of the first demo.
    let css = "/var/www/html/public/app.css";
    let css = docker(&[
        "run",
        "--rm",
        "--network",
        "none",
        "--entrypoint",
        "cat",
        &ours.0,
        css,
    ]);
    docker(&["image", "rm", &theirs.0]);
    let wanted = std::fs::read_to_string(app.join("public/app.css")).unwrap();
    assert_eq!(css, wanted.trim());
}

/// A closed terminal.
#[test]
#[ignore = "needs Docker: demo/test"]
fn a_closed_terminal_leaves_nothing() {
    let program = Program::start();
    assert_eq!(program.ends_with("-HUP"), Some(0));
    assert_eq!(labelled(LABEL), Vec::<String>::new());
}
