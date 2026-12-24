//! The demo from start to end: our whole server and real sockets, with a stand-in for Docker.
//! `tests/live.rs` does the same with real containers.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

mod app;
mod browser;
mod docker;
mod ends;
mod program;

use app::Who;
use browser::{Browser, get};
use demo::cast::{ANA, DORIAN, LOOKS, MIRA, SAYS, TOMA};
use demo::docker::DockerError;
use demo::start::{Failed, LEAST_MEMORY, Settings};
use docker::{StandIn, Trick};
use program::{alive, begin, settings};
use tokio::net::TcpListener;

#[tokio::test]
async fn three_people_open_one_address_and_see_three_apps() {
    let mut demo = begin(StandIn::default(), settings(alive()));
    let public = demo.is_ready().await;
    for person in [ANA, MIRA, TOMA] {
        let browser = Browser::sign_in(public, person).await;
        for looks in LOOKS {
            let page = browser.app_page(looks.path).await;
            assert!(page.starts_with("HTTP/1.1 200"), "{person}: {page}");
            // Each of the three texts is there for one of them only.
            let is_theirs = looks.person == person;
            assert_eq!(page.contains(looks.sees), is_theirs, "{person}: {page}");
        }
    }
    demo.stops().await.unwrap();
}

#[tokio::test]
async fn our_pages_say_that_containers_stand_in_and_the_app_does_not() {
    let mut demo = begin(StandIn::default(), settings(alive()));
    let public = demo.is_ready().await;
    let browser = Browser::sign_in(public, MIRA).await;
    for label in ["app", "try", "manage"] {
        let page = browser.our_page(label).await;
        assert_eq!(page.matches(SAYS).count(), 1, "{label}: {page}");
    }
    // `try` sends a stranger to `app`.
    for label in ["app", "manage"] {
        let page = get(public, &browser.host(label), "/", "").await;
        assert_eq!(page.matches(SAYS).count(), 1, "{label}, a stranger: {page}");
    }
    let page = browser.app_page("/").await;
    assert!(page.contains("Missed deadlines"), "{page}");
    assert!(!page.contains(SAYS), "{page}");
    demo.stops().await.unwrap();
}

#[tokio::test]
async fn it_says_what_to_open_after_every_check() {
    let mut demo = begin(StandIn::default(), settings(alive()));
    let public = demo.is_ready().await;
    let said = demo.says();
    assert!(
        said.starts_with("Wishtree: demo without virtax\n"),
        "{said}"
    );
    let lines = [
        "Containers stand in for virtax's machines".to_owned(),
        format!(" port {} is free", public.port()),
        "  ok  the school app is built".to_owned(),
        "  ok  Ana and Mira have their versions, Toma has the normal app".to_owned(),
        "  ok  the same address gives three different pages".to_owned(),
        "  ok  the hostile version got nothing of Ana's".to_owned(),
        "choose Ana Mără".to_owned(),
        "choose Mira Lumen".to_owned(),
        "choose Toma Brin".to_owned(),
    ];
    let mut rest = said.as_str();
    for line in &lines {
        let found = rest.split_once(line.as_str());
        rest = found
            .unwrap_or_else(|| panic!("no {line:?} in its place in {said}"))
            .1;
    }
    assert_eq!(demo.oks(), 5);
    demo.stops().await.unwrap();
}

/// The good pass of a page that is open right now is worth nothing at another address, and nothing on the
/// line of another version.
#[tokio::test]
async fn the_line_says_who_asks_and_nothing_else_counts() {
    let docker = StandIn::default();
    let shared = docker.shared.clone();
    let mut demo = begin(docker, settings(alive()));
    let public = demo.is_ready().await;
    let browser = Browser::sign_in(public, ANA).await;
    shared.asked.lock().unwrap().clear();
    browser.app_page("/").await;
    let asked = shared.asked.lock().unwrap().clone();
    for who in [Who::Itself, Who::Stranger, Who::OnAnotherLine] {
        let answers: Vec<_> = asked.iter().filter(|one| one.who == who).collect();
        assert!(!answers.is_empty(), "{who:?} never asked");
        for answer in answers {
            assert_eq!(answer.status == Some(200), who == Who::Itself, "{answer:?}");
        }
    }
    demo.stops().await.unwrap();
}

#[tokio::test]
async fn a_slow_page_of_one_version_holds_nobody_else() {
    let docker = StandIn::default();
    let shared = docker.shared.clone();
    let mut demo = begin(docker, settings(alive()));
    let public = demo.is_ready().await;
    let (ana, toma) = tokio::join!(
        Browser::sign_in(public, ANA),
        Browser::sign_in(public, TOMA)
    );
    let frame = ana.opens().await;
    shared.asked.lock().unwrap().clear();
    let slow = ana.in_frame(&frame, "/slow");
    let others = async {
        // Ana's page is on its way when her app has asked for its data.
        while !{
            shared
                .asked
                .lock()
                .unwrap()
                .iter()
                .any(|one| one.who == Who::Itself)
        } {
            tokio::task::yield_now().await;
        }
        let page = toma.app_page("/").await;
        shared.slow.notify_one();
        page
    };
    let (hers, his) = tokio::join!(slow, others);
    assert!(his.contains("Hello, Toma Brin"), "{his}");
    assert!(hers.contains("Hello, Ana Mără"), "{hers}");
    demo.stops().await.unwrap();
}

/// The hostile version belongs to somebody, so that people can look at it. It is nobody else's.
#[tokio::test]
async fn only_dorian_has_the_hostile_version() {
    let mut demo = begin(StandIn::default(), settings(alive()));
    let public = demo.is_ready().await;
    for person in [ANA, MIRA, TOMA, DORIAN] {
        let browser = Browser::sign_in(public, person).await;
        let page = browser.app_page("/hostile?do=ask&path=/v1/me").await;
        assert_eq!(
            page.contains("<pre id=\"got\">200 "),
            person == DORIAN,
            "{page}"
        );
    }
    demo.stops().await.unwrap();
}

/// Before the first thing is made, and with no "ok" for what was not looked at.
async fn refuses(docker: StandIn, change: impl FnOnce(&mut Settings)) -> Failed {
    let shared = docker.shared.clone();
    let mut settings = settings(alive());
    change(&mut settings);
    let mut demo = begin(docker, settings);
    let ended = demo.ends_by_itself().await;
    assert_eq!(StandIn::on(shared).calls(), 0, "it called Docker before");
    assert_eq!(demo.oks(), 0, "{}", demo.says());
    ended.expect_err("it has to refuse")
}

#[tokio::test]
async fn it_looks_at_the_computer_before_it_makes_anything() {
    let why = refuses(StandIn::default(), |settings| settings.system = "macos").await;
    assert!(matches!(why, Failed::NotLinux("macos")), "{why:?}");

    let no_answer = "no such file: /var/run/docker.sock".to_owned();
    let docker = StandIn {
        no_version: Some(DockerError::NoAnswer {
            why: no_answer.clone(),
        }),
        ..StandIn::default()
    };
    let why = refuses(docker, |_| ()).await;
    assert!(
        matches!(&why, Failed::NoDocker(why) if *why == no_answer),
        "{why:?}"
    );

    let docker = StandIn {
        no_version: Some(DockerError::Desktop),
        ..StandIn::default()
    };
    let why = refuses(docker, |_| ()).await;
    assert!(matches!(why, Failed::DockerElsewhere), "{why:?}");

    let taken = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = taken.local_addr().unwrap().port();
    let why = refuses(StandIn::default(), |settings| settings.port = port).await;
    assert!(
        matches!(why, Failed::PortTaken(taken) if taken == port),
        "{why:?}"
    );

    let little = LEAST_MEMORY - 1;
    let why = refuses(StandIn::default(), |settings| {
        settings.free_memory = Some(little)
    })
    .await;
    assert!(
        matches!(why, Failed::LittleMemory(free) if free == little),
        "{why:?}"
    );

    let why = refuses(StandIn::default(), |settings| settings.free_memory = None).await;
    assert!(matches!(why, Failed::NotKnown(_)), "{why:?}");
}

/// The checks of the start would be worth nothing if they passed whatever the containers do.
async fn finds(trick: Trick, oks_before: usize) -> Failed {
    let docker = StandIn {
        trick: Some(trick),
        ..StandIn::default()
    };
    let shared = docker.shared.clone();
    let mut demo = begin(docker, settings(alive()));
    let why = demo
        .ends_by_itself()
        .await
        .expect_err("a check has to fail");
    assert_eq!(demo.oks(), oks_before, "{trick:?}: {}", demo.says());
    assert_eq!(StandIn::on(shared).left(), [], "{trick:?}");
    why
}

#[tokio::test]
async fn a_check_fails_when_a_page_is_not_the_persons_own() {
    let why = finds(Trick::LosesTheFiles, 3).await;
    assert!(
        matches!(why, Failed::WrongPage { person: ANA, .. }),
        "{why:?}"
    );
    let why = finds(Trick::ShowsAllMiras, 3).await;
    assert!(
        matches!(why, Failed::WrongPage { person: TOMA, .. }),
        "{why:?}"
    );
}

#[tokio::test]
async fn a_check_fails_when_the_hostile_version_gets_something_or_never_asked() {
    for trick in [Trick::MixesTheLists, Trick::NeedsNoPass] {
        let why = finds(trick, 4).await;
        assert!(
            matches!(why, Failed::HostileGotSomething),
            "{trick:?}: {why:?}"
        );
    }
    for trick in [Trick::AsksNobody, Trick::IsRefusedAll] {
        let why = finds(trick, 4).await;
        assert!(
            matches!(why, Failed::HostileDidNotAsk(_)),
            "{trick:?}: {why:?}"
        );
    }
}
