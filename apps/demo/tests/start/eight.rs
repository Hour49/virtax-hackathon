//! At most eight containers for new files (spec 09, "Containers for new versions"). The recordings of the other tests have
//! one block, so six wishes would need six containers and no ninth. These have several: a wish with `n` blocks is also
//! tested without each of them, which makes `n + 1` sets of files.

use crate::browser::Browser;
use crate::docker::{At, Event, Shared, StandIn};
use crate::program::{Demo, PARROT, alive, settings};
use crate::wish::{CAI, ELIA, makes, ready, went_on, words};
use demo::cast::{IONA, LOOKS};
use demo::docker::NewContainer;
use demo::recorded::FAMILY;
use demo::start::Settings;
use demo::{LONGEST_WAIT, MOST_NEW};
use std::collections::BTreeSet;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::Notify;
use tokio::time::{advance, pause, resume, timeout};
use yours_core::access::Role;

/// What somebody reads whose wish has to wait. It says nothing about the wish or its check.
const NOT_NOW: &str = "We can't go on with your wish right now. It is kept.";

/// Every recorded change has this many blocks. Each is a new file with the family of its wish in it, so no two wishes share
/// a container. Only the first one has what the check looks for.
fn with_blocks(blocks: usize) -> Settings {
    let mut settings = settings(alive());
    for wish in &mut settings.recorded {
        wish.code = "CHANGE 1\n".to_owned();
        for block in 1..=blocks {
            let section = match block {
                1 => format!("<h2>Parrot</h2><p>{PARROT}</p>"),
                _ => format!("<h2>Feather {block}</h2>"),
            };
            wish.code += &format!(
                "NEW pages/wish-{block}.php\nCONTENT\n<section>{section}<p>of {FAMILY}</p></section>\nEND\n"
            );
        }
        wish.code += "DONE";
    }
    settings
}

/// What Docker did for new files. The first four containers are not in it, unless one of them was removed.
struct New {
    started: Vec<NewContainer>,
    /// By name, the first one first.
    removed: Vec<String>,
    /// So many were there at the same time.
    most: usize,
}

impl New {
    fn of(shared: &Shared) -> Self {
        let mut new = Self {
            started: vec![],
            removed: vec![],
            most: 0,
        };
        let mut there = BTreeSet::new();
        for event in shared.history.lock().unwrap().iter() {
            match event {
                Event::Started(one) => {
                    there.insert(one.name.clone());
                    new.started.push(one.clone());
                }
                Event::Removed(name) => {
                    there.remove(name);
                    new.removed.push(name.clone());
                }
                Event::Asked { .. } => {}
            }
            new.most = new.most.max(there.len());
        }
        new.most -= 4;
        new.started.drain(..4);
        new
    }

    fn names(&self) -> Vec<&str> {
        self.started.iter().map(|one| one.name.as_str()).collect()
    }
}

/// How often somebody has asked for this page, from any container.
fn asked(shared: &Shared, page: &str) -> usize {
    let history = shared.history.lock().unwrap();
    let asked = |event: &&Event| matches!(event, Event::Asked { path, .. } if path == page);
    history.iter().filter(asked).count()
}

/// Until this is so. The time is only there so that a fault ends the test.
async fn until(what: &str, is_so: impl Fn() -> bool) {
    let looks = async {
        while !is_so() {
            tokio::task::yield_now().await;
        }
    };
    let found = timeout(Duration::from_secs(60), looks).await;
    assert!(found.is_ok(), "never: {what}");
}

/// Looks at the page of their wish so often that whatever can go on without waiting has gone on.
async fn looks(browser: &Browser) -> String {
    let mut page = String::new();
    for _ in 0..50 {
        page = browser.manage("/").await;
    }
    page
}

/// So much later. The clock stands still only for this, because the pages come over real sockets.
async fn later(time: Duration) {
    pause();
    advance(time).await;
    resume();
}

async fn ends(mut demo: Demo, shared: Arc<Shared>) {
    demo.stops().await.unwrap();
    assert_eq!(StandIn::on(shared).left(), []);
}

/// Iona's wish has eight blocks, so it alone needs nine containers.
async fn needs_nine(docker: StandIn) -> (Demo, SocketAddr, Arc<Shared>, Browser) {
    let (demo, public, shared) = ready(docker, with_blocks(8)).await;
    let iona = Browser::sign_in(public, IONA).await;
    makes(&iona, Role::Parent).await;
    (demo, public, shared, iona)
}

#[tokio::test]
async fn there_are_never_more_than_eight_containers_for_new_files() {
    let (demo, _, shared, _) = needs_nine(StandIn::default()).await;
    let new = New::of(&shared);
    assert!(new.started.len() > MOST_NEW, "{:?}", new.names());
    // Also while the ninth was made. And fewer than eight would be made again and again.
    assert_eq!(new.most, MOST_NEW, "{:?}", new.names());
    ends(demo, shared).await;
}

/// Nobody has asked them for a page since the start, so by their age they would go first.
#[tokio::test]
async fn the_first_four_always_stay() {
    let (demo, public, shared) = ready(StandIn::default(), with_blocks(8)).await;
    let first = StandIn::on(shared.clone()).left();
    let iona = Browser::sign_in(public, IONA).await;
    makes(&iona, Role::Parent).await;
    let new = New::of(&shared);
    assert!(!new.removed.is_empty(), "nobody had to go");
    for one in &first {
        assert!(!new.removed.contains(&one.id), "{:?}", new.removed);
    }
    for looks in LOOKS {
        let browser = Browser::sign_in(public, looks.person).await;
        let page = browser.app_page(looks.path).await;
        assert!(page.contains(looks.sees), "{}: {page}", looks.person);
    }
    ends(demo, shared).await;
}

/// The whole change was the first that was tested, so it went when the last of the nine came. For her trial it has to come
/// back, and then the first one without a block goes.
#[tokio::test]
async fn whoever_needs_a_container_that_is_gone_gets_it_again() {
    let (demo, _, shared, iona) = needs_nine(StandIn::default()).await;
    let page = iona.tried_page("/").await;
    assert!(page.contains(PARROT), "{page}");
    assert!(page.contains("Hello, Iona Mără"), "{page}");
    let new = New::of(&shared);
    let names = new.names();
    assert_eq!(names.len(), MOST_NEW + 2, "{names:?}");
    assert_eq!(new.removed, names[..2], "{names:?}");
    assert_eq!(new.started[MOST_NEW + 1].files, new.started[0].files);
    assert_eq!(new.most, MOST_NEW);
    ends(demo, shared).await;
}

/// Five containers for Iona's wish and five for Elia's. Iona's whole version is the first that was made, and she looks at it
/// after all the others of hers.
#[tokio::test]
async fn the_one_that_nobody_has_asked_for_the_longest_goes_and_not_the_first_made() {
    let (demo, public, shared) = ready(StandIn::default(), with_blocks(4)).await;
    let iona = Browser::sign_in(public, IONA).await;
    makes(&iona, Role::Parent).await;
    let page = iona.tried_page("/").await;
    assert!(page.contains(PARROT), "{page}");
    makes(&Browser::sign_in(public, ELIA).await, Role::Pupil).await;
    let new = New::of(&shared);
    let names = new.names();
    assert_eq!(names.len(), 10, "{names:?}");
    assert_eq!(new.removed, names[1..=2], "{names:?}");
    // So hers is still there.
    let page = iona.tried_page("/").await;
    assert!(page.contains(PARROT), "{page}");
    assert_eq!(New::of(&shared).started.len(), 10);
    ends(demo, shared).await;
}

/// Iona's page is open while Elia's and Cai's wishes need ten more containers. In the end hers is the one that nobody has
/// asked for the longest.
#[tokio::test]
async fn a_container_with_an_open_page_never_goes() {
    let (demo, public, shared) = ready(StandIn::default(), with_blocks(4)).await;
    let iona = Browser::sign_in(public, IONA).await;
    let elia = Browser::sign_in(public, ELIA).await;
    let cai = Browser::sign_in(public, CAI).await;
    makes(&iona, Role::Parent).await;
    let others = async {
        until("her page is open", || asked(&shared, "/slow") == 1).await;
        makes(&elia, Role::Pupil).await;
        elia.tried_page("/").await;
        makes(&cai, Role::Parent).await;
        let new = New::of(&shared);
        shared.slow.notify_one();
        new
    };
    let (page, new) = tokio::join!(iona.tried_page("/slow"), others);
    assert!(page.contains("Hello, Iona Mără"), "it broke off: {page}");
    let names = new.names();
    assert_eq!(names.len(), 15, "{names:?}");
    // Iona's four without a block. Then it would be her whole version, so three of Elia's without a block go. Elia has
    // just looked at her whole one, `names[5]`.
    let gone = [&names[1..=4], &names[6..=8]].concat();
    assert_eq!(new.removed, gone, "{names:?}");
    assert_eq!(new.most, MOST_NEW);
    ends(demo, shared).await;
}

/// With two places, because six wishes can't open eight pages. Elia and `pupil-4` have a page open, and the wish of
/// `pupil-5` needs a third container. Then Elia asks for one more page of her version. A hostile version could do that for
/// ever, so hers comes after the one who waits.
#[tokio::test]
async fn if_all_have_a_page_open_the_next_waits_and_comes_before_newer_pages() {
    let settings = Settings {
        most_new: 2,
        ..with_blocks(1)
    };
    let (demo, public, shared) = ready(StandIn::default(), settings).await;
    let elia = Browser::sign_in(public, ELIA).await;
    let fourth = Browser::sign_in(public, "pupil-4").await;
    let fifth = Browser::sign_in(public, "pupil-5").await;
    makes(&elia, Role::Pupil).await;
    makes(&fourth, Role::Pupil).await;
    let (elias, waits) = (Notify::new(), Notify::new());
    let newer = async {
        waits.notified().await;
        elia.tried_page("/").await
    };
    let fourths = async {
        elias.notified().await;
        fourth.tried_page("/slow").await
    };
    let wish = async {
        until("Elia's page is open", || asked(&shared, "/slow") == 1).await;
        elias.notify_one();
        until("both pages are open", || asked(&shared, "/slow") == 2).await;
        went_on(&fifth.wishes(&words(Role::Pupil)).await);
        looks(&fifth).await;
        waits.notify_one();
        let page = looks(&fifth).await;
        assert!(!page.contains("/trial/yes"), "{page}");
        let new = New::of(&shared);
        assert_eq!(new.names().len(), 2, "it had to wait: {:?}", new.names());
        assert_eq!(new.removed, [""; 0], "with an open page");
        let before = shared.history.lock().unwrap().len();
        // The page that has waited the longest is Elia's.
        shared.slow.notify_one();
        fifth.waits_for("/trial/yes").await;
        shared.slow.notify_one();
        before
    };
    let slow = elia.tried_page("/slow");
    let (slow, newer, fourths, before) = tokio::join!(slow, newer, fourths, wish);
    for page in [&slow, &fourths] {
        assert!(page.contains("<h1>Hello, "), "it broke off: {page}");
    }
    assert!(newer.contains(PARROT), "{newer}");
    let new = New::of(&shared);
    assert_eq!(new.most, 2, "{:?}", new.names());
    let (elias, fifths) = (&new.started[0], &new.started[2]);
    assert_ne!(elias.files, fifths.files);
    let history = shared.history.lock().unwrap().clone();
    let since = history[before..].iter().filter(|event| match event {
        // From here on, only what happens in Elia's first container and the one for the wish.
        Event::Started(one) => one.name == fifths.name,
        Event::Removed(name) => *name == elias.name,
        Event::Asked { name, .. } => *name == elias.name,
    });
    let since: Vec<_> = since.cloned().collect();
    let gone = Event::Removed(elias.name.clone());
    assert_eq!(since[..2], [gone, Event::Started(fifths.clone())]);
    ends(demo, shared).await;
}

/// A page ends by itself after 30 seconds, so this happens when Docker hangs, or when many wait. Here Docker starts nothing.
#[tokio::test]
async fn the_wait_has_a_limit_and_is_no_result_of_the_check() {
    let (demo, public, shared) = ready(StandIn::default(), with_blocks(1)).await;
    let docker = StandIn::on(shared.clone());
    let calls = docker.calls();
    let iona = Browser::sign_in(public, IONA).await;
    let busy = shared.busy.lock().await;
    went_on(&iona.wishes(&words(Role::Parent)).await);
    until("Docker is asked", || docker.calls() > calls).await;
    // Nobody has begun more than some seconds ago, also on a busy computer.
    let some = Duration::from_secs(15);
    later(LONGEST_WAIT - some).await;
    let page = looks(&iona).await;
    assert!(!page.contains(NOT_NOW), "too early: {page}");
    later(some).await;
    let page = says(&iona, NOT_NOW).await;
    // Neither passed nor failed: nothing to try, and no form for another wish.
    assert!(!page.contains("/trial/yes"), "{page}");
    assert!(!page.contains("action=\"/wish\""), "{page}");
    drop(busy);
    // It is tried again by itself, with the same answer. A failed check would have used that up, and there is no other.
    later(some).await;
    iona.waits_for("/trial/yes").await;
    let page = iona.tried_page("/").await;
    assert!(page.contains(PARROT), "{page}");
    ends(demo, shared).await;
}

/// The router waits so long for a page, and a visit of a check too. Later than that, the wish would hear that its app took too
/// long, and that is a failed check. So the two times can't drift apart.
#[test]
fn whoever_waits_for_a_container_hears_it_from_us_and_not_from_the_router() {
    // For a container that is free at the last moment and still has to start. (guess)
    const TO_START: Duration = Duration::from_secs(5);
    let router = control::router::Settings::new("http", "localhost");
    let (ours, its) = (LONGEST_WAIT + TO_START, router.answer_time);
    assert!(
        ours < its,
        "{ours:?} with the start, and the router waits {its:?}"
    );
}

/// Until the page of their wish says this.
async fn says(browser: &Browser, text: &str) -> String {
    let mut page = String::new();
    let looks = async {
        while !page.contains(text) {
            page = browser.manage("/").await;
        }
    };
    let found = timeout(Duration::from_secs(60), looks).await;
    assert!(found.is_ok(), "no {text:?} in {page}");
    page
}

/// The number of the call to Docker that removes the first one, to make room for the ninth.
async fn first_removal() -> usize {
    let (demo, _, shared) = ready(StandIn::default(), with_blocks(8)).await;
    let before = StandIn::on(shared.clone()).calls();
    ends(demo, shared).await;
    before + MOST_NEW + 1
}

/// Docker still has it then, so a ninth would be one too many.
#[tokio::test]
async fn if_the_oldest_can_not_be_removed_there_is_no_ninth() {
    let docker = StandIn {
        at: Some(At::Fail(first_removal().await)),
        ..StandIn::default()
    };
    let (mut demo, _, shared, iona) = needs_nine(docker).await;
    demo.waits_for("a planned failure").await;
    let page = iona.tried_page("/").await;
    assert!(page.contains(PARROT), "{page}");
    let new = New::of(&shared);
    assert_eq!(new.most, MOST_NEW, "{:?}", new.names());
    ends(demo, shared).await;
}

/// Docker finishes what it began, so the demo has to wait for the ninth before it removes everything.
#[tokio::test]
async fn ctrl_c_while_the_ninth_is_made_leaves_nothing() {
    let (mut demo, public, shared) = ready(StandIn::default(), with_blocks(8)).await;
    let docker = StandIn::on(shared.clone());
    let removal = docker.calls() + MOST_NEW + 1;
    // It loses its server in the middle.
    let mut wish = tokio::spawn(async move {
        let iona = Browser::sign_in(public, IONA).await;
        makes(&iona, Role::Parent).await;
    });
    let ninth = async {
        until("the oldest is gone", || {
            !New::of(&shared).removed.is_empty()
        })
        .await;
        let busy = shared.busy.lock().await;
        until("the ninth is begun", || docker.calls() > removal).await;
        busy
    };
    let busy = tokio::select! {
        busy = ninth => busy,
        ended = &mut wish => panic!("the wish came to its end: {ended:?}"),
    };
    let docker_is_slow = async {
        // Long enough for a demo that doesn't wait: it ends its server and removes all that it sees.
        later(Duration::from_secs(10)).await;
        for _ in 0..20_000 {
            tokio::task::yield_now().await;
        }
        drop(busy);
    };
    let (ended, ()) = tokio::join!(demo.stops(), docker_is_slow);
    ended.unwrap();
    wish.abort();
    for _ in 0..1_000 {
        tokio::task::yield_now().await;
    }
    let new = New::of(&shared);
    assert_eq!(new.started.len(), MOST_NEW + 1, "{:?}", new.names());
    assert_eq!(docker.left(), []);
}

/// What the tests above count with. It needs nothing of the demo, so it holds before the containers come and go.
#[tokio::test]
async fn the_stand_in_keeps_what_happened_in_order() {
    use demo::docker::{Docker, Image, Thing};
    let docker = StandIn::default();
    let shared = docker.shared.clone();
    let new = |name: &str| NewContainer {
        run: alive(),
        name: name.to_owned(),
        image: Image("app".to_owned()),
        files: vec![],
    };
    for name in ["1", "2", "3", "4", "a", "b"] {
        docker.start(&new(name)).await.unwrap();
    }
    // As the real one: a name is there once.
    assert!(docker.start(&new("a")).await.is_err());
    let thing = |name: &str| Thing {
        id: name.to_owned(),
        run: alive(),
    };
    docker.remove(&thing("a")).await.unwrap();
    assert!(docker.remove(&thing("a")).await.is_err());
    docker.start(&new("c")).await.unwrap();
    let seen = New::of(&shared);
    assert_eq!(seen.names(), ["a", "b", "c"]);
    assert_eq!(seen.removed, ["a"]);
    assert_eq!(seen.most, 2);
    docker.start(&new("d")).await.unwrap();
    assert_eq!(New::of(&shared).most, 3);
}
