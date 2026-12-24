//! Files, commands and pages in real machines with the class app.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

mod common;

use common::{adapter, machine, operation, point, settings, tag};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::OnceCell;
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
