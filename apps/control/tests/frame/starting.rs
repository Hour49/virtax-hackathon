//! "The app is starting": the page names the step that the start is at, and nothing that we don't know.

use crate::browser::{APP, MANAGE, TRY, assert_harmless, header, selector, text};
use crate::stage::{HOST, play};
use control::frame::{StartStep, StartSteps, Starting};
use control::shell::site::Site;
use http::Request;
use scraper::Html;
use std::sync::Arc;
use yours_testkit::system::FakeIds;

/// Each step before it begins, while it runs, and when it is over.
const STEPS: [(StartStep, &str, &str, &str); 5] = [
    (
        StartStep::Virtax,
        "Connect to virtax",
        "Connecting to virtax",
        "Connected to virtax",
    ),
    (
        StartStep::Database,
        "Open the database",
        "Opening the database",
        "The database is open",
    ),
    (
        StartStep::Unfinished,
        "Look for work that was cut off",
        "Looking for work that was cut off",
        "Looked for work that was cut off",
    ),
    (
        StartStep::School,
        "Only the first time: make a test school",
        "Making a test school",
        "The test school is ready",
    ),
    (
        StartStep::App,
        "Only the first time: prepare the school app",
        "Preparing the school app: virtax writes its first disk",
        "The school app is ready",
    ),
];

#[derive(Debug, PartialEq)]
enum Is {
    Over,
    Now,
    Later,
}

struct Start {
    steps: Arc<StartSteps>,
    page: Starting,
}

impl Start {
    fn new() -> Self {
        let steps = Arc::new(StartSteps::default());
        let page = Starting {
            ids: Arc::new(FakeIds::default()),
            steps: steps.clone(),
        };
        Self { steps, page }
    }

    async fn html(&self, host: &str) -> String {
        let request = Request::get("/").header("host", host).body(vec![]).unwrap();
        let answer = self.page.answer(request).await;
        assert_eq!(answer.status(), 503);
        // It looks again by itself, and nobody keeps an old one.
        for name in ["refresh", "retry-after"] {
            assert!(header(&answer, name).parse::<u32>().unwrap() > 0);
        }
        assert_eq!(header(&answer, "cache-control"), "no-store");
        let html = String::from_utf8(answer.into_body()).unwrap();
        assert_harmless(&html);
        assert!(text(&html).contains("The app is starting"), "{html}");
        html
    }
}

/// The lines of the list, without the signs that only repeat what the words say.
fn lines(html: &str) -> Vec<(Is, String)> {
    let page = Html::parse_document(html);
    let hidden = selector("[aria-hidden=\"true\"]");
    let line = selector("ol.steps > li");
    let lines = page.select(&line).map(|line| {
        let is = match (line.attr("aria-current"), line.attr("class")) {
            (Some("step"), Some("now")) => Is::Now,
            (None, Some("later")) => Is::Later,
            (None, None) => Is::Over,
            other => panic!("{other:?} in {html}"),
        };
        let signs = line.select(&hidden).flat_map(|sign| sign.text());
        let signs = signs.collect::<String>();
        assert!(!signs.is_empty(), "no sign, so only the colour says it");
        let all = line.text().collect::<String>();
        (is, all.strip_prefix(&signs).unwrap().trim().to_owned())
    });
    lines.collect()
}

#[test]
fn the_page_names_the_step_that_the_start_is_at() {
    play(async {
        let start = Start::new();
        for (now, (step, ..)) in STEPS.iter().enumerate() {
            start.steps.begins(*step);
            let expected = STEPS.iter().enumerate().map(|(at, step)| {
                let (_, before, running, over) = *step;
                match at.cmp(&now) {
                    std::cmp::Ordering::Less => (Is::Over, over.to_owned()),
                    std::cmp::Ordering::Equal => (Is::Now, running.to_owned()),
                    std::cmp::Ordering::Greater => (Is::Later, before.to_owned()),
                }
            });
            let expected: Vec<_> = expected.collect();
            // Whatever somebody opens, it is the same start.
            for host in [APP, TRY, MANAGE, HOST] {
                assert_eq!(lines(&start.html(host).await), expected, "{host}");
            }
        }
    });
}

/// Without virtax there are no such steps, and the start takes no time.
#[test]
fn before_a_step_begins_the_page_has_no_list() {
    play(async {
        let html = Start::new().html(APP).await;
        assert_eq!(lines(&html), []);
    });
}

/// After a way back the database is opened once more. The page must not jump back.
#[test]
fn a_step_that_comes_again_changes_nothing() {
    play(async {
        let start = Start::new();
        for step in [
            StartStep::Virtax,
            StartStep::Database,
            StartStep::Unfinished,
        ] {
            start.steps.begins(step);
        }
        let before = lines(&start.html(APP).await);
        assert!(!before.is_empty());
        start.steps.begins(StartStep::Database);
        assert_eq!(lines(&start.html(APP).await), before);
    });
}

/// Nobody knows how long a step takes, so there is no number and no bar that would claim it.
#[test]
fn the_page_shows_no_time_and_no_percentage() {
    play(async {
        let start = Start::new();
        for (step, ..) in STEPS {
            start.steps.begins(step);
            let html = start.html(APP).await;
            assert!(!lines(&html).is_empty());
            let text = text(&html);
            assert!(!text.contains(|c: char| c.is_ascii_digit() || c == '%'));
            let page = Html::parse_document(&html);
            let bars = selector("progress, meter, [role=\"progressbar\"]");
            assert!(page.select(&bars).next().is_none(), "{html}");
        }
    });
}

/// The class app is the only school.
#[test]
fn the_start_of_an_app_package_speaks_of_no_school() {
    play(async {
        for is_package in [true, false] {
            let steps = Arc::new(StartSteps::of(is_package));
            let page = Starting {
                ids: Arc::new(FakeIds::default()),
                steps: steps.clone(),
            };
            let start = Start { steps, page };
            start.steps.begins(StartStep::App);
            let html = start.html("app.localhost").await;
            assert_eq!(html.contains("school"), !is_package, "{html}");
        }
    });
}
