//! The owner looks at the two pages side by side and answers.

mod in_pieces;

use crate::browser::{MANAGE, NASTY, Shown, directives, header};
use crate::office::{OWNER, Office, buttons, presses};
use crate::stage::play;
use control::frame::FORM_ID;
use control::manage::updates::{
    BEGIN, FINE, FINE_UNSEEN, GO_ON, LOOK, NOT_FINE, NOT_SHOWN, RELEASE, STOP, UPDATES, VERSION,
};
use control::shell::site::Site;
use http::{Method, Request};
use std::collections::BTreeSet;
use yours_core::formats::Route;
use yours_core::ids::{BuildHash, Hash};
use yours_core::ports::kept_pages::{
    Differs, KeptPage, KeptPages, KeptPagesError, PagePair, SideBySide,
};
use yours_core::ports::ledger::{Ledger, LedgerError};
use yours_core::text::Text;
use yours_core::version::{UpdateState, VersionRecord, VersionResult};
use yours_testkit::build::{built, update, version};
use yours_testkit::kept_pages::KeptCall;
use yours_updates::plan::{Refused, TreeError};
use yours_updates::run::{Asks, NotDone, Now, OldVersionCan, Question, Stands};

/// The new build of a wish, in one of its tries.
pub fn build(id: &str, number: u8) -> BuildHash {
    BuildHash(Hash::of(format!("{id}, try {number}").as_bytes()))
}

pub fn question(id: &str, number: u8) -> Question {
    Question {
        version: version(id),
        new: version(&format!("{id}-new")),
        build: build(id, number),
    }
}

pub fn pair(name: &str) -> PagePair {
    let page = |which: &str| KeptPage {
        address: Route::new("/messages").unwrap(),
        html: format!("<title>kestrel</title><p>{name} {which}</p>{NASTY}"),
        styles: Default::default(),
    };
    PagePair {
        place: format!("journey check, {name}, on /messages"),
        old: page("before"),
        new: page("after"),
        in_pieces: false,
    }
}

pub fn kept(id: &str, number: u8, differs: Differs) -> SideBySide {
    SideBySide {
        update: update("first"),
        version: version(id),
        build: build(id, number),
        differs,
    }
}

pub fn pages(names: &[&str]) -> Differs {
    Differs {
        pairs: names.iter().map(|name| pair(name)).collect(),
        left_out: vec![],
        in_pieces: false,
    }
}

/// These wishes wait for the owner, each in its first try, and all of their pages can be shown.
pub async fn asks(ids: &[&str]) -> Office {
    let questions = ids.iter().map(|id| question(id, 1)).collect();
    let office = Office::during(UpdateState::Migrated, Some(Now::WaitsForOwner(questions))).await;
    for id in ids {
        let wish = VersionRecord {
            words: Text::new(format!("My {id} {NASTY}")).unwrap(),
            ..built(id)
        };
        office.ours.stage.ledger.save_version(&wish).await.unwrap();
        keeps(&office, &kept(id, 1, pages(&["home"]))).await;
    }
    office
}

pub async fn keeps(office: &Office, pages: &SideBySide) {
    office.kept.keep(pages).await.unwrap();
}

pub fn path(id: &str) -> String {
    format!("{LOOK}?{VERSION}={id}")
}

pub async fn looks(office: &Office, id: &str) -> Shown {
    let page = office.person(OWNER).await.open(MANAGE, &path(id)).await;
    assert_eq!(page.status, 200, "{}", page.html);
    page
}

/// The origins and the first addresses of the frames, in order.
pub fn frames(page: &Shown) -> Vec<(String, String)> {
    let split = |address: String| {
        let rest = address.strip_prefix("https://").unwrap();
        let (host, path) = rest.split_once('/').unwrap();
        (host.to_owned(), format!("/{path}"))
    };
    page.all("iframe", "src").into_iter().map(split).collect()
}

/// What a frame shows in the end.
pub async fn opens(office: &Office, (host, enter): &(String, String)) -> String {
    let get = |path: &str, cookie: &str| {
        let request = Request::get(path).header("host", host);
        let request = request.header("sec-fetch-dest", "iframe");
        request.header("cookie", cookie).body(vec![]).unwrap()
    };
    let answer = office.shown.answer(get(enter, "")).await;
    assert_eq!(answer.status(), 303, "{host}{enter}");
    let cookie = header(&answer, "set-cookie");
    let cookie = cookie.split(';').next().unwrap();
    let answer = office
        .shown
        .answer(get(&header(&answer, "location"), cookie))
        .await;
    assert_eq!(answer.status(), 200);
    String::from_utf8(answer.into_body()).unwrap()
}

#[test]
fn the_list_leads_to_the_pages_of_each_question() {
    play(async {
        let office = asks(&["steps", "dark"]).await;
        let links = office.page().await.all("a", "href");
        for id in ["steps", "dark"] {
            assert!(links.contains(&path(id)), "{id}: {links:?}");
        }
        let nobody = Office::during(UpdateState::Migrated, None).await;
        let links = nobody.page().await.all("a", "href");
        assert!(links.iter().all(|link| !link.starts_with(LOOK)));
    });
}

#[test]
fn it_shows_each_pair_in_the_order_old_then_new() {
    play(async {
        let office = asks(&["steps"]).await;
        keeps(&office, &kept("steps", 1, pages(&["one", "two"]))).await;
        let page = looks(&office, "steps").await;
        assert!(page.text().contains(&format!("My steps {NASTY}")));
        let mut shown = Vec::new();
        for frame in frames(&page) {
            shown.push(opens(&office, &frame).await);
        }
        let expected = ["one before", "one after", "two before", "two after"];
        assert_eq!(shown.len(), expected.len());
        for (html, expected) in shown.iter().zip(expected) {
            assert!(html.contains(expected), "{expected}: {html}");
        }
        // They see less than people do, and have to know it.
        assert!(page.text().contains("pictures"), "{}", page.text());
        // Whoever can't see where a frame stands hears which one it is.
        let titles: BTreeSet<_> = page.all("iframe", "title").into_iter().collect();
        assert_eq!(titles.len(), 4, "{titles:?}");
        for name in ["one", "two"] {
            assert!(page.text().contains(&pair(name).place), "{}", page.text());
        }
    });
}

/// A version wrote them. On `manage` they could press our buttons, or look like us.
#[test]
fn the_pages_stay_in_closed_frames_on_addresses_of_their_own() {
    play(async {
        let office = asks(&["steps"]).await;
        keeps(&office, &kept("steps", 1, pages(&["one", "two"]))).await;
        let page = looks(&office, "steps").await;
        assert!(!page.html.contains("kestrel"), "{}", page.html);
        let sandbox = page.all("iframe", "sandbox");
        assert_eq!(sandbox, ["allow-same-origin"; 4]);
        let hosts = frames(&page).into_iter().map(|(host, _)| host);
        let mut hosts: Vec<_> = hosts.map(|host| format!("https://{host}")).collect();
        for host in &hosts {
            assert!(host.ends_with(".yours.test") && !host.contains("manage"));
        }
        let policy = directives(&page.policy);
        let mut allowed: Vec<_> = policy["frame-src"].split(' ').collect();
        allowed.sort_unstable();
        hosts.sort();
        assert_eq!(
            allowed, hosts,
            "each has its own, and no other can be shown"
        );
        hosts.dedup();
        assert_eq!(hosts.len(), 4);
        // Another look has other addresses.
        let again = frames(&looks(&office, "steps").await);
        assert!(again.iter().all(|(host, _)| !page.html.contains(host)));
    });
}

/// It would throw away the place that the owner has scrolled to.
#[test]
fn it_does_not_load_itself_again() {
    play(async {
        let office = asks(&["steps"]).await;
        keeps(&office, &kept("steps", 1, pages(&["one"]))).await;
        let mut owner = office.person(OWNER).await;
        owner.open(MANAGE, &path("steps")).await;
        let answer = office.pages.answer(owner.get(MANAGE, &path("steps"))).await;
        assert_eq!(answer.status(), 200);
        assert_eq!(header(&answer, "refresh"), "");
    });
}

/// "Back" in the browser loads this page anew, with new addresses for its frames, but gives the frames those that they had before. Then
/// both stay empty, with the question under them. So the owner has to know what helps.
#[test]
fn it_says_what_helps_when_a_frame_stays_empty() {
    play(async {
        let help = "If a frame stays empty, load this page again.";
        let office = asks(&["steps"]).await;
        let mut owner = office.person(OWNER).await;
        let before = frames(&owner.open(MANAGE, &path("steps")).await);
        let after_back = owner.open(MANAGE, &path("steps")).await;
        let policy = directives(&after_back.policy);
        for (host, _) in before {
            assert!(!policy["frame-src"].contains(&host), "it is not empty");
        }
        assert!(after_back.text().contains(help), "{}", after_back.text());
        for frame in frames(&owner.open(MANAGE, &path("steps")).await) {
            assert!(opens(&office, &frame).await.contains("home"));
        }
        // Without a frame, there is nothing that loading helps with.
        keeps(&office, &kept("steps", 1, Differs::default())).await;
        let text = owner.open(MANAGE, &path("steps")).await.text();
        assert!(text.contains(NOT_SHOWN) && !text.contains(help), "{text}");
    });
}

/// A yes says something about everything that differs, so the owner has to know that there is more.
#[test]
fn it_names_what_was_left_out() {
    play(async {
        let office = asks(&["steps"]).await;
        let left_out = vec!["journey check, step 7, on /tests".to_owned()];
        let with = |pairs| Differs {
            pairs,
            left_out: left_out.clone(),
            in_pieces: false,
        };
        let mut texts = BTreeSet::new();
        for (pairs, shown) in [(vec![pair("one")], 2), (vec![], 0)] {
            keeps(&office, &kept("steps", 1, with(pairs))).await;
            let page = looks(&office, "steps").await;
            assert_eq!(frames(&page).len(), shown);
            assert_eq!(page.text().contains(NOT_SHOWN), shown == 0);
            assert!(page.text().contains(&left_out[0]), "{}", page.text());
            assert!(can_answer(&page, FINE_UNSEEN), "{shown}");
            texts.insert(page.text());
        }
        keeps(&office, &kept("steps", 1, pages(&["one"]))).await;
        let page = looks(&office, "steps").await;
        assert!(texts.insert(page.text()), "nothing was left out here");
    });
}

/// With this yes and with a no, and with nothing else.
fn can_answer(page: &Shown, yes: &str) -> bool {
    let mut found = buttons(page);
    found.sort();
    let mut expected = [yes, NOT_FINE];
    expected.sort_unstable();
    found == expected
}

/// The update must not wait for pages that nobody has any more.
#[test]
fn without_the_pages_it_says_so_and_the_owner_can_answer() {
    play(async {
        let office = asks(&["steps", "dark"]).await;
        keeps(&office, &kept("steps", 1, pages(&["one"]))).await;
        let shown = looks(&office, "steps").await.text();
        assert!(!shown.contains(NOT_SHOWN), "{shown}");
        // Those of another wish, and those of an earlier try, are not the ones.
        keeps(&office, &kept("steps", 2, pages(&["one"]))).await;
        let nothing = kept("dark", 1, Differs::default());
        keeps(&office, &nothing).await;
        for id in ["dark", "steps"] {
            let page = looks(&office, id).await;
            assert!(frames(&page).is_empty(), "{id}");
            assert!(can_answer(&page, FINE_UNSEEN), "{id}");
            assert!(page.text().contains(NOT_SHOWN), "{id}");
        }
        keeps(&office, &kept("steps", 1, pages(&["one"]))).await;
        let why = "the reason".to_owned();
        for error in [
            KeptPagesError::Damaged { why: why.clone() },
            KeptPagesError::Failed { why: why.clone() },
        ] {
            office.kept.faults.next(KeptCall::Read, error);
            let page = looks(&office, "steps").await;
            assert!(frames(&page).is_empty() && can_answer(&page, FINE_UNSEEN));
            assert!(page.text().contains(NOT_SHOWN));
            assert!(!page.text().contains(&why), "it is for the log");
        }
        assert_eq!(office.kept.faults.left(), 0);
    });
}

#[test]
fn an_answer_reaches_the_run_and_the_list_comes_again() {
    play(async {
        for (button, is_fine) in [(FINE, true), (NOT_FINE, false)] {
            let office = asks(&["dark", "steps"]).await;
            keeps(&office, &kept("steps", 1, pages(&["one"]))).await;
            let mut owner = office.person(OWNER).await;
            let form = owner.open(MANAGE, &path("steps")).await.form_id(button);
            let page = presses(&mut owner, button, &form, &[(VERSION, "steps")]).await;
            assert_eq!((page.status, page.path.as_str()), (200, UPDATES));
            let build = build("steps", 1);
            let heard = format!("{OWNER} says {is_fine} to steps, {build:?}");
            assert_eq!(office.said(), [heard]);
        }
    });
}

/// The field is already in the form, so the owner only presses a button.
#[test]
fn the_form_names_its_version() {
    play(async {
        let office = asks(&["steps"]).await;
        let page = looks(&office, "steps").await;
        for button in [FINE, NOT_FINE] {
            let field = format!("form[action=\"{button}\"] input[name=\"{VERSION}\"]");
            assert_eq!(page.all(&field, "value"), ["steps"], "{button}");
            assert_eq!(page.all(&field, "type"), ["hidden"], "{button}");
        }
    });
}

/// The owner said no at another window, and the next try is there. Nobody has seen its pages.
#[test]
fn an_answer_counts_only_for_the_pages_that_were_shown() {
    play(async {
        for button in [FINE, NOT_FINE] {
            let old = asks(&["steps", "dark"]).await;
            let mut owner = old.person(OWNER).await;
            let page = owner.open(MANAGE, &path("steps")).await;
            let form = page.form_id(button);
            // The other button, and the same one for another wish.
            let other = if button == FINE { NOT_FINE } else { FINE };
            let of_dark = owner.open(MANAGE, &path("dark")).await.form_id(button);
            for (form, about) in [
                (page.form_id(other), "steps"),
                (of_dark, "steps"),
                (form.clone(), "dark"),
                (form.clone(), "nobody"),
                (form.clone(), NASTY),
                (String::new(), "steps"),
            ] {
                let answer = presses(&mut owner, button, &form, &[(VERSION, about)]).await;
                assert_eq!(answer.status, 403, "{button}: {about}");
            }
            for fields in [
                vec![(FORM_ID, form.as_str())],
                vec![
                    (FORM_ID, form.as_str()),
                    (VERSION, "steps"),
                    (VERSION, "dark"),
                ],
            ] {
                let answer = owner.send(owner.post(MANAGE, button, &fields)).await;
                assert_eq!(answer.status, 403, "{button}: {fields:?}");
            }
            assert!(old.said().is_empty(), "{button}");

            // The run goes on, and it asks about the next try.
            let next = Now::WaitsForOwner(vec![question("steps", 2)]);
            keeps(&old, &kept("steps", 2, pages(&["home"]))).await;
            *old.script.now.lock().unwrap() = Some(next);
            let go_on = owner.open(MANAGE, UPDATES).await.form_id(GO_ON);
            presses(&mut owner, GO_ON, &go_on, &[]).await;
            crate::stage::settle().await;
            old.said();
            let answer = presses(&mut owner, button, &form, &[(VERSION, "steps")]).await;
            assert_eq!(answer.status, 403, "{button}");
            assert!(old.said().is_empty(), "{button}");
            let new = owner.open(MANAGE, &path("steps")).await.form_id(button);
            presses(&mut owner, button, &new, &[(VERSION, "steps")]).await;
            assert_eq!(old.said().len(), 1, "{button}: the new page works");
        }
    });
}

/// A hostile page in the frame has another origin, and a link is a GET.
#[test]
fn an_answer_comes_only_from_our_own_form() {
    play(async {
        for button in [FINE, NOT_FINE] {
            let office = asks(&["steps"]).await;
            let mut owner = office.person(OWNER).await;
            let form = owner.open(MANAGE, &path("steps")).await.form_id(button);
            for origin in ["https://0123.yours.test", "null", "https://app.yours.test"] {
                let fields = [(FORM_ID, form.as_str()), (VERSION, "steps")];
                let mut request = owner.post(MANAGE, button, &fields);
                let headers = request.headers_mut();
                headers.insert("origin", origin.parse().unwrap());
                assert_eq!(owner.send(request).await.status, 403, "{origin}");
            }
            for method in [Method::GET, Method::HEAD, Method::PUT] {
                let path = format!("{button}?{FORM_ID}={form}&{VERSION}=steps");
                let mut request = owner.get(MANAGE, &path);
                *request.method_mut() = method.clone();
                assert_eq!(owner.send(request).await.status, 404, "{method}");
            }
            assert!(office.said().is_empty(), "{button}");
        }
    });
}

#[test]
fn an_answer_that_was_refused_says_why() {
    play(async {
        let why = "the reason".to_owned();
        let mut texts = BTreeSet::new();
        for (refusal, status) in [
            (NotDone::Busy, 409),
            (NotDone::NoUpdate, 409),
            (NotDone::Refused(Refused::OtherBuild), 409),
            (
                NotDone::Ledger(LedgerError::Failed { why: why.clone() }),
                502,
            ),
        ] {
            let office = asks(&["steps"]).await;
            *office.script.refuses.lock().unwrap() = Some(refusal.clone());
            let mut owner = office.person(OWNER).await;
            let form = owner.open(MANAGE, &path("steps")).await.form_id(FINE);
            let page = presses(&mut owner, FINE, &form, &[(VERSION, "steps")]).await;
            assert_eq!(page.status, status, "{refusal:?}");
            assert!(!page.text().contains(&why), "it is for the log");
            assert!(texts.insert(page.text()), "{refusal:?}");
        }
    });
}

/// Nothing is asked about it, so there is nothing to show and nothing to press.
#[test]
fn without_a_question_there_is_no_such_page() {
    play(async {
        let office = asks(&["steps"]).await;
        keeps(&office, &kept("dark", 1, pages(&["one"]))).await;
        let mut owner = office.person(OWNER).await;
        let paths = [
            path("dark"),
            path(""),
            path("..%2Fsteps"),
            LOOK.to_owned(),
            format!("{LOOK}/?{VERSION}=steps"),
            format!("{}&{VERSION}=dark", path("steps")),
        ];
        for path in paths {
            let page = owner.open(MANAGE, &path).await;
            assert_eq!(page.status, 404, "{path}");
            assert!(!page.has_frame() && buttons(&page).is_empty(), "{path}");
        }
        for now in [
            Now::NoUpdate,
            Now::NotNow {
                why: "no".to_owned(),
            },
        ] {
            let office = Office::during(UpdateState::Migrated, Some(now)).await;
            keeps(&office, &kept("steps", 1, pages(&["one"]))).await;
            let mut owner = office.person(OWNER).await;
            let page = owner.open(MANAGE, &path("steps")).await;
            assert_eq!(page.status, 404);
        }
        // The work looks at the ledger a moment later than the page.
        let waits = Now::WaitsForOwner(vec![question("steps", 1)]);
        let stopped = Office::during(UpdateState::Stopped, Some(waits)).await;
        let mut owner = stopped.person(OWNER).await;
        assert_eq!(owner.open(MANAGE, &path("steps")).await.status, 404);
    });
}

/// The results know the question. The run doesn't have to wait for it yet.
fn its_page_differs(id: &str) -> Stands {
    Stands {
        version: version(id),
        result: Some(VersionResult::NeedsPerson),
        tries: 1,
        failures: Default::default(),
        not_seen: Default::default(),
        asks: Some(Asks {
            question: question(id, 1),
            old_version: OldVersionCan::StillChecking,
        }),
    }
}

fn results(office: &Office, results: Result<Vec<Stands>, NotDone>) {
    *office.script.results.lock().unwrap() = Some(results);
}

/// It is for the log, and never on a page.
const REASON: &str = "the-reason";

fn cannot_be_read() -> [NotDone; 2] {
    let why = REASON.to_owned();
    [
        NotDone::Ledger(LedgerError::Failed { why }),
        NotDone::Versions(TreeError::ParentMissing(version(REASON))),
    ]
}

/// The question is open before the old version is tested. So the owner can look and answer while that runs.
#[test]
fn the_owner_can_answer_while_something_else_runs() {
    play(async {
        for now in [
            None,
            Some(Now::NotNow {
                why: "no room".to_owned(),
            }),
        ] {
            let office = Office::during(UpdateState::Migrated, now).await;
            keeps(&office, &kept("steps", 1, pages(&["home"]))).await;
            let mut owner = office.person(OWNER).await;
            let nothing = owner.open(MANAGE, &path("steps")).await;
            assert_eq!(nothing.status, 404);
            results(&office, Ok(vec![its_page_differs("steps")]));
            let page = owner.open(MANAGE, &path("steps")).await;
            assert!(can_answer(&page, FINE), "{}", page.text());
            let form = page.form_id(FINE);
            let page = presses(&mut owner, FINE, &form, &[(VERSION, "steps")]).await;
            assert_eq!((page.status, page.path.as_str()), (200, UPDATES));
            let heard = format!("{OWNER} says true to steps, {:?}", build("steps", 1));
            assert_eq!(office.said(), [heard]);
        }
    });
}

/// "There is no such page" would say that nobody is asked, and we don't know that.
#[test]
fn a_question_that_cannot_be_read_now_is_not_a_missing_page() {
    play(async {
        let office = Office::during(UpdateState::Migrated, None).await;
        keeps(&office, &kept("steps", 1, pages(&["home"]))).await;
        let mut owner = office.person(OWNER).await;
        for error in cannot_be_read() {
            results(&office, Err(error.clone()));
            let page = owner.open(MANAGE, &path("steps")).await;
            assert_eq!(page.status, 502, "{error:?}");
            assert!(page.text().contains("can't read"), "{}", page.text());
            assert!(!page.html.contains(REASON), "{}", page.html);
            assert!(buttons(&page).is_empty(), "nobody answers unseen");
            assert!(page.all("a", "href").contains(&path("steps")), "again");

            results(&office, Ok(vec![its_page_differs("steps")]));
            assert!(can_answer(&owner.open(MANAGE, &path("steps")).await, FINE));
        }
        // No wish can have such an ID, so there is no link to it.
        results(&office, Err(NotDone::Busy));
        let page = owner.open(MANAGE, &path("..%2Fsteps")).await;
        assert_eq!(page.status, 502);
        let mut links = page.all("a", "href").into_iter();
        assert!(links.all(|link| !link.starts_with(LOOK)), "{}", page.html);
    });
}

#[test]
fn an_answer_whose_question_cannot_be_read_changes_nothing_and_can_come_again() {
    play(async {
        for button in [FINE, NOT_FINE] {
            for error in cannot_be_read() {
                let office = Office::during(UpdateState::Migrated, None).await;
                keeps(&office, &kept("steps", 1, pages(&["home"]))).await;
                results(&office, Ok(vec![its_page_differs("steps")]));
                let mut owner = office.person(OWNER).await;
                let form = owner.open(MANAGE, &path("steps")).await.form_id(button);

                results(&office, Err(error.clone()));
                let page = presses(&mut owner, button, &form, &[(VERSION, "steps")]).await;
                assert_eq!(page.status, 502, "{button}: {error:?}");
                assert!(page.text().contains("can't read"), "{}", page.text());
                assert!(page.text().contains("nothing was changed"));
                assert!(!page.html.contains(REASON), "{}", page.html);
                assert!(page.all("a", "href").contains(&path("steps")), "again");
                assert!(office.said().is_empty(), "{button}");

                results(&office, Ok(vec![its_page_differs("steps")]));
                presses(&mut owner, button, &form, &[(VERSION, "steps")]).await;
                assert_eq!(office.said().len(), 1, "{button}: the same form works");
            }
        }
    });
}

/// The run waits for it, so it is known without the results.
#[test]
fn a_question_of_the_run_is_there_also_when_the_results_cannot_be_read() {
    play(async {
        for error in cannot_be_read() {
            let office = asks(&["steps"]).await;
            results(&office, Err(error));
            let mut owner = office.person(OWNER).await;
            let page = owner.open(MANAGE, &path("steps")).await;
            assert!(can_answer(&page, FINE), "{}", page.text());
            let form = page.form_id(FINE);
            presses(&mut owner, FINE, &form, &[(VERSION, "steps")]).await;
            assert_eq!(office.said().len(), 1);
        }
    });
}

/// The other buttons are on the list, where they say what they do.
#[test]
fn it_has_only_the_two_answers() {
    play(async {
        let office = asks(&["steps"]).await;
        let mut found = buttons(&looks(&office, "steps").await);
        found.sort();
        assert_eq!(found, [FINE, NOT_FINE]);
        let list = buttons(&office.page().await);
        assert!(list.contains(&GO_ON.to_owned()) && list.contains(&STOP.to_owned()));
        assert!(!list.contains(&BEGIN.to_owned()) && !list.contains(&RELEASE.to_owned()));
        assert!(!list.contains(&FINE.to_owned()), "nobody answers unseen");
    });
}
