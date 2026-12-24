//! Files, commands and pages in real machines with the class app.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

mod common;

use common::{adapter, direct, machine, operation, point, settings, tag};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use tokio::sync::OnceCell;
use tokio_stream::StreamExt;
use virtax::{Conflict, Error, Missing, TunnelTo};
use yours_adapter_virtax::Virtax;
use yours_core::formats::change::{FilePath, SourceFile};
use yours_core::ids::{MachineId, PointId};
use yours_core::ports::guest::{DialError, Dialer, Limits, Method, PageRequest, Workspace};
use yours_core::ports::platform::{Machines, Networks, PlatformError, Points};
use yours_testkit::suite::guest::{Setup, run};

const LIMITS: Limits = Limits {
    time: Duration::from_secs(10),
    bytes: 1 << 20,
};

/// One machine is enough: every test takes forks of it.
async fn template(virtax: &Virtax) -> &'static PointId {
    static POINT: OnceCell<PointId> = OnceCell::const_new();
    let make = async || {
        let op = operation();
        let (machine, _) = machine(virtax, &op).await;
        // "Running" says nothing about the app: it starts a moment later.
        let healthy = async {
            while virtax
                .send(&machine, &get("/health"), LIMITS)
                .await
                .is_err()
            {
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
        };
        let healthy = tokio::time::timeout(Duration::from_secs(30), healthy);
        healthy.await.expect("the app starts");
        point(virtax, &op, &machine).await
    };
    POINT.get_or_init(make).await
}

async fn fork(virtax: &Virtax) -> MachineId {
    let (point, op) = (template(virtax).await, operation());
    let network = Networks::create(virtax, &tag(&op, 0)).await.unwrap();
    let boot = virtax.copy_boot_disk(point, &tag(&op, 1)).await.unwrap();
    let fork = virtax
        .start_from(point, &boot, &network, &tag(&op, 2))
        .await;
    let fork = fork.unwrap();
    virtax.arrived(&fork).await.unwrap();
    fork
}

fn file(path: &str, content: &str) -> SourceFile {
    SourceFile {
        path: FilePath::new(path).unwrap(),
        content: content.as_bytes().to_vec(),
    }
}

fn get(path: &str) -> PageRequest {
    PageRequest {
        method: Method::Get,
        path: path.to_owned(),
        headers: vec![],
        body: vec![],
    }
}

fn words(command: &[&str]) -> Vec<String> {
    command.iter().map(|word| (*word).to_owned()).collect()
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs virtax: use live.sh"]
async fn the_adapter_passes_the_guest_suite() {
    let virtax = Arc::new(adapter().await);
    run(async || {
        let (awake, asleep) = tokio::join!(fork(&virtax), fork(&virtax));
        virtax.sleep(&asleep).await.unwrap();
        Setup {
            workspace: virtax.clone(),
            dialer: virtax.clone(),
            machine: awake,
            asleep,
            // Apache runs it by itself. The files in `pages` need the data service.
            file: FilePath::new("public/new.php").unwrap(),
            address: "/new.php".to_owned(),
            check: words(&["php", "-l", "public/new.php"]),
            broken: "<?php broken(".to_owned(),
        }
    })
    .await;
}

/// When an app doesn't start with a change, the AI hears what this command said. The app's settings send
/// PHP's errors to a file that may not open in a command, and then only "Errors parsing" is left.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs virtax: use live.sh"]
async fn a_syntax_error_says_where_it_is() {
    let virtax = adapter().await;
    let machine = fork(&virtax).await;
    let page = [file("pages/broken.php", "<?php\n\nreturn [;\n")];
    virtax.write(&machine, &page).await.unwrap();
    let check = words(&["php", "-l", "pages/broken.php"]);
    let checked = virtax.run(&machine, &check, LIMITS).await.unwrap();
    let said = String::from_utf8_lossy(&checked.output);
    eprintln!("exit code {}, output: {said:?}", checked.exit_code);
    assert_ne!(checked.exit_code, 0);
    assert!(said.contains("on line 3"), "{said}");
}

/// The whole of a form arrives, also in many pieces, and the whole page comes back.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs virtax: use live.sh"]
async fn a_form_arrives_whole() {
    let virtax = adapter().await;
    let machine = fork(&virtax).await;
    let echo = "<?php http_response_code(201); header('X-Pass: ' . $_SERVER['HTTP_X_APP_PASS']); \
                echo file_get_contents('php://input');";
    let page = [file("public/echo.php", echo)];
    virtax.write(&machine, &page).await.unwrap();
    let request = PageRequest {
        method: Method::Post,
        path: "/echo.php?x=1".to_owned(),
        headers: vec![("X-App-Pass".to_owned(), "a pass".to_owned())],
        body: b"0123456789".repeat(50_000),
    };
    let page = virtax.send(&machine, &request, LIMITS).await.unwrap();
    assert_eq!(page.status, 201);
    assert!(page.body == request.body, "{} bytes", page.body.len());
    let pass = ("x-pass".to_owned(), "a pass".to_owned());
    assert!(page.headers.contains(&pass));
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs virtax: use live.sh"]
async fn a_hostile_page_ends_at_the_limits() {
    let virtax = adapter().await;
    let machine = fork(&virtax).await;
    let slow = "<?php while (true) { echo 'x'; ob_flush(); flush(); usleep(50000); }";
    let endless = "<?php while (true) { echo str_repeat('x', 100000); }";
    let files = [
        file("public/slow.php", slow),
        file("public/endless.php", endless),
    ];
    virtax.write(&machine, &files).await.unwrap();

    let limits = Limits {
        time: Duration::from_secs(1),
        bytes: 1 << 20,
    };
    let from = Instant::now();
    let page = virtax.send(&machine, &get("/slow.php"), limits).await;
    assert!(matches!(page, Err(DialError::NoAnswer { .. })), "{page:?}");
    assert!(from.elapsed() < Duration::from_secs(3));

    let page = virtax.send(&machine, &get("/endless.php"), LIMITS).await;
    assert_eq!(page, Err(DialError::TooLarge));

    let from = Instant::now();
    let sleep = words(&["sleep", "60"]);
    let ended = virtax.run(&machine, &sleep, limits).await;
    assert!(matches!(ended, Err(PlatformError::Unknown { .. })));
    assert!(from.elapsed() < Duration::from_secs(3));
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs virtax: use live.sh"]
async fn a_link_does_not_lead_out_of_the_app() {
    let virtax = adapter().await;
    let machine = fork(&virtax).await;
    let run = async |command: &[&str]| {
        let result = virtax.run(&machine, &words(command), LIMITS).await.unwrap();
        assert_eq!(result.exit_code, 0, "{command:?}");
        String::from_utf8(result.output).unwrap()
    };
    virtax.read_all(&machine).await.unwrap();
    run(&["mkdir", "/tmp/out"]).await;
    run(&["touch", "/tmp/out/x.css"]).await;
    for (link, target) in [
        ("public/way", "/tmp/out"),
        ("public/x.css", "/tmp/out/x.css"),
    ] {
        run(&["ln", "-s", target, link]).await;
        let read = virtax.read_all(&machine).await;
        assert!(matches!(read, Err(PlatformError::Refused { .. })), "{link}");
        let path = if link == "public/way" {
            "public/way/x.css"
        } else {
            link
        };
        let through = file(path, "changed");
        let written = virtax.write(&machine, std::slice::from_ref(&through)).await;
        assert!(matches!(written, Err(PlatformError::Refused { .. })));
        let removed = Workspace::remove(&virtax, &machine, &through.path).await;
        assert!(matches!(removed, Err(PlatformError::Refused { .. })));
        run(&["rm", link]).await;
    }
    assert_eq!(run(&["cat", "/tmp/out/x.css"]).await, "");
    virtax.read_all(&machine).await.unwrap();
}

/// Nothing was sent, so the caller may try again.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs virtax: use live.sh"]
async fn an_app_that_does_not_listen_is_not_reached() {
    let mut settings = settings();
    settings.app.port = 81;
    let wrong_port = Virtax::connect(settings).await.unwrap();
    let machine = fork(&adapter().await).await;
    let page = wrong_port.send(&machine, &get("/"), LIMITS).await;
    assert!(
        matches!(page, Err(DialError::NotReached { .. })),
        "{page:?}"
    );
}

/// Two forks of one point begin with one address. Each request goes to the machine that is named.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs virtax: use live.sh"]
async fn the_first_request_goes_to_the_right_fork() {
    let virtax = adapter().await;
    let (first, second) = tokio::join!(fork(&virtax), fork(&virtax));
    for (machine, text) in [(&first, "the first"), (&second, "the second")] {
        let page = [file("public/who.css", text)];
        virtax.write(machine, &page).await.unwrap();
    }
    for (machine, text) in [(&first, "the first"), (&second, "the second")] {
        let page = virtax.send(machine, &get("/who.css"), LIMITS).await;
        assert_eq!(page.unwrap().body, text.as_bytes());
    }
}

/// Sends one request past the adapter, so that it also goes to a machine that is on its way to
/// sleep, and says what became of it.
async fn through_a_tunnel(client: &virtax::Client, machine: &MachineId, path: &str) -> String {
    let request = format!("GET {path} HTTP/1.1\r\nHost: app\r\nConnection: close\r\n\r\n");
    let sent = tokio_stream::once(request.into_bytes()).chain(tokio_stream::pending());
    let to = TunnelTo::Port {
        port: 80,
        address: None,
    };
    let exchange = async {
        let handle = client.machine(machine.as_str());
        let mut answer = handle.tunnel(to, sent).await?;
        let first = answer.next().await.transpose()?;
        Ok(first.is_some_and(|bytes| bytes.starts_with(b"HTTP/1.1 200")))
    };
    match tokio::time::timeout(Duration::from_secs(3), exchange).await {
        Ok(Ok(true)) => "answered".to_owned(),
        Ok(Ok(false)) => "closed".to_owned(),
        Err(_) => "too late".to_owned(),
        Ok(Err(
            error @ (Error::Missing(Missing::NothingListens | Missing::NoSuchMachine { .. })
            | Error::Conflict(Conflict::WrongPhase { .. })),
        )) => format!("{NOT_SENT}: {}", error.reason()),
        Ok(Err(error)) => format!("broken: {}", error.reason()),
    }
}

const NOT_SENT: &str = "not sent";

async fn through_the_adapter(virtax: &Virtax, machine: &MachineId, path: &str) -> String {
    let limits = Limits {
        time: Duration::from_secs(3),
        bytes: 1 << 20,
    };
    match virtax.send(machine, &get(path), limits).await {
        Ok(_) => "answered".to_owned(),
        Err(DialError::NotReached { why }) => format!("{NOT_SENT}: {why}"),
        Err(other) => other.to_string(),
    }
}

fn show(said: &[(String, String)], seen: &BTreeSet<&str>) {
    let mut counts: BTreeMap<(&str, &str), (usize, usize)> = BTreeMap::new();
    for (id, what) in said {
        let way = if id.as_bytes()[0] % 2 == 0 {
            "adapter"
        } else {
            "tunnel"
        };
        let count = counts.entry((way, what)).or_default();
        count.0 += 1;
        count.1 += usize::from(seen.contains(id.as_str()));
    }
    for ((way, what), (all, arrived)) in &counts {
        eprintln!("{way}: {what}: {all} requests, {arrived} of them arrived");
    }
}

/// A machine falls asleep and wakes again and again while requests go to it. The app writes down
/// each one it gets. None of them may be one of which we say that it was not sent: the caller would
/// send it again, and a save would happen twice.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs virtax: use live.sh"]
async fn what_was_not_sent_never_arrives() {
    const SLEEPS: usize = 8;
    let (virtax, direct) = (adapter().await, direct().await);
    let machine = fork(&virtax).await;
    let note =
        "<?php file_put_contents('/tmp/seen', $_GET['id'] . \"\\n\", FILE_APPEND | LOCK_EX);";
    let note = [file("public/note.php", note)];
    virtax.write(&machine, &note).await.unwrap();

    let over = Arc::new(AtomicBool::new(false));
    let senders: Vec<_> = (0..8)
        .map(|sender| {
            let (virtax, direct) = (virtax.clone(), direct.clone());
            let (machine, over) = (machine.clone(), over.clone());
            tokio::spawn(async move {
                let mut said = Vec::new();
                while !over.load(Ordering::Relaxed) {
                    let id = format!("{sender}-{}", said.len());
                    let path = format!("/note.php?id={id}");
                    let what = if sender % 2 == 0 {
                        through_the_adapter(&virtax, &machine, &path).await
                    } else {
                        through_a_tunnel(&direct, &machine, &path).await
                    };
                    said.push((id, what));
                    tokio::time::sleep(Duration::from_millis(2)).await;
                }
                said
            })
        })
        .collect();
    for _ in 0..SLEEPS {
        tokio::time::sleep(Duration::from_millis(300)).await;
        virtax.sleep(&machine).await.unwrap();
        virtax.wake(&machine).await.unwrap();
    }
    over.store(true, Ordering::Relaxed);
    let mut said = Vec::new();
    for sender in senders {
        said.extend(sender.await.unwrap());
    }
    // A request that was on its way when the machine fell asleep is finished by now.
    tokio::time::sleep(Duration::from_secs(2)).await;
    let cat = words(&["cat", "/tmp/seen"]);
    let limits = Limits {
        time: Duration::from_secs(10),
        bytes: 16 << 20,
    };
    let seen = virtax.run(&machine, &cat, limits).await.unwrap();
    assert!(!seen.truncated);
    let seen = String::from_utf8(seen.output).unwrap();
    let seen: BTreeSet<_> = seen.lines().collect();

    show(&said, &seen);
    let not_sent = |what: &str| what.starts_with(NOT_SENT);
    let mut wrong = said.iter();
    let wrong = wrong.find(|(id, what)| not_sent(what) && seen.contains(id.as_str()));
    assert_eq!(wrong, None);
    let refused = said.iter().filter(|(_, what)| not_sent(what)).count();
    assert!(refused > 0, "no request met a machine that slept");
}
