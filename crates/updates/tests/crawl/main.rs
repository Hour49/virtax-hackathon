//! Looking around in an app that nobody trusts (spec 05, "To look around").
#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

use std::collections::BTreeMap;
use std::sync::Arc;
use yours_core::ids::{MachineId, PersonId};
use yours_core::ports::guest::{DialError, Method};
use yours_core::ports::live::StoreError;
use yours_core::ports::versions::{Observation, VisitError};
use yours_testkit::answers::{FakeApp, html};
use yours_testkit::build::{machine, person, school_time};
use yours_testkit::run;
use yours_testkit::system::FakeClock;
use yours_updates::crawl::{Look, MOST_ADDRESSES, Shows, look_around};

type Answer = Result<Observation, VisitError>;

/// What the owner calls endless in all of these tests. No other page of them goes on without an end in this way.
const ENDLESS: [&str; 1] = ["/calendar"];

fn who() -> (MachineId, PersonId) {
    (machine("app-1"), person("pupil-1"))
}

fn look(app: &FakeApp, clock: &FakeClock) -> Result<Look, VisitError> {
    let (machine, person) = who();
    run(look_around(
        app,
        clock,
        &machine,
        &person,
        &ENDLESS.map(str::to_owned).into(),
    ))
}

/// An app with these pages. Every other address has a page that says so.
fn app(pages: impl IntoIterator<Item = (&'static str, Answer)>) -> FakeApp {
    let pages: BTreeMap<_, _> = pages.into_iter().collect();
    FakeApp::new(move |asked| {
        let page = pages.get(asked.request.path.as_str()).cloned();
        page.unwrap_or_else(|| Ok(html(404, "<p>There is no such page</p>")))
    })
}

fn sees(app: &FakeApp) -> Look {
    look(app, &FakeClock::new(school_time())).unwrap()
}

fn paths(app: &FakeApp) -> Vec<String> {
    let asked = app.asked().into_iter();
    asked.map(|asked| asked.request.path).collect()
}

fn links(to: &[&str]) -> Answer {
    let links = to.iter().map(|to| format!("<a href=\"{to}\">A link</a>"));
    Ok(html(200, &links.collect::<String>()))
}

fn redirect(status: u16, to: &str) -> Answer {
    let mut answer = html(status, "<a href=\"/of-the-redirect\">Go on</a>");
    let header = ("Location".to_owned(), to.to_owned());
    answer.page.headers.push(header);
    Ok(answer)
}

fn no_answer() -> VisitError {
    let why = "the app hung up".to_owned();
    DialError::NoAnswer { why }.into()
}

#[test]
fn every_address_is_opened_once_and_the_nearest_first() {
    let app = app([
        ("/", links(&["/a", "b?x=1", "/a#part", "/"])),
        ("/a", links(&["/a/deep", "/", "/b?x=1"])),
        ("/b?x=1", links(&["/a", "/b?x=2", "#top"])),
        ("/a/deep", links(&["deeper", "/a"])),
        ("/b?x=2", links(&["/"])),
        ("/a/deeper", links(&["/a/deep"])),
    ]);
    let look = sees(&app);
    let expected = ["/", "/a", "/b?x=1", "/a/deep", "/b?x=2", "/a/deeper"];
    assert_eq!(paths(&app), expected);
    let seen: Vec<_> = look
        .pages
        .iter()
        .map(|page| page.address.as_str())
        .collect();
    assert_eq!(seen, expected);
    assert!(look.saw_all);
    for asked in app.asked() {
        assert_eq!((asked.machine, asked.person), who());
    }
}

/// Whoever compares needs all of it, as the person sees it and as our data service wrote it down.
#[test]
fn a_page_comes_with_its_status_its_text_and_its_operations() {
    let operation = yours_testkit::answers::asks_for("steps", "a-key");
    let mut home = html(
        200,
        "<title>No</title><h1>The  next\n step</h1><p hidden>Secret</p><a href=\"/gone\">Gone</a>",
    );
    home.operations.push(operation.clone());
    let app = app([("/", Ok(home)), ("/gone", Ok(html(500, "It <b>broke</b>")))]);
    let look = sees(&app);
    let pages: Vec<_> = look.pages.iter().map(|page| shown(&page.shows)).collect();
    let expected = [
        (200, "The next step Gone", &[operation][..]),
        (500, "It broke", &[]),
    ];
    assert_eq!(pages, expected);
    assert!(look.saw_all);
}

fn shown(shows: &Shows) -> (u16, &str, &[yours_core::ports::versions::DataOperation]) {
    match shows {
        Shows::Page {
            status,
            text,
            operations,
        } => (*status, text, operations),
        Shows::NotShown | Shows::TooMuch => panic!("it is a page"),
    }
}

/// A form would save something, also one that uses GET: only the app knows what it does with it.
#[test]
fn no_form_is_sent() {
    let page = "<form method=\"post\" action=\"/save\"><input name=\"a\"><button>Save</button></form>\
        <form action=\"/search\"><button>Search</button></form>\
        <button formaction=\"/other\">Other</button><a href=\"/next\">Next</a>";
    let app = app([("/", Ok(html(200, page))), ("/next", Ok(html(200, page)))]);
    assert!(sees(&app).saw_all);
    assert_eq!(paths(&app), ["/", "/next"]);
    for asked in app.asked() {
        let request = asked.request;
        assert_eq!(request.method, Method::Get);
        assert!(request.body.is_empty() && request.headers.is_empty());
    }
}

#[test]
fn a_link_that_leads_out_or_that_nobody_sees_is_left_alone() {
    let page = "<a href=\"https://elsewhere.example/a\">Out</a>\
        <a href=\"//elsewhere.example/b\">Out</a>\
        <a href=\"mailto:ana@example.test\">Write</a>\
        <a href=\"javascript:save()\">Save</a>\
        <a href=\"/../../c\">Up</a>\
        <a>Nowhere</a>\
        <a href=\"/hidden\" hidden>Hidden</a>\
        <div hidden><a href=\"/in-hidden\">Hidden</a></div>\
        <template><a href=\"/template\">Hidden</a></template>\
        <!-- <a href=\"/comment\">Hidden</a> -->\
        <a href=\"/good\">Good</a>";
    let app = app([("/", Ok(html(200, page)))]);
    assert!(sees(&app).saw_all);
    assert_eq!(paths(&app), ["/", "/good"]);
}

/// A `base` moves every address, and a browser follows it.
#[test]
fn no_link_of_a_page_with_a_base_is_followed() {
    let moved = "<base href=\"https://elsewhere.example/\"><a href=\"/moved\">A link</a>";
    let only_a_target = "<base target=\"_self\"><a href=\"/fine\">A link</a>";
    let app = app([
        ("/", links(&["/moves", "/keeps"])),
        ("/moves", Ok(html(200, moved))),
        ("/keeps", Ok(html(200, only_a_target))),
    ]);
    assert!(sees(&app).saw_all);
    assert_eq!(paths(&app), ["/", "/moves", "/keeps", "/fine"]);
}

#[test]
fn a_redirect_is_followed_like_a_link() {
    let app = app([
        ("/", links(&["/old/page", "/out", "/round", "/no-redirect"])),
        ("/old/page", redirect(302, "new")),
        ("/out", redirect(303, "https://elsewhere.example/")),
        ("/round", redirect(307, "/and-round")),
        ("/and-round", redirect(301, "/round")),
        ("/no-redirect", redirect(200, "/not-followed")),
        ("/old/new", links(&["/end"])),
    ]);
    let look = sees(&app);
    assert!(look.saw_all);
    let expected = [
        "/",
        "/old/page",
        "/out",
        "/round",
        "/no-redirect",
        "/old/new",
        "/and-round",
        "/of-the-redirect",
        "/end",
    ];
    assert_eq!(
        paths(&app),
        expected,
        "only the page with 200 shows its link"
    );
    assert_eq!(shown(&look.pages[1].shows).0, 302);
}

/// A page for each number up to `last`, with a link to the next one. Each takes so many seconds.
fn chain(last: usize, seconds: u64) -> (FakeApp, Arc<FakeClock>) {
    let clock = Arc::new(FakeClock::new(school_time()));
    let passing = clock.clone();
    let app = FakeApp::new(move |asked| {
        passing.pass(seconds);
        let number: usize = asked.request.path[1..].parse().unwrap_or(1);
        let next = format!("/{}", number + 1);
        if number < last {
            links(&[&next])
        } else {
            links(&[])
        }
    });
    (app, clock)
}

#[test]
fn an_app_without_an_end_is_left_after_so_many_addresses() {
    let (app, clock) = chain(usize::MAX, 0);
    let endless = look(&app, &clock).unwrap();
    assert!(!endless.saw_all);
    assert_eq!(app.asked().len(), MOST_ADDRESSES);
    assert_eq!(endless.pages.len(), MOST_ADDRESSES);

    let (app, clock) = chain(MOST_ADDRESSES, 0);
    assert!(look(&app, &clock).unwrap().saw_all, "it just fits");
    assert_eq!(app.asked().len(), MOST_ADDRESSES);
}

/// Each month links to the one before and the one after, and to a page of its own. This page links to another month.
fn a_calendar(path: &'static str) -> FakeApp {
    FakeApp::new(move |asked| {
        let address = asked.request.path.clone();
        let (page, query) = address.split_once('?').unwrap_or((&address, "month=0"));
        let number = |text: &str| text.split_once('=').unwrap().1.parse::<i32>().unwrap();
        if page == path {
            let month = number(query);
            let turns = [month - 1, month + 1].map(|month| format!("{path}?month={month}"));
            let day = format!("/day?of={month}");
            links(&[&turns[0], &turns[1], &day])
        } else if page == "/" {
            links(&[path, "/project"])
        } else if page == "/project" {
            links(&[&format!("{path}?month=40")])
        } else {
            links(&[])
        }
    })
}

#[test]
fn an_endless_page_is_turned_once_and_no_further() {
    let app = a_calendar("/calendar");
    let look = sees(&app);
    assert!(look.saw_all);
    let mut opened = paths(&app);
    opened.sort();
    let expected = [
        "/",
        "/calendar",
        "/calendar?month=-1",
        "/calendar?month=1",
        // Another page names this month, so it is no turning.
        "/calendar?month=39",
        "/calendar?month=40",
        "/calendar?month=41",
        // All other links on these pages are followed as always.
        "/day?of=-1",
        "/day?of=0",
        "/day?of=1",
        "/day?of=39",
        "/day?of=40",
        "/day?of=41",
        "/project",
    ];
    assert_eq!(opened, expected);
}

/// Nobody takes a version's word for it: only the owner says which page goes on without an end.
#[test]
fn an_endless_page_that_the_owner_did_not_name_is_never_all_seen() {
    let app = a_calendar("/weeks");
    assert!(!sees(&app).saw_all);
    assert_eq!(app.asked().len(), MOST_ADDRESSES);
}

/// Links that all stand on one page count, too.
#[test]
fn a_page_with_too_many_links_is_not_all_seen() {
    let app = FakeApp::new(|_| {
        let many: Vec<_> = (0..300).map(|number| format!("/{number}")).collect();
        links(&many.iter().map(String::as_str).collect::<Vec<_>>())
    });
    assert!(!sees(&app).saw_all);
    assert_eq!(app.asked().len(), MOST_ADDRESSES);
}

#[test]
fn a_slow_app_is_left_after_two_minutes() {
    let (app, clock) = chain(usize::MAX, 50);
    let slow = look(&app, &clock).unwrap();
    assert!(!slow.saw_all);
    assert_eq!(
        app.asked().len(),
        3,
        "they begin after 0, 50 and 100 seconds"
    );

    let (app, clock) = chain(3, 50);
    assert!(
        look(&app, &clock).unwrap().saw_all,
        "nothing was left to open"
    );
}

/// Each page could use up its time. What was seen before still counts.
#[test]
fn after_a_page_without_an_answer_nothing_more_is_sent() {
    let app = app([
        ("/", links(&["/a", "/silent", "/b"])),
        ("/silent", Err(no_answer())),
    ]);
    let look = sees(&app);
    assert!(!look.saw_all);
    assert_eq!(paths(&app), ["/", "/a", "/silent"]);
    let seen: Vec<_> = look
        .pages
        .iter()
        .map(|page| page.address.as_str())
        .collect();
    assert_eq!(seen, ["/", "/a"]);
}

/// The person would see nothing there either.
#[test]
fn a_page_that_nobody_would_see_has_been_seen() {
    let why = "a header does not fit".to_owned();
    let deep = "<div>".repeat(5000) + "<a href=\"/deep\">A link</a>";
    let app = app([
        ("/", links(&["/not-shown", "/too-large", "/too-much", "/b"])),
        ("/not-shown", Err(VisitError::NotShown { why })),
        ("/too-large", Err(DialError::TooLarge.into())),
        ("/too-much", Ok(html(200, &deep))),
    ]);
    let look = sees(&app);
    assert!(look.saw_all);
    assert_eq!(
        paths(&app),
        ["/", "/not-shown", "/too-large", "/too-much", "/b"]
    );
    let kinds: Vec<_> = look
        .pages
        .iter()
        .map(|page| match page.shows {
            Shows::Page { status, .. } => status,
            Shows::NotShown => 1,
            Shows::TooMuch => 2,
        })
        .collect();
    assert_eq!(kinds, [200, 1, 1, 2, 404]);
}

#[test]
fn our_own_failure_is_an_error_and_never_the_end_of_the_app() {
    let why = || "planned".to_owned();
    let failures = [
        VisitError::NotATest,
        DialError::NotReached { why: why() }.into(),
        StoreError::Failed { why: why() }.into(),
        StoreError::Unknown { why: why() }.into(),
    ];
    for failure in failures {
        for path in ["/", "/a"] {
            let mut pages = vec![("/", links(&["/a", "/b"]))];
            pages.push((path, Err(failure.clone())));
            let app = app(pages);
            let ended = look(&app, &FakeClock::new(school_time()));
            assert_eq!(ended.err(), Some(failure.clone()));
            assert_eq!(paths(&app).last().unwrap(), path, "it goes on");
        }
    }
}

/// The app says so when our doorman gave up. The page says nothing then about what the app has there, and the
/// others still do.
#[test]
fn an_error_page_that_can_be_our_silence_is_not_all_seen() {
    for (status, saw_all) in [
        (500, true),
        (501, true),
        (502, false),
        (503, false),
        (504, false),
        (505, true),
    ] {
        let app = app([
            ("/", links(&["/error", "/b"])),
            ("/error", Ok(html(status, "<p>Sorry</p>"))),
        ]);
        let look = sees(&app);
        assert_eq!(look.saw_all, saw_all, "{status}");
        assert_eq!(paths(&app), ["/", "/error", "/b"], "{status}");
        assert_eq!(look.pages.len(), 3, "{status}");
    }
}

fn months(menu: [&'static str; 2]) -> FakeApp {
    FakeApp::new(move |asked| {
        let address = asked.request.path.clone();
        let (page, query) = address.split_once('?').unwrap_or((&address, "month=0"));
        let month = query.split_once('=').unwrap().1.parse::<i32>().unwrap();
        match page {
            "/calendar" => links(&[&format!("/calendar?month={}", month + 1)]),
            "/" => links(&menu),
            "/project" => links(&["/calendar?month=1"]),
            _ => links(&[]),
        }
    })
}

/// Another version can have another menu.
#[test]
fn the_order_of_the_menu_does_not_matter() {
    let opened = |menu| {
        let app = months(menu);
        assert!(sees(&app).saw_all);
        let mut opened = paths(&app);
        opened.sort();
        opened
    };
    assert_eq!(
        opened(["/project", "/calendar"]),
        opened(["/calendar", "/project"])
    );
}

/// No link goes from one month to the next one there. The way over the day counts, too.
#[test]
fn a_day_that_links_to_the_next_month_has_an_end() {
    let app = FakeApp::new(move |asked| {
        let address = asked.request.path.clone();
        let (page, query) = address.split_once('?').unwrap_or((&address, "month=0"));
        let month = query.split_once('=').unwrap().1.parse::<i32>().unwrap();
        match page {
            "/calendar" => links(&[&format!("/day?of={month}")]),
            "/day" => links(&[&format!("/calendar?month={}", month + 1)]),
            _ => links(&["/calendar"]),
        }
    });
    assert!(sees(&app).saw_all);
}
