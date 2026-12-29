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
#[path = "live/crash.rs"]
mod crash;
#[path = "live/relay.rs"]
mod relay;
#[path = "live/rights.rs"]
mod rights;
#[path = "live/writes.rs"]
mod writes;

use browser::{Browser, between};
use demo::cast::{ANA, DORIAN, IONA, MIRA, TOMA};
use demo::docker::{Cli, Docker, Image};
use demo::recorded::recorded;
use demo::start::READY;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpListener};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdout, Command, Stdio};
use std::time::{Duration, Instant};
use yours_core::access::Role;

const LABEL: &str = "yours-demo";
/// What the program runs beside each version.
const RELAY: &str = include_str!("../src/docker/relay.php");
/// The relays end within a moment. This is only there so that a fault ends the test.
const LONGEST: Duration = Duration::from_secs(30);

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
    let mut ids: Vec<_> = ids.lines().map(str::to_owned).collect();
    ids.sort();
    ids
}

/// The network that Docker was told to give it.
fn network(id: &str) -> String {
    docker(&["inspect", "-f", "{{.HostConfig.NetworkMode}}", id])
}

/// The containers of a run: the versions, and the relays.
fn both_kinds(label: &str) -> (Vec<String>, Vec<String>) {
    let ids = labelled(label).into_iter();
    ids.partition(|id| network(id) == "none")
}

/// The versions and the relays of a run. No version has a network, and each relay is in the closed one of a version of its own.
fn without_a_network(label: &str) -> (Vec<String>, Vec<String>) {
    let (versions, relays) = both_kinds(label);
    let mut inside: Vec<_> = relays.iter().map(|id| network(id)).collect();
    let mut wanted: Vec<_> = versions
        .iter()
        .map(|id| format!("container:{id}"))
        .collect();
    inside.sort();
    wanted.sort();
    assert_eq!(inside, wanted);
    (versions, relays)
}

/// Waits until exactly these have this label.
fn only_these_are_left(wanted: &[String], label: &str) {
    let began = Instant::now();
    while labelled(label) != wanted {
        if began.elapsed() > LONGEST {
            let (filter, says) = (format!("label={label}"), "{{.Names}}: {{.Status}}");
            let there = docker(&["ps", "-a", "--filter", &filter, "--format", says]);
            panic!("after {LONGEST:?} there are\n{there}");
        }
    }
}

/// The folder of the first release.
fn class_app() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../guests/class-app")
}

/// The networks that the demo could have made, by its label and by its name. Other programs on this computer make and remove
/// their own at any time. The demo makes none: with Tailscale, each one can break the internet for a moment.
fn networks() -> Vec<String> {
    let ours = ["label", "name"].map(|what| {
        let filter = format!("{what}={LABEL}");
        docker(&["network", "ls", "-q", "--no-trunc", "--filter", &filter])
    });
    let ids = ours.iter().flat_map(|ids| ids.lines());
    ids.map(str::to_owned).collect()
}

/// What the demo could leave that is no container: volumes and images, also one without a name (`-a`). Its image of the app
/// stays, and that has no label.
fn volumes_and_images() -> Vec<String> {
    let (label, name) = (format!("label={LABEL}"), format!("name={LABEL}"));
    let kinds = [
        ["volume", "ls", "-q", "--filter", &label],
        ["volume", "ls", "-q", "--filter", &name],
        ["image", "ls", "-aq", "--filter", &label],
    ];
    let there = kinds.map(|words| docker(&words));
    let ids = there.iter().flat_map(|ids| ids.lines());
    ids.map(str::to_owned).collect()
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

/// Only this version has the page.
fn hostile(versions: &[String]) -> &str {
    let there = "echo file_exists('/var/www/html/pages/hostile.php') ? 'yes' : 'no';";
    let its = versions.iter().find(|id| php(id, there) == "yes");
    its.expect("the hostile version has a container")
}

/// Everybody may write into this folder, so a "no" is about the disk and not about whoever asks.
fn can_write(container: &str, user: &str) -> bool {
    let line = "(echo x > /tmp/x) 2>/dev/null && echo yes || echo no";
    docker(&["exec", "--user", user, container, "sh", "-c", line]) == "yes"
}

/// What the system says about the program of this container. A relay needs nothing, so it has no rights and no disk.
fn has_no_rights(relay: &str) {
    let itself = docker(&["exec", relay, "cat", "/proc/1/status"]);
    let line = |name: &str| {
        let mut lines = itself.lines().filter_map(|line| line.split_once(":\t"));
        let found = lines.find(|(its, _)| *its == name);
        found.unwrap_or_else(|| panic!("no {name} in {itself}")).1
    };
    for name in ["Uid", "Gid"] {
        let mut ids = line(name).split('\t');
        assert!(ids.all(|id| id != "0"), "it is root: {itself}");
    }
    for name in ["CapInh", "CapPrm", "CapEff", "CapBnd", "CapAmb"] {
        assert_eq!(line(name).trim_matches('0'), "", "{name}: {itself}");
    }
    // Not even root can.
    for user in ["65534", "0"] {
        assert!(!can_write(relay, user), "user {user} can write");
    }
}

#[tokio::test]
#[ignore = "needs Docker: demo/test"]
async fn three_people_use_the_real_app() {
    let before = networks();
    let program = Program::start();
    assert_eq!(networks(), before, "it has made a network");
    without_a_network(&program.label());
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
    let is_closed = look("{{.HostConfig.ReadonlyRootfs}}");
    assert_eq!(is_closed, "true", "{} has a disk", look("{{.Name}}"));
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
    let (versions, relays) = without_a_network(&program.label());
    let ids = versions.iter().chain(&relays);
    ids.for_each(|id| is_closed_from_outside(id));
    assert_eq!(
        versions.len(),
        4,
        "the normal app, Ana's, Mira's and the hostile one"
    );
    relays.iter().for_each(|id| has_no_rights(id));

    let hostile = hostile(&versions);
    // The same line works here, so "no" in a relay is its closed disk.
    assert!(can_write(hostile, "65534"));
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
    let page = browser.waits_for("/trial/yes").await;
    // The owner's real checks have passed on it. Otherwise it stands there, also if nobody could run them.
    assert!(!page.contains("At the next update"), "{page}");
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
    let before = networks();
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

    // This one saves something, so it needs its own family. Lina has one open task: the walk of class 7b.
    let (lina, long) = ("pupil-5", "/assignment?id=8");
    let browser = Browser::sign_in(public, lina).await;
    makes_and_keeps(&browser, Role::Pupil, long, "Save ticks").await;
    let page = browser.app_page(long).await;
    assert_eq!(page.matches("name=\"step-").count(), 4, "{page}");
    assert!(!page.contains(" checked"), "{page}");
    browser
        .saves(long, "Save ticks", "save=ticks&step-2=1")
        .await;
    browser.signs_out().await;
    let page = Browser::sign_in(public, lina).await.app_page(long).await;
    assert_eq!(page.matches(" checked").count(), 1, "{page}");
    let second = between(&page, "name=\"step-2\"", ">");
    assert!(second.contains(" checked"), "{page}");

    assert_eq!(networks(), before, "it has made a network");
    // Those of the wishes are made like the first four.
    let (versions, relays) = without_a_network(&program.label());
    assert!(versions.len() > 4, "no wish has a container");
    let ids = versions.iter().chain(&relays);
    ids.for_each(|id| is_closed_from_outside(id));
    versions
        .iter()
        .for_each(|id| writes::is_closed_from_inside(id));
    relays.iter().for_each(|id| has_no_rights(id));
    assert_eq!(program.ends_with("-INT"), Some(0));
    assert_eq!(labelled(LABEL), Vec::<String>::new());
}

#[test]
#[ignore = "needs Docker: demo/test"]
fn after_a_kill_the_next_start_removes_the_rest_and_nothing_else() {
    let killed = Program::start();
    let label = killed.label();
    let (versions, relays) = both_kinds(&label);
    assert_eq!((versions.len(), relays.len()), (4, 4));
    assert_eq!(killed.ends_with("-KILL"), None);
    // The relays end by themselves, because nobody holds their pipes any more.
    only_these_are_left(&versions, &label);
    let more = volumes_and_images();
    assert_eq!(more, Vec::<String>::new(), "beside the containers");
    versions.iter().for_each(|id| {
        let volumes = docker(&["inspect", "-f", "{{json .Mounts}}", id]);
        assert_eq!(volumes, "[]");
    });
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
    assert_eq!(volumes_and_images(), Vec::<String>::new());
}

/// Somebody starts the demo a second time, or that of another checkout, while this one runs.
#[tokio::test]
#[ignore = "needs Docker: demo/test"]
async fn another_build_does_not_change_what_a_demo_starts_next() {
    let app = class_app();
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
    assert_ne!(theirs, ours, "other files, and the same name");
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

/// "No network" is only what Docker was told, and the first word of a relay is the only look at what is really there. In a
/// demo it is always `lo`, so here one runs where there is more: on the `bridge` that every Docker has. None is made.
#[tokio::test]
#[ignore = "needs Docker: demo/test"]
async fn a_relay_sees_a_network_when_there_is_one() {
    let Image(image) = Cli.build(&class_app()).await.unwrap();
    let before = networks();
    // It ends by itself, also when this test is killed.
    let sleeps = ["--entrypoint", "sleep", &image, "300"];
    let other = ["run", "--detach", "--rm", "--network", "bridge"];
    let other = docker(&[&other[..], &sleeps].concat());
    let beside = format!("container:{other}");
    let relay = ["run", "--rm", "--interactive", "--network", &beside];
    let code = ["--entrypoint", "php", &image, "-n", "-r", RELAY];
    // Its pipe is closed from the beginning, so it says its first word and ends.
    let relay = Command::new("docker")
        .args(relay)
        .args(code)
        .stdin(Stdio::null())
        .output();
    docker(&["rm", "-f", &other]);
    assert_eq!(networks(), before, "it has made a network");
    let said = relay.unwrap();
    let why = String::from_utf8_lossy(&said.stderr);
    // `r`, the number 0 and a length (9 bytes in all), and then the names.
    assert!(said.stdout.starts_with(b"r\0\0\0\0"), "{why}");
    let names = String::from_utf8_lossy(&said.stdout[9..]);
    let names: Vec<_> = names.split(' ').collect();
    assert!(names.contains(&"lo") && names.len() > 1, "{names:?}");
}

/// Begins 20 questions at once, and ends them after a word. Then it says how many have got an answer, and takes none: it only
/// looks at the first bytes.
const TWENTY: &str = r#"
    $all = [];
    for ($n = 0; $n < 20; $n++) {
        $one = stream_socket_client('tcp://127.0.0.1:9000', $no, $why, 5) ?: exit("no connection: $why\n");
        fwrite($one, "GET /v1/me HTTP/1.1\r\nHost: data\r\nConnection: close\r\n");
        $all[] = $one;
    }
    echo "begun\n";
    fgets(STDIN);
    foreach ($all as $one) {
        fwrite($one, "\r\n");
    }
    $answered = 0;
    $until = microtime(true) + 10;
    foreach ($all as $one) {
        [$read, $none] = [[$one], null];
        if (stream_select($read, $none, $none, max(0, (int) ceil($until - microtime(true))))) {
            $first = (string) stream_socket_recvfrom($one, 9, STREAM_PEEK);
            $answered += $first === 'HTTP/1.1 ' ? 1 : 0;
        }
    }
    echo "$answered answers\n";
    fgets(STDIN);
"#;

/// The relay takes four questions at once, and the others wait at its door. A fifth would be rubbish for the demo, and it
/// would give this version up, also an honest one. Until they are ended, the first four keep their places.
#[tokio::test]
#[ignore = "needs Docker: demo/test"]
async fn a_version_that_asks_a_lot_at_once_waits_and_nobody_else_does() {
    let program = Program::start();
    let (versions, _) = both_kinds(&program.label());
    let toma = Browser::sign_in(program.public, TOMA).await;
    let others = async || {
        let page = toma.app_page("/").await;
        assert!(page.contains("Hello, Toma Brin"), "{page}");
    };
    others().await;
    let mut asks = Command::new("docker")
        .args(["exec", "-i", hostile(&versions), "php", "-r", TWENTY])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut word = asks.stdin.take().unwrap();
    let mut said = BufReader::new(asks.stdout.take().unwrap()).lines();
    let mut says = || said.next().unwrap().unwrap();
    assert_eq!(says(), "begun");
    others().await;
    writeln!(word).unwrap();
    others().await;
    assert_eq!(says(), "20 answers");
    let page = Browser::sign_in(program.public, DORIAN).await;
    let page = page.app_page("/hostile?do=ask&path=/v1/me").await;
    assert!(page.contains("<pre id=\"got\">200 "), "{page}");
    others().await;
    drop(word);
    asks.wait().unwrap();
    assert_eq!(program.ends_with("-INT"), Some(0));
    assert_eq!(labelled(LABEL), Vec::<String>::new());
}

/// A closed terminal.
#[test]
#[ignore = "needs Docker: demo/test"]
fn a_closed_terminal_leaves_nothing() {
    let program = Program::start();
    assert_eq!(program.ends_with("-HUP"), Some(0));
    assert_eq!(labelled(LABEL), Vec::<String>::new());
}
