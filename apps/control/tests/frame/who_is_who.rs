//! What the sign-in page says about each person, so that a stranger knows whom to choose (spec 03).

use crate::browser::{APP, NASTY, Ours, Shown, TRY, people, pupil, selector};
use crate::stage::{ANA, play};
use control::frame::{SIGN_IN, TestPerson};
use std::sync::Arc;
use std::time::Duration;
use tokio::time::Instant;
use yours_core::access::Role;
use yours_core::ports::live::AccessChange;
use yours_core::serves::AppVersion;
use yours_testkit::live::{LiveCall, LiveFault};

const DORIAN: &str = "pupil-2";
const PARENT: &str = "parent-1";
const USES: &str = "Uses their own version";
const TRIES: &str = "Is trying a new version";
const UNKNOWN: &str = "We can't say right now who has a version of their own.";
/// The longest that a visitor waits for these words. Starting value of the spec.
const LONGEST: Duration = Duration::from_secs(1);

/// Everything on the button of this person, as somebody reads it.
fn button(page: &Shown, id: &str) -> String {
    let what = format!("form[action=\"{SIGN_IN}\"] button[name=\"person\"][value=\"{id}\"]");
    let (parsed, what) = (page.parsed(), selector(&what));
    let mut found = parsed.select(&what);
    let one = found
        .next()
        .unwrap_or_else(|| panic!("no {id} in {}", page.html));
    assert!(found.next().is_none(), "{id} is there twice");
    let words: Vec<_> = one.text().flat_map(str::split_whitespace).collect();
    words.join(" ")
}

async fn sign_in_page(ours: &Arc<Ours>) -> Shown {
    let page = ours.browser().open(APP, "/").await;
    assert_eq!((page.status, page.has_frame()), (200, false));
    page
}

fn about(id: &str, name: &str, about: &str) -> TestPerson {
    TestPerson {
        about: Some(about.to_owned()),
        ..pupil(id, name)
    }
}

#[test]
fn a_button_says_who_somebody_is_in_the_school() {
    play(async {
        let ours = Ours::with(|settings| {
            settings.people = vec![
                about(ANA, "Ana Mără", "Class 7a"),
                about(DORIAN, "Dorian O'Vale", NASTY),
                pupil(PARENT, "Iona Mără"),
            ];
        })
        .await;
        // `open` looks whether anything became markup.
        let page = sign_in_page(&ours).await;
        assert_eq!(button(&page, ANA), "Ana Mără Class 7a");
        assert_eq!(button(&page, DORIAN), format!("Dorian O'Vale {NASTY}"));
        assert_eq!(button(&page, PARENT), "Iona Mără");
        let mut visitor = ours.browser();
        assert!(visitor.signs_in(ANA).await.has_frame());
        // Our bar and the pages on `manage` have the name alone.
        let bar = visitor.open(APP, "/").await;
        assert!(!bar.text().contains("Class 7a"), "{}", bar.html);
    });
}

/// It is what the database says now, and never what somebody once had.
#[test]
fn a_button_says_who_has_a_version_of_their_own() {
    play(async {
        let ours = Ours::new().await;
        let page = sign_in_page(&ours).await;
        for text in [USES, TRIES, UNKNOWN] {
            assert!(!page.text().contains(text), "{text}: {}", page.html);
        }

        ours.stage.moves_to(ANA, "steps").await;
        ours.stage.tries(DORIAN, "steps").await;
        let page = sign_in_page(&ours).await;
        assert_eq!(button(&page, ANA), format!("Ana Mără {USES}"));
        assert_eq!(button(&page, DORIAN), format!("Dorian O'Vale {TRIES}"));
        assert_eq!(button(&page, PARENT), NASTY);

        ours.stage.tries(ANA, "colours").await;
        let page = sign_in_page(&ours).await;
        assert_eq!(button(&page, ANA), format!("Ana Mără {USES} {TRIES}"));

        // The row still has a trial whose time is up.
        ours.stage.clock.pass(3600);
        let main = AccessChange::MoveTo(AppVersion::Main);
        let page = sign_in_page(&ours).await;
        assert_eq!(button(&page, ANA), format!("Ana Mără {USES}"));
        assert_eq!(button(&page, DORIAN), "Dorian O'Vale");
        ours.stage.change(ANA, main).await;
        assert_eq!(button(&sign_in_page(&ours).await, ANA), "Ana Mără");
    });
}

/// Everybody can open this page. What somebody wished can name others.
#[test]
fn the_page_never_says_what_a_wish_is_about() {
    play(async {
        let ours = Ours::new().await;
        let words = "Hide the messages of Mr Brin";
        let wish = |version: &mut yours_core::version::VersionRecord| {
            version.words = yours_core::text::Text::new(words).unwrap();
        };
        ours.stage.change_version("steps", wish).await;
        ours.stage.moves_to(ANA, "steps").await;
        ours.stage.tries(DORIAN, "steps").await;
        let page = sign_in_page(&ours).await;
        assert!(button(&page, ANA).contains(USES), "{}", page.html);
        assert!(!page.html.contains(words), "{}", page.html);
        let ids: Vec<_> = people().iter().map(|one| one.id.to_string()).collect();
        assert_eq!(page.all("button", "value"), ids);
    });
}

/// "We don't know" is not "nobody has one", and nobody is kept out for it.
#[test]
fn without_an_answer_of_the_database_the_page_says_so_and_works() {
    play(async {
        let ours = Ours::new().await;
        ours.stage.moves_to(ANA, "steps").await;
        let has_no_words = |page: &Shown| {
            assert!(page.text().contains(UNKNOWN), "{}", page.html);
            assert_eq!(button(page, ANA), "Ana Mără");
            for one in people() {
                assert!(button(page, one.id.as_str()).starts_with(&one.name));
            }
        };
        let faults = &ours.stage.live.faults;
        for fault in [LiveFault::Fails, LiveFault::Lost] {
            faults.next(LiveCall::Everyone, fault);
            has_no_words(&sign_in_page(&ours).await);
            assert_eq!(faults.left(), 0);
        }

        ours.stage.watch.everyone_is_silent(true);
        let begins = Instant::now();
        has_no_words(&sign_in_page(&ours).await);
        assert!(begins.elapsed() <= LONGEST, "{:?}", begins.elapsed());
        assert!(ours.browser().signs_in(ANA).await.has_frame());

        ours.stage.watch.everyone_is_silent(false);
        let page = sign_in_page(&ours).await;
        assert!(!page.text().contains(UNKNOWN), "{}", page.html);
        assert_eq!(button(&page, ANA), format!("Ana Mără {USES}"));
    });
}

/// A stranger costs one question, whatever the number of people, and somebody who is signed in none.
#[test]
fn one_question_is_enough_for_everybody() {
    play(async {
        let ours = Ours::new().await;
        let mut ana = ours.browser();
        let before = ours.stage.watch.asked_for_everyone();
        let form = ana.open(APP, "/").await.form_id(SIGN_IN);
        assert_eq!(ours.stage.watch.asked_for_everyone(), before + 1);
        let fields = [(control::frame::FORM_ID, form.as_str()), ("person", ANA)];
        assert!(ana.send(ana.post(APP, SIGN_IN, &fields)).await.has_frame());
        ours.stage.tries(ANA, "steps").await;
        for host in [APP, TRY] {
            assert!(ana.open(host, "/").await.has_frame());
        }
        assert_eq!(ours.stage.watch.asked_for_everyone(), before + 1);
        // No machine is woken up for a stranger.
        let leases = ours.stage.watch.leases();
        sign_in_page(&ours).await;
        assert_eq!(ours.stage.watch.leases(), leases);
    });
}

/// A stranger knows nobody here, so the page says that it doesn't matter, and names somebody.
#[test]
fn the_page_says_what_this_is_and_whom_to_choose() {
    play(async {
        let intro = "This is a school app to try out. All people in it are invented, so there is no password. \
                     Everybody can choose the same person as you.";
        let says = async |people: Vec<TestPerson>| {
            let ours = Ours::with(|settings| settings.people = people).await;
            sign_in_page(&ours).await.text()
        };
        let teacher = TestPerson {
            role: Role::Teacher,
            ..pupil("teacher-1", "Mr Brin")
        };
        let parent = people().remove(2);
        assert_eq!((parent.name.as_str(), parent.role), (NASTY, Role::Parent));
        // The first on the page, whatever the order in the settings is.
        let ana = pupil(ANA, "Ana Mără");
        for (people, first) in [
            (people(), "Ana Mără"),
            (vec![parent.clone(), teacher.clone(), ana], "Ana Mără"),
            (vec![parent.clone(), teacher], "Mr Brin"),
            (vec![parent], NASTY),
        ] {
            let page = says(people).await;
            let example = format!("{intro} Choose anybody, for example {first}.");
            assert!(page.contains(&example), "{first}: {page}");
            // It also comes after "Sign out", and after a session that is over.
            assert!(!page.contains("not signed in yet"), "{page}");
        }
        let nobody = says(vec![]).await;
        assert!(
            nobody.contains(intro) && !nobody.contains("Choose anybody"),
            "{nobody}"
        );
    });
}
