//! The containers of new versions while people use the demo: one dies, Docker is slow, somebody ends it all. How many there
//! are and who goes is in `eight.rs`.

use crate::browser::Browser;
use crate::docker::StandIn;
use crate::program::{PARROT, alive, settings};
use crate::wish::{ELIA, makes, ready, went_on, words};
use demo::LONGEST_WAIT;
use demo::cast::IONA;
use demo::docker::Docker;
use std::time::Duration;
use tokio::io::AsyncReadExt;
use tokio::net::TcpStream;
use tokio::task::yield_now;
use tokio::time::{advance, pause, resume, timeout};
use yours_core::access::Role;

/// Only there so that a fault ends the test.
const LONGEST: Duration = Duration::from_secs(60);

/// Until Docker has been asked for more than so many things.
async fn is_asked(docker: &StandIn, calls: usize) {
    let looks = async {
        while docker.calls() <= calls {
            yield_now().await;
        }
    };
    assert!(timeout(LONGEST, looks).await.is_ok(), "nobody asks Docker");
}

/// It had too little memory, or somebody has removed it. Nothing that people have saved was in it.
#[tokio::test]
async fn a_new_version_that_dies_comes_back_with_the_next_page() {
    let (mut demo, public, shared) = ready(StandIn::default(), settings(alive())).await;
    let docker = StandIn::on(shared);
    let first = docker.left();
    let iona = Browser::sign_in(public, IONA).await;
    makes(&iona, Role::Parent).await;
    let mut hers = docker.left();
    hers.retain(|one| !first.contains(one));
    assert_eq!(hers.len(), 1, "{hers:?}");
    docker.remove(&hers[0]).await.unwrap();
    // Whoever looks in this moment sees that it is gone.
    let page = iona.tried_page("/").await;
    assert!(!page.contains(PARROT), "{page}");
    let page = iona.tried_page("/").await;
    assert!(page.contains(PARROT), "{page}");
    assert_eq!(docker.left().len(), 5, "{:?}", docker.left());
    demo.stops().await.unwrap();
    assert_eq!(docker.left(), []);
}

/// Only whoever needs a new container waits for Docker.
#[tokio::test]
async fn a_slow_docker_stops_nobody_who_has_a_version() {
    let (mut demo, public, shared) = ready(StandIn::default(), settings(alive())).await;
    let docker = StandIn::on(shared.clone());
    let iona = Browser::sign_in(public, IONA).await;
    makes(&iona, Role::Parent).await;
    went_on(&iona.decides("/trial/yes").await);
    let (elia, calls) = (Browser::sign_in(public, ELIA).await, docker.calls());
    let busy = shared.busy.lock().await;
    went_on(&elia.wishes(&words(Role::Pupil)).await);
    is_asked(&docker, calls).await;
    let page = iona.app_page("/").await;
    assert!(page.contains(PARROT), "{page}");
    drop(busy);
    elia.waits_for("/trial/yes").await;
    demo.stops().await.unwrap();
}

/// The wish says that it waits, and only the terminal can say why.
#[tokio::test]
async fn when_a_container_does_not_come_in_time_the_program_says_so() {
    let (mut demo, public, shared) = ready(StandIn::default(), settings(alive())).await;
    let docker = StandIn::on(shared.clone());
    let (iona, calls) = (Browser::sign_in(public, IONA).await, docker.calls());
    let busy = shared.busy.lock().await;
    went_on(&iona.wishes(&words(Role::Parent)).await);
    is_asked(&docker, calls).await;
    // The clock stands still only for this, because the pages come over real sockets.
    pause();
    advance(LONGEST_WAIT).await;
    resume();
    let limit = format!("within {} s", LONGEST_WAIT.as_secs());
    demo.waits_for(&limit).await;
    drop(busy);
    demo.stops().await.unwrap();
    assert_eq!(docker.left(), []);
}

/// Docker finishes what it began, and that can take a while. Until then nobody can begin anything new, also no wish.
#[tokio::test]
async fn after_ctrl_c_the_server_ends_before_docker_does() {
    let docker = StandIn::default();
    let stop = docker.stop.clone();
    let (mut demo, public, shared) = ready(docker, settings(alive())).await;
    let docker = StandIn::on(shared.clone());
    let (iona, calls) = (Browser::sign_in(public, IONA).await, docker.calls());
    let busy = shared.busy.lock().await;
    went_on(&iona.wishes(&words(Role::Parent)).await);
    is_asked(&docker, calls).await;
    // Nobody asks for anything on it, so the server ends it when it ends itself.
    let mut idle = TcpStream::connect(public).await.unwrap();
    stop.notify_one();
    let ends = idle.read_to_end(&mut Vec::new()).await;
    assert_eq!(ends.unwrap_or(0), 0);
    for _ in 0..100 {
        yield_now().await;
    }
    let after = TcpStream::connect(public).await;
    assert!(after.is_err(), "it still takes visitors");
    drop(busy);
    demo.ends().await.unwrap();
    assert_eq!(docker.left(), []);
}
