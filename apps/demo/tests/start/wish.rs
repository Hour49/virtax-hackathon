//! Somebody makes a wish, on the stand-in for Docker. Our server, the builder and the check runner are the real
//! ones. The pages of `manage` are known by their addresses and forms, and not by their sentences. Only what somebody
//! reads who has to wait is a sentence of theirs.

use crate::app::Who;
use crate::browser::Browser;
use crate::docker::{At, Shared, StandIn};
use crate::program::{Demo, PARROT, alive, begin, on_top, owner_check, recorded, settings};
use control::manage::wishes::work::Wishing;
use demo::cast::{ANA, DORIAN, IONA, LOOKS, MIRA, TOMA};
use demo::docker::Thing;
use demo::owner_checks::owner_checks;
use demo::recorded::{FAMILY, NO_ROOM, NOT_THE_NORMAL_APP, OTHER_WORDS};
use demo::start::Settings;
use std::collections::BTreeSet;
use std::net::SocketAddr;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;
use tokio::time::{self, timeout};
use yours_core::access::Role;

pub const ELIA: &str = "pupil-3";
pub const CAI: &str = "parent-2";

/// The words that this role can send.
pub fn words(role: Role) -> String {
    let wishes = recorded();
    let wish = wishes.iter().find(|wish| wish.role == role);
    wish.unwrap().words.clone()
}

/// A demo that is ready, and what its Docker has seen.
pub async fn ready(docker: StandIn, settings: Settings) -> (Demo, SocketAddr, Arc<Shared>) {
    let shared = docker.shared.clone();
    let mut demo = begin(docker, settings);
    let public = demo.is_ready().await;
    (demo, public, shared)
}

pub fn went_on(answer: &str) {
    assert!(answer.starts_with("HTTP/1.1 303"), "{answer}");
}

/// Sends a wish that can be played, and waits until it can be tried.
pub async fn makes(browser: &Browser, role: Role) {
    went_on(&browser.wishes(&words(role)).await);
    browser.waits_for("/trial/yes").await;
}

#[tokio::test]
async fn a_wish_is_made_tried_and_kept_and_nobody_else_gets_it() {
    let (mut demo, public, shared) = ready(StandIn::default(), settings(alive())).await;
    let iona = Browser::sign_in(public, IONA).await;
    let page = iona.app_page("/").await;
    assert!(page.contains("Hello, Iona Mără"), "{page}");
    assert!(!page.contains(PARROT), "{page}");
    shared.asked.lock().unwrap().clear();

    // As a browser sends them, with something around them that nobody sees.
    let typed = format!(" {}\r\n", words(Role::Parent));
    went_on(&iona.wishes(&typed).await);
    iona.waits_for("/trial/yes").await;
    let page = iona.app_page("/").await;
    assert!(!page.contains(PARROT), "before her yes: {page}");
    let page = iona.tried_page("/").await;
    assert!(page.contains(PARROT), "{page}");
    assert!(page.contains("Hello, Iona Mără"), "{page}");

    went_on(&iona.decides("/trial/yes").await);
    let page = iona.app_page("/").await;
    assert!(page.contains(PARROT), "{page}");
    for looks in LOOKS {
        let browser = Browser::sign_in(public, looks.person).await;
        let page = browser.app_page(looks.path).await;
        assert!(page.contains(looks.sees), "{}: {page}", looks.person);
        assert!(!page.contains(PARROT), "{}: {page}", looks.person);
    }

    // The new container has a line of its own, and so has each test of the wish.
    let asked = shared.asked.lock().unwrap().clone();
    for who in [Who::Itself, Who::OnAnotherLine] {
        let answers: Vec<_> = asked.iter().filter(|one| one.who == who).collect();
        assert!(!answers.is_empty(), "{who:?} never asked");
        for answer in answers {
            assert_eq!(answer.status == Some(200), who == Who::Itself, "{answer:?}");
        }
    }
    demo.stops().await.unwrap();
    assert_eq!(StandIn::on(shared).left(), []);
}

/// Stands above everything about it, also if nobody could run the checks.
pub const WARNING: &str = "At the next update";

/// Without them, or with those of another release, the first page would say that we couldn't find out.
#[tokio::test]
async fn the_owners_checks_run_on_a_wish_and_say_nothing_if_they_pass() {
    let (mut demo, public, _) = ready(StandIn::default(), settings(alive())).await;
    let iona = Browser::sign_in(public, IONA).await;
    makes(&iona, Role::Parent).await;
    for path in ["/", "/trial/yes"] {
        let page = iona.manage(path).await;
        assert!(!page.contains(WARNING), "{path}: {page}");
    }
    demo.stops().await.unwrap();
}

/// The first of the real checks looks for a message that has other words in the demo's own school. So this step passes only
/// if the check and the test worlds of the demo mean the same school. `demo/test` plays all three with the real app.
#[tokio::test]
async fn a_real_check_finds_the_message_of_the_school_in_a_test_world() {
    let mut check = serde_json::to_value(&owner_checks().unwrap()[0]).unwrap();
    let scene = &mut check["scenes"][0];
    let steps = scene["steps"].as_array().unwrap().clone();
    let opens = steps.iter().position(|step| step["open"] == "/messages");
    let opens = opens.expect("it opens the messages");
    let looks = &steps[opens..=opens + 1];
    assert_eq!(looks[1]["expect_text"]["target"]["data_id"], "message-1");
    scene["steps"] = looks.into();
    check["scenes"] = [scene.clone()].as_slice().into();
    let mut settings = settings(alive());
    settings.owner_checks = vec![serde_json::from_value(check).unwrap()];
    let (mut demo, public, _) = ready(StandIn::default(), settings).await;
    let iona = Browser::sign_in(public, IONA).await;
    makes(&iona, Role::Parent).await;
    let page = iona.manage("/").await;
    assert!(!page.contains(WARNING), "{page}");
    demo.stops().await.unwrap();
}

#[tokio::test]
async fn whoever_made_a_wish_that_fails_one_of_them_reads_it_before_the_yes() {
    let mut settings = settings(alive());
    let absent = format!(r#"{{"expect_absent":{{"target":{{"page":true}},"text":"{PARROT}"}}}}"#);
    settings.owner_checks.push(owner_check(&absent));
    let (mut demo, public, _) = ready(StandIn::default(), settings).await;
    let iona = Browser::sign_in(public, IONA).await;
    makes(&iona, Role::Parent).await;
    for path in ["/", "/trial/yes"] {
        let page = iona.manage(path).await;
        assert!(page.contains(WARNING), "{path}: {page}");
        let finds = format!("As a teacher, it finds \"{PARROT}\"");
        assert!(page.contains(&finds), "{path}: {page}");
    }
    demo.stops().await.unwrap();
}

#[tokio::test]
async fn after_a_no_the_app_is_as_it_was() {
    let (mut demo, public, _) = ready(StandIn::default(), settings(alive())).await;
    let iona = Browser::sign_in(public, IONA).await;
    makes(&iona, Role::Parent).await;
    went_on(&iona.decides("/trial/no").await);
    let page = iona.app_page("/").await;
    assert!(page.contains("Hello, Iona Mără"), "{page}");
    assert!(!page.contains(PARROT), "{page}");
    // The form is there again.
    iona.waits_for("/wish").await;
    demo.stops().await.unwrap();
}

/// What the data service takes from a version has the family of that version in it.
#[tokio::test]
async fn a_recording_gets_the_family_of_the_wish() {
    let (mut demo, public, _) = ready(StandIn::default(), settings(alive())).await;
    let elia = Browser::sign_in(public, ELIA).await;
    makes(&elia, Role::Pupil).await;
    let page = elia.tried_page("/").await;
    let family = crate::browser::between(&page, "kept under ", "<");
    assert_eq!(family.len(), 32, "{page}");
    assert_ne!(family, FAMILY);
    demo.stops().await.unwrap();
}

/// The check has to say no, also here. Then nobody asks for ever.
#[tokio::test]
async fn a_recording_that_fails_its_test_is_not_shown_as_ready() {
    let mut settings = settings(alive());
    for wish in &mut settings.recorded {
        wish.code = wish.code.replace(PARROT, "Only a cage.");
    }
    let (mut demo, public, _) = ready(StandIn::default(), settings).await;
    let iona = Browser::sign_in(public, IONA).await;
    went_on(&iona.wishes(&words(Role::Parent)).await);
    let page = iona.waits_for("/wish").await;
    assert!(!page.contains("/trial/yes"), "{page}");
    let page = iona.app_page("/").await;
    assert!(!page.contains("Only a cage."), "{page}");
    demo.stops().await.unwrap();
}

#[tokio::test]
async fn the_form_says_what_can_be_made_before_somebody_types() {
    let (mut demo, public, _) = ready(StandIn::default(), settings(alive())).await;
    // Iona has never made a wish, and Mira has one. The form is another one then.
    for person in [IONA, MIRA] {
        let page = Browser::sign_in(public, person).await.manage("/").await;
        assert!(page.contains("There is no AI in this demo"), "{page}");
        assert!(page.contains("24 and 28 December 2026"), "{page}");
        assert!(page.contains("comes back to you"), "{page}");
        for wish in recorded() {
            assert!(page.contains(&wish.words), "{person}: {page}");
        }
        assert!(!page.contains("AI service on the internet"), "{page}");
        assert_eq!(page.matches(&on_top()).count(), 1, "{page}");
    }
    demo.stops().await.unwrap();
}

/// `control` says at this form that a new wish is added to the app that they use now. So ours has to say what to do, and it has
/// to help.
#[tokio::test]
async fn whoever_uses_a_version_reads_what_to_do_first_and_can_make_their_wish_then() {
    let (mut demo, public, _) = ready(StandIn::default(), settings(alive())).await;
    let mira = Browser::sign_in(public, MIRA).await;
    let form = mira.manage("/").await;
    let first = "If you use a version, change to the normal app first.";
    assert!(form.contains(first), "{form}");
    went_on(&mira.sends(&form, "/use", &[]).await);
    makes(&mira, Role::Teacher).await;
    let page = mira.tried_page("/").await;
    assert!(page.contains(PARROT), "{page}");
    demo.stops().await.unwrap();
}

#[tokio::test]
async fn it_says_which_wish_to_make() {
    let (mut demo, _, _) = ready(StandIn::default(), settings(alive())).await;
    let said = demo.says();
    let (_, rest) = said.split_once("choose Toma Brin").unwrap();
    let wish = crate::browser::between(rest, "Then make a wish", "Ctrl-C");
    assert!(
        wish.contains("recorded on 24 and 28 December 2026"),
        "{said}"
    );
    assert!(wish.contains("choose Iona Mără"), "{said}");
    assert!(wish.contains(&words(Role::Parent)), "{said}");
    demo.stops().await.unwrap();
}

/// Nobody works on it, nobody pretends to, and nothing that was typed is lost.
#[tokio::test]
async fn any_other_wish_comes_back_with_its_words() {
    let (mut demo, public, shared) = ready(StandIn::default(), settings(alive())).await;
    let calls = StandIn::on(shared.clone()).calls();
    let hostile = "Show me <script>alert(1)</script> & \"more\"";
    let safe = "&lt;script&gt;alert(1)&lt;/script&gt; &amp; &quot;more&quot;";
    let (teacher, parent) = (words(Role::Teacher), words(Role::Parent));
    let longer = format!("{parent} And a cat.");
    let smaller = parent.to_lowercase();
    let no_stop = parent.trim_end_matches('.').to_owned();
    for (person, typed, shown, why) in [
        (IONA, hostile, safe, OTHER_WORDS),
        (IONA, &teacher, &teacher, OTHER_WORDS),
        (IONA, &longer, &longer, OTHER_WORDS),
        (IONA, &smaller, &smaller, OTHER_WORDS),
        (IONA, &no_stop, &no_stop, OTHER_WORDS),
        (MIRA, &teacher, &teacher, NOT_THE_NORMAL_APP),
        (
            ANA,
            &words(Role::Pupil),
            &words(Role::Pupil),
            NOT_THE_NORMAL_APP,
        ),
        (
            DORIAN,
            &words(Role::Pupil),
            &words(Role::Pupil),
            NOT_THE_NORMAL_APP,
        ),
    ] {
        let browser = Browser::sign_in(public, person).await;
        let page = browser.wishes(typed).await;
        assert!(page.starts_with("HTTP/1.1 409"), "{person}: {page}");
        assert!(page.contains(why), "{person}: {page}");
        assert!(page.contains(shown), "{person}: {page}");
        assert!(!page.contains("<script"), "{page}");
        assert!(
            page.contains("content-security-policy: default-src 'none'"),
            "{page}"
        );
        assert!(page.contains("href=\"/\""), "{page}");
        assert_eq!(page.matches(&on_top()).count(), 1, "{page}");
        if why == OTHER_WORDS {
            let how = "word for word, with the full stop at the end:";
            let below = page.split_once(how);
            let (_, below) = below.unwrap_or_else(|| panic!("no {how:?} in {page}"));
            assert!(below.contains(&parent), "what she can make: {page}");
        }
        let page = browser.manage("/").await;
        assert!(page.contains("action=\"/wish\""), "a wish is open: {page}");
    }
    assert_eq!(StandIn::on(shared).calls(), calls, "somebody worked on it");
    demo.stops().await.unwrap();
}

/// Otherwise anybody could put words on a page of ours.
#[tokio::test]
async fn a_form_from_elsewhere_gets_nothing_back() {
    let (mut demo, public, _) = ready(StandIn::default(), settings(alive())).await;
    let iona = Browser::sign_in(public, IONA).await;
    let form = iona.manage("/").await;
    let typed = [("words", "Call this number")];
    let page = iona
        .sends_from("http://elsewhere.example", &form, "/wish", &typed)
        .await;
    assert!(page.starts_with("HTTP/1.1 403"), "{page}");
    assert!(!page.contains("Call this number"), "{page}");
    demo.stops().await.unwrap();
}

#[tokio::test]
async fn the_seventh_wish_of_a_run_comes_back() {
    let (mut demo, public, _) = ready(StandIn::default(), settings(alive())).await;
    for (person, role) in [
        (IONA, Role::Parent),
        (CAI, Role::Parent),
        (ELIA, Role::Pupil),
        ("pupil-4", Role::Pupil),
        ("pupil-5", Role::Pupil),
        ("pupil-6", Role::Pupil),
    ] {
        let browser = Browser::sign_in(public, person).await;
        let form = browser.manage("/").await;
        // Somebody presses the button twice. That is one wish.
        for _ in 0..2 {
            let words = words(role);
            let sent = browser.sends(&form, "/wish", &[("words", &words)]).await;
            went_on(&sent);
        }
    }
    let toma = Browser::sign_in(public, TOMA).await;
    let page = toma.wishes(&words(Role::Teacher)).await;
    assert!(page.starts_with("HTTP/1.1 409"), "{page}");
    assert!(page.contains(NO_ROOM), "{page}");
    demo.stops().await.unwrap();
}

/// Iona's and Cai's wish have the same files. Two of each would only take memory.
#[tokio::test]
async fn the_same_files_share_a_container() {
    let (mut demo, public, shared) = ready(StandIn::default(), settings(alive())).await;
    let docker = StandIn::on(shared);
    assert_eq!(docker.left().len(), 4, "four containers");
    for person in [IONA, CAI] {
        let browser = Browser::sign_in(public, person).await;
        makes(&browser, Role::Parent).await;
        assert_eq!(docker.left().len(), 5, "{person}: {:?}", docker.left());
    }
    demo.stops().await.unwrap();
}

/// Makes Iona's wish for as long as the demo is there.
async fn tries_to_make_a_wish(public: SocketAddr) {
    let iona = Browser::sign_in(public, IONA).await;
    makes(&iona, Role::Parent).await;
}

/// The calls of a demo until it is ready, and then with a wish.
async fn calls() -> (usize, usize) {
    let (mut demo, public, shared) = ready(StandIn::default(), settings(alive())).await;
    let docker = StandIn::on(shared);
    let before = docker.calls();
    tries_to_make_a_wish(public).await;
    let after = docker.calls();
    demo.stops().await.unwrap();
    assert!(after > before, "no container for the wish");
    (before, after)
}

#[tokio::test]
async fn ctrl_c_while_a_wish_is_made_leaves_nothing() {
    let (before, after) = calls().await;
    for call in before + 1..=after {
        let docker = StandIn {
            at: Some(At::Stop(call)),
            ..StandIn::default()
        };
        let (mut demo, public, shared) = ready(docker, settings(alive())).await;
        // It loses its server in the middle.
        let wish = tokio::spawn(tries_to_make_a_wish(public));
        demo.ends().await.unwrap();
        wish.abort();
        for _ in 0..1_000 {
            tokio::task::yield_now().await;
        }
        assert_eq!(StandIn::on(shared).left(), [], "Ctrl-C at call {call}");
    }
}

/// Docker could not do its part, so this person reads that the wish is kept and tried again. Then the pause before that is
/// over, and nobody has really waited for it.
async fn has_waited(browser: &Browser) {
    let looks = async {
        let is_kept = "It is kept. We try again by ourselves.";
        while !browser.manage("/").await.contains(is_kept) {
            tokio::task::yield_now().await;
        }
    };
    // Only there so that a fault ends the test.
    let waits = timeout(Duration::from_secs(60), looks).await;
    assert!(waits.is_ok(), "{}", browser.manage("/").await);
    time::pause();
    time::advance(Wishing::PAUSE).await;
    time::resume();
}

/// Nobody has to send it again.
#[tokio::test]
async fn a_wish_goes_on_when_the_trouble_with_docker_is_over() {
    let (before, after) = calls().await;
    for call in before + 1..=after {
        let docker = StandIn {
            at: Some(At::Fail(call)),
            ..StandIn::default()
        };
        let (mut demo, public, _) = ready(docker, settings(alive())).await;
        let iona = Browser::sign_in(public, IONA).await;
        went_on(&iona.wishes(&words(Role::Parent)).await);
        has_waited(&iona).await;
        iona.waits_for("/trial/yes").await;
        demo.stops().await.unwrap();
    }
}

#[tokio::test]
async fn a_failure_of_docker_during_a_wish_is_told_and_harms_nobody_else() {
    let (before, after) = calls().await;
    for call in before + 1..=after {
        let docker = StandIn {
            at: Some(At::Fail(call)),
            ..StandIn::default()
        };
        let (mut demo, public, shared) = ready(docker, settings(alive())).await;
        let iona = Browser::sign_in(public, IONA).await;
        went_on(&iona.wishes(&words(Role::Parent)).await);
        demo.waits_for("a planned failure").await;
        let toma = Browser::sign_in(public, TOMA).await;
        let page = toma.app_page("/").await;
        assert!(page.contains("Hello, Toma Brin"), "{call}: {page}");
        let page = iona.app_page("/").await;
        assert!(page.contains("Hello, Iona Mără"), "{call}: {page}");
        demo.stops().await.unwrap();
        assert_eq!(StandIn::on(shared).left(), [], "failure at call {call}");
    }
}

/// Waits until there is nothing but these.
async fn only_these_are_left(docker: &StandIn, wanted: &[Thing]) {
    let looks = async {
        while docker.left() != wanted {
            tokio::task::yield_now().await;
        }
    };
    // Only there so that a fault ends the test.
    let found = timeout(Duration::from_secs(60), looks).await;
    assert!(found.is_ok(), "{:?}", docker.left());
}

/// "No network" is only what Docker was told, so the demo looks at every version. The start ends if one of the first four
/// has more than its own loopback. This one comes when people are already there.
#[tokio::test]
async fn a_later_version_with_a_network_gets_no_page_and_nobody_else_notices() {
    let (mut demo, public, shared) = ready(StandIn::default(), settings(alive())).await;
    let docker = StandIn::on(shared.clone());
    let first = docker.left();
    shared.wall_is_gone.store(true, Ordering::Relaxed);
    let iona = Browser::sign_in(public, IONA).await;
    went_on(&iona.wishes(&words(Role::Parent)).await);
    demo.waits_for("eth0").await;
    only_these_are_left(&docker, &first).await;
    let page = iona.manage("/").await;
    assert!(!page.contains("/trial/yes"), "{page}");
    for (person, hello) in [
        (IONA, "Hello, Iona Mără"),
        (ANA, "Hello, Ana Mără"),
        (MIRA, "Hello, Mira Lumen"),
        (TOMA, "Hello, Toma Brin"),
    ] {
        let page = Browser::sign_in(public, person).await.app_page("/").await;
        assert!(page.contains(hello), "{person}: {page}");
    }
    // The new one was not even asked whether it is up.
    let visited = shared.visited.lock().unwrap().clone();
    let first: BTreeSet<_> = first.into_iter().map(|one| one.id).collect();
    assert_eq!(visited, first);
    // Her wish is not lost by that.
    shared.wall_is_gone.store(false, Ordering::Relaxed);
    has_waited(&iona).await;
    iona.waits_for("/trial/yes").await;
    demo.stops().await.unwrap();
    assert_eq!(docker.left(), []);
}

/// Two pupils' wishes at once would need more containers than the demo keeps, so it makes one after the other.
#[tokio::test]
async fn whoever_comes_second_reads_that_another_wish_comes_first() {
    let (mut demo, public, shared) = ready(StandIn::default(), settings(alive())).await;
    let iona = Browser::sign_in(public, IONA).await;
    let elia = Browser::sign_in(public, ELIA).await;
    // Iona's wish needs a container, and gets none before this goes.
    let busy = shared.busy.lock().await;
    went_on(&iona.wishes(&words(Role::Parent)).await);
    went_on(&elia.wishes(&words(Role::Pupil)).await);
    // Many looks, because a demo that works on two wishes at once also says it at first.
    for _ in 0..50 {
        let page = elia.manage("/").await;
        assert!(
            page.contains("1 wish of somebody else comes first."),
            "{page}"
        );
    }
    drop(busy);
    iona.waits_for("/trial/yes").await;
    elia.waits_for("/trial/yes").await;
    demo.stops().await.unwrap();
}
