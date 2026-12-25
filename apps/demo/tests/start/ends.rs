//! Whatever ends the demo, and whenever: nothing of it is left, and nothing else is touched.

use crate::browser::Browser;
use crate::docker::{At, StandIn};
use crate::program::{alive, begin, over, run_of, settings};
use demo::cast::TOMA;
use demo::start::Failed;

/// How many calls a whole demo makes, with its cleanup. It has to be more than its containers.
async fn calls_of_a_whole_demo() -> usize {
    let docker = StandIn::default();
    let shared = docker.shared.clone();
    let mut demo = begin(docker, settings(alive()));
    demo.is_ready().await;
    let before = StandIn::on(shared.clone()).calls();
    demo.stops().await.unwrap();
    let calls = StandIn::on(shared).calls();
    // The image, and the four containers.
    assert!(before >= 5, "only {before} calls before it was ready");
    assert!(calls > before, "it removed nothing");
    before
}

#[tokio::test]
async fn ctrl_c_at_any_call_leaves_nothing() {
    for call in 1..=calls_of_a_whole_demo().await {
        let docker = StandIn {
            at: Some(At::Stop(call)),
            ..StandIn::default()
        };
        let shared = docker.shared.clone();
        let mut demo = begin(docker, settings(alive()));
        demo.ends().await.unwrap();
        // It would come late, if the program had not waited for its call.
        for _ in 0..1_000 {
            tokio::task::yield_now().await;
        }
        assert_eq!(StandIn::on(shared).left(), [], "Ctrl-C at call {call}");
    }
}

#[tokio::test]
async fn a_failure_of_docker_at_any_call_leaves_nothing_and_is_told() {
    for call in 1..=calls_of_a_whole_demo().await {
        let docker = StandIn {
            at: Some(At::Fail(call)),
            ..StandIn::default()
        };
        let shared = docker.shared.clone();
        let mut demo = begin(docker, settings(alive()));
        let why = demo.ends_by_itself().await.expect_err("Docker has failed");
        assert!(matches!(why, Failed::Docker { .. }), "{call}: {why:?}");
        assert_eq!(StandIn::on(shared).left(), [], "failure at call {call}");
    }
}

/// `kill -9`: no cleanup runs. The next start does it.
#[tokio::test]
async fn after_a_kill_at_any_call_the_next_start_removes_the_rest() {
    for call in 1..=calls_of_a_whole_demo().await {
        let docker = StandIn {
            at: Some(At::Kill(call)),
            ..StandIn::default()
        };
        let shared = docker.shared.clone();
        let mut demo = begin(docker, settings(over()));
        demo.ends().await.unwrap();
        for _ in 0..1_000 {
            tokio::task::yield_now().await;
        }
        let of_old = |shared: &_| {
            let mut left = StandIn::on(std::sync::Arc::clone(shared)).left();
            left.retain(|thing| thing.run == over());
            left
        };
        // The first call builds the image, which stays. Every other one has made something.
        assert_eq!(of_old(&shared).is_empty(), call == 1, "kill at call {call}");

        let mut next = begin(StandIn::on(shared.clone()), settings(alive()));
        next.is_ready().await;
        assert_eq!(of_old(&shared), [], "kill at call {call}");
        next.stops().await.unwrap();
        assert_eq!(StandIn::on(shared).left(), [], "kill at call {call}");
    }
}

#[tokio::test]
async fn a_demo_that_still_runs_is_left_alone() {
    let docker = StandIn::default();
    // The first process of the computer: it runs, and it is not this one.
    let other = run_of(1);
    let things = docker.add_things_of(other, "of-another-demo");
    assert_eq!(things.len(), 1);
    let shared = docker.shared.clone();
    let mut demo = begin(docker, settings(alive()));
    let public = demo.is_ready().await;
    let page = Browser::sign_in(public, TOMA).await.app_page("/").await;
    assert!(page.contains("Hello, Toma Brin"), "{page}");
    demo.stops().await.unwrap();
    assert_eq!(StandIn::on(shared).left(), things);
}

#[tokio::test]
async fn what_can_not_be_removed_is_named() {
    let docker = StandIn {
        keeps_everything: true,
        ..StandIn::default()
    };
    let shared = docker.shared.clone();
    let mut demo = begin(docker, settings(alive()));
    demo.is_ready().await;
    let why = demo.stops().await.expect_err("something is left");
    let said = why.to_string();
    let Failed::Left { left, after: None } = why else {
        panic!("{said}");
    };
    let really = StandIn::on(shared).left();
    assert_eq!(really.len(), 4, "four containers");
    for thing in really {
        assert!(left.contains(&thing), "{thing:?} is not named");
        assert!(said.contains(&thing.id), "{said}");
    }
}

/// "No network" is only what Docker was told. It counts what is there on this computer.
#[tokio::test]
async fn without_a_wall_there_is_no_demo() {
    let docker = StandIn {
        no_wall: true,
        ..StandIn::default()
    };
    let shared = docker.shared.clone();
    let mut demo = begin(docker, settings(alive()));
    let why = demo.ends_by_itself().await.expect_err("it has to refuse");
    assert!(matches!(why, Failed::NoWall(_)), "{why:?}");
    assert!(why.to_string().contains("eth0"), "{why}");
    assert_eq!(demo.oks(), 2, "{}", demo.says());
    assert!(
        shared.asked.lock().unwrap().is_empty(),
        "a version got a page"
    );
    assert_eq!(StandIn::on(shared).left(), []);
}

#[tokio::test]
async fn with_check_it_ends_by_itself_and_looks_at_what_is_left() {
    let docker = StandIn::default();
    let shared = docker.shared.clone();
    let mut check = settings(alive());
    check.check = true;
    let mut demo = begin(docker, check);
    demo.ends().await.unwrap();
    assert_eq!(demo.oks(), 5, "{}", demo.says());
    let docker = StandIn::on(shared);
    assert!(docker.calls() > 5);
    assert_eq!(docker.left(), []);

    let docker = StandIn {
        keeps_everything: true,
        ..StandIn::default()
    };
    let mut check = settings(alive());
    check.check = true;
    let why = begin(docker, check)
        .ends()
        .await
        .expect_err("it is all still there");
    assert!(matches!(why, Failed::Left { .. }), "{why:?}");
}
