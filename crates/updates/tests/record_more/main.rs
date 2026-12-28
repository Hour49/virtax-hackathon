//! What the first tests of the recorder (`tests/record`) leave open, on the same site. Here the real comparison
//! reads the recordings.
#![allow(
    dead_code,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

#[path = "../record/site.rs"]
mod site;

use serde_json::json;
use site::*;
use std::collections::BTreeSet;
use yours_core::ports::guest::DialError;
use yours_core::ports::updates::Itself;
use yours_core::ports::versions::CheckError;
use yours_core::version::Verdict;
use yours_updates::compare::{Comparison, Gap, Reason, Verdict as Compared, compare};
use yours_updates::record::{FORM_ID, itself};

fn id(world: usize) -> String {
    format!("{:032x}", 0xabc0 + world)
}

fn form(id: &str) -> String {
    format!(
        "<form method=\"post\" action=\"/save\"><input type=\"hidden\" name=\"_form_id\" value=\"{id}\">\
         <button>Save</button></form>"
    )
}

/// Every world has the same page, and each its own form ID.
fn five_with_a_form() -> Stage {
    let mut stage = stage(json!([{"open": "/form"}]));
    stage.compare = compare;
    for world in 0..5 {
        stage.at(
            world,
            "GET /form",
            html(&form(&id(world))).given(&id(world)),
        );
    }
    stage
}

/// It has the right shape, and the router has never given it to anybody: nothing could be saved there.
#[test]
fn a_version_that_makes_up_a_form_id_is_not_the_same() {
    let stage = five_with_a_form();
    assert_eq!(stage.compares().unwrap().verdict, Verdict::Passed);
    for wrong in ["f".repeat(32), id(B), FORM_ID.to_owned()] {
        let stage = five_with_a_form();
        let page = html(&form(&wrong)).given(&id(B_PLUS));
        stage.at(B_PLUS, "GET /form", page);
        assert_eq!(
            stage.compares().unwrap().verdict,
            Verdict::Failed,
            "{wrong}"
        );
    }
}

/// Whatever it writes around our word, what is recorded never has it by itself.
#[test]
fn no_page_can_put_our_word_together() {
    let (start, end) = FORM_ID.split_at(9);
    let nested = format!("{start}{FORM_ID}{end}");
    let twice = format!("{start}{start}{FORM_ID}{end}{end}");
    for text in [FORM_ID.to_owned(), nested, twice, FORM_ID.repeat(3)] {
        let stage = stage(json!([{"open": "/"}]));
        stage.all("GET /", html(&text).given(&id(0)));
        let input = stage.records();
        assert!(!text_of(&input).contains(FORM_ID), "{text}");
    }
}

fn text_of(input: &yours_updates::compare::CompareInput) -> String {
    text(input.b_plus.steps.values().next().unwrap())
}

/// Nobody reads such a page, and it has the same rule.
#[test]
fn a_page_that_is_too_large_to_read_has_our_word_too() {
    let stage = stage(json!([{"open": "/"}]));
    let page = format!("{}{}", form(&id(0)), "<p>much</p>".repeat(110_000));
    stage.all("GET /", html(&page).given(&id(0)));
    let input = stage.records();
    assert_eq!(text_of(&input).matches(FORM_ID).count(), 1);
}

/// The plain new app with one check of the owner. Both worlds show and read the same.
fn new_app() -> Stage {
    let mut stage = stage(json!([{"open": "/of-the-wish"}]));
    stage.compare = compare;
    stage.owner_checks = vec![check(&[("pupil-1", json!([{"open": "/form"}]))])];
    stage.app.known_pages = BTreeSet::from(["/form".to_owned()]);
    for world in [B, B_PLUS] {
        let page = html(&form(&id(world))).with(&["me.get"]);
        stage.at(world, "GET /form", page.given(&id(world)));
    }
    stage
}

#[test]
fn the_real_comparison_finds_what_a_release_does_differently_each_time() {
    assert_eq!(new_app().compares_with_itself(), Ok(Itself::Same));
    let page = |more: &str| html(&format!("{}{more}", form(&id(B_PLUS)))).given(&id(B_PLUS));
    let others = [
        page("<p>Your lucky number is 7</p>").with(&["me.get"]),
        page("").with(&["me.get", "messages.list"]),
        page(""),
        with_status(500, "broken").given(&id(B_PLUS)),
        html(&form(&"f".repeat(32)))
            .with(&["me.get"])
            .given(&id(B_PLUS)),
    ];
    for (number, other) in others.into_iter().enumerate() {
        let stage = new_app();
        stage.at(B_PLUS, "GET /form", other);
        let says = stage.compares_with_itself();
        let Ok(Itself::Differs { why }) = says else {
            panic!("{number}: {says:?}");
        };
        assert!(why.contains("step 1, on /form: "), "{number}: {why}");
        assert!(!why.contains("lucky"), "{why}");
    }
}

/// Each page is small enough, and together they are over the limit of a world. They would be the next time, too.
#[test]
fn a_new_app_whose_pages_are_too_large_together_is_not_asked_again() {
    let mut stage = new_app();
    let twice = json!([{"open": "/form"}, {"open": "/form"}]);
    stage.owner_checks = vec![check(&[("pupil-1", twice)])];
    stage.limits.bytes_of_the_owner = 5_000;
    for world in [B, B_PLUS] {
        stage.at(world, "GET /form", html(&"x".repeat(3_000)));
    }
    let says = stage.compares_with_itself();
    let Ok(Itself::Differs { why }) = says else {
        panic!("{says:?}");
    };
    assert!(
        why.ends_with("all pages together are too large for our tests"),
        "{why}"
    );
}

/// It would take as long the next time, so the owner hears how far it came. Without that, the update tries again for ever.
#[test]
fn a_new_app_that_takes_too_long_is_not_asked_again() {
    let mut stage = new_app();
    stage.owner_checks = vec![check(&[(
        "pupil-1",
        json!(vec![json!({"open": "/form"}); 12]),
    )])];
    for world in [B, B_PLUS] {
        stage.at(world, "GET /form", html("").takes(60));
    }
    let says = stage.compares_with_itself();
    let Err(CheckError::BadCheck { why }) = says else {
        panic!("{says:?}");
    };
    assert_eq!(
        why,
        "after 10 minutes, only 6 of 12 steps were done, and there is no more time"
    );
}

/// A moment later it can answer again. That is so in both worlds.
#[test]
fn a_new_app_that_gives_no_answer_is_asked_again() {
    for world in [B, B_PLUS] {
        let stage = new_app();
        let why = "it hung up".to_owned();
        stage.at(world, "GET /form", fails(DialError::NoAnswer { why }));
        let says = stage.compares_with_itself();
        assert!(matches!(says, Ok(Itself::Unknown { .. })), "{says:?}");
    }
}

/// Then nothing is sent, as with five worlds.
#[test]
fn what_cannot_be_played_twice_is_refused_at_once() {
    let mut too_many = new_app();
    too_many.app.journeys = vec![journey("all", &[("pupil-1", json!([{"open": "/form"}]))])];
    too_many.limits.steps_of_the_owner = 1;
    let mut not_opened = new_app();
    let follow = json!([{"follow": {"link": "On"}}]);
    not_opened.owner_checks = vec![check(&[("pupil-1", follow)])];
    for stage in [too_many, not_opened] {
        let refused = stage.tries_twice();
        assert!(matches!(refused, Err(CheckError::BadCheck { .. })));
        assert_eq!(stage.seen(), []);
    }
}

#[test]
fn a_difference_without_a_step_is_about_the_whole_app() {
    let input = new_app().tries_twice().unwrap();
    let whole = Comparison {
        steps: Default::default(),
        overall: Compared::Unsure(Reason {
            kind: Gap::MissingRun,
            step: None,
            place: None,
        }),
        unreached: BTreeSet::new(),
    };
    let Ok(Itself::Unknown { why }) = itself(&input, &whole) else {
        panic!("a second time can settle it");
    };
    assert_eq!(why, "the whole app: it was cut off");
}

/// A measurement and no test: the most memory that the comparison of the plain new app with itself takes, with pages up to
/// the limit in both worlds. `VX_SHAPE`: `rows`, all bytes are in the page, or `styles`, most are in its style file.
/// `VX_SILENT`: one page is an error that can be our own silence, so the comparison makes a copy of everything.
#[test]
#[ignore = "a measurement: evidence/team-app-update/memory.sh"]
fn how_much_memory_the_owners_part_takes() {
    let most = |name: &str| {
        let status = std::fs::read_to_string("/proc/self/status").unwrap();
        let line = status.lines().find(|line| line.starts_with(name)).unwrap();
        let number = line.split_whitespace().nth(1).unwrap();
        number.parse::<usize>().unwrap() / 1024
    };
    let is_rows = std::env::var("VX_SHAPE").unwrap() == "rows";
    let mut stage = new_app();
    stage.compare = compare;
    let (steps, each) = (2_000, stage.limits.bytes_of_the_owner / 2_000 - 300);
    let row = "<li><a href=\"/task?id=12\">Count the chairs</a> <span class=\"due\">Sat 2 Jan</span></li>";
    let rows = |bytes: usize| format!("<ul>{}</ul>", row.repeat(bytes / row.len()));
    let sheet = "<link rel=\"stylesheet\" href=\"/app.css\">";
    let main = if is_rows {
        rows(each)
    } else {
        format!("{sheet}{}", rows(each / 4))
    };
    stage.all("GET /form", html(&main));
    stage.all(
        "GET /app.css",
        css(".due { color: red; }\n".repeat(each * 3 / 4 / 21)),
    );
    if std::env::var("VX_SILENT").is_ok() {
        stage.all("GET /silent", html("fine"));
        stage.at(
            B_PLUS,
            "GET /silent",
            with_status(502, "We could not load this page"),
        );
        stage.owner_checks = vec![check(&[("pupil-1", json!([{"open": "/silent"}]))])];
    } else {
        stage.owner_checks = vec![];
    }
    let opens = vec![json!({"open": "/form"}); 50];
    let journeys = (0..(steps - 1) / 50)
        .map(|number| journey(&format!("day-{number}"), &[("pupil-1", json!(opens))]));
    stage.app.journeys = journeys.collect();
    let before = most("VmHWM");
    let input = stage.tries_twice().unwrap();
    let recorded = most("VmHWM");
    let bytes = |run: &yours_updates::compare::Run| -> usize {
        let steps = run.steps.values();
        steps
            .map(|step| {
                let page = step.page.as_ref().map_or(0, |page| page.body.len());
                page + step.styles.values().map(Vec::len).sum::<usize>()
            })
            .sum()
    };
    let mib = bytes(&input.a) / 1024 / 1024;
    let says = stage.recorder().judges_itself(&input);
    println!(
        "{} steps, {mib} MiB a world, {:?}: before {before} MiB, recorded {recorded} MiB, judged {} MiB, {says:?}",
        input.steps.len(),
        input.a.state,
        most("VmHWM"),
    );
}
