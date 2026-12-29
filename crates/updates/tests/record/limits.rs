//! So that a hostile version can't keep an update busy, or fill the memory.

use crate::site::*;
use serde_json::{Value, json};
use std::time::Duration;
use yours_core::ports::versions::CheckError;
use yours_testkit::build::person;
use yours_updates::compare::RunState;
use yours_updates::record::Limits;

fn opens(count: usize) -> Value {
    json!(vec![json!({"open": "/"}); count])
}

/// Our own journeys got too long. Nobody hears of it later as a wrong word about a version.
#[test]
fn journeys_that_are_too_long_are_not_begun() {
    for (more, is_over) in [(3, false), (4, true)] {
        let mut stage = stage(opens(2));
        stage.limits.steps = 5;
        stage.app.journeys = vec![
            journey("more", &[("pupil-1", opens(more))]),
            // It is not played, so it doesn't count.
            journey("strangers", &[("parent-1", opens(9))]),
        ];
        let ends = stage.tries();
        if is_over {
            assert!(matches!(ends, Err(CheckError::BadCheck { .. })));
            assert_eq!(stage.seen(), []);
        } else {
            assert_eq!(ends.unwrap().steps.len(), 5);
        }
    }
}

/// Before anything is sent, nobody knows at how many pages the check ends. So each of its steps counts once more for
/// everybody who opens them.
#[test]
fn the_pages_of_the_check_count_too() {
    for (steps, is_over) in [(4, false), (3, true)] {
        let mut stage = stage(opens(2));
        stage.author = Some(person("pupil-3"));
        stage.limits.steps = steps;
        let ends = stage.tries();
        if is_over {
            assert!(matches!(ends, Err(CheckError::BadCheck { .. })));
            assert_eq!(stage.seen(), []);
        } else {
            // Both steps end at the same page.
            assert_eq!(ends.unwrap().steps.len(), 3);
        }
    }
}

/// A slow version is unsure, and its update goes on. The time is looked at before every request: a page can
/// have many slow files.
#[test]
fn no_request_begins_after_the_time() {
    let files: Vec<_> = (0..12)
        .map(|number| format!("<link rel=\"stylesheet\" href=\"/{number}.css\">"))
        .collect();
    for (steps, main) in [(opens(12), String::new()), (opens(1), files.concat())] {
        let mut stage = stage(steps);
        stage.limits.time = Duration::from_secs(650);
        stage.all("GET /", html(&main).takes(100));
        for number in 0..12 {
            stage.all(&format!("GET /{number}.css"), css("").takes(100));
        }
        let input = stage.records();
        assert!(
            stage.seen().iter().all(|seen| seen.at <= 650),
            "{:?}",
            stage.seen().last()
        );
        assert!(stage.seen().len() >= 7, "there was time for these");
        assert!(
            five(&input)
                .iter()
                .all(|run| run.state != RunState::Complete)
        );
    }
}

#[test]
fn a_run_that_is_over_in_time_is_whole() {
    let mut stage = stage(opens(3));
    stage.limits.time = Duration::from_secs(1600);
    stage.all("GET /", html("").takes(100));
    assert!(
        five(&stage.records())
            .iter()
            .all(|run| run.state == RunState::Complete)
    );
}

/// Of one step only the small part is kept, and the others have their own share.
#[test]
fn a_version_that_sends_too_much_is_cut_off_alone() {
    let large = "x".repeat(3_000);
    let with_a_file = "<link rel=\"stylesheet\" href=\"/app.css\">";
    // What nobody can do is written down once more, and takes room each time.
    let mut again = vec![json!({"open": "/"})];
    again.extend(vec![json!({"follow": {"link": "Nothing"}}); 5]);
    for (steps, main, file) in [
        (opens(6), &*large, ""),
        (opens(6), with_a_file, &*large),
        (json!(again), &*large, ""),
    ] {
        let mut stage = stage(steps);
        stage.limits.bytes = 10_000;
        stage.all("GET /", html(""));
        stage.at(B_PLUS, "GET /", html(main));
        stage.at(B_PLUS, "GET /app.css", css(file));
        let input = stage.records();
        assert_eq!(input.b_plus.state, RunState::Full);
        let kept = input.b_plus.steps.values().map(|step| {
            let page = step.page.as_ref().map_or(0, |page| page.body.len());
            page + step.styles.values().map(Vec::len).sum::<usize>()
        });
        assert!(kept.sum::<usize>() <= 10_000);
        assert_eq!(input.b_plus.steps.len(), 3, "as many as there is room for");
        for run in [&input.a, &input.a2, &input.a_plus, &input.b] {
            assert_eq!(run.state, RunState::Complete);
        }
    }
}

/// With a hole in the middle, its later pages would show saves that nobody has compared.
#[test]
fn a_version_that_was_cut_off_is_not_asked_again() {
    let mut stage = stage(json!([{"open": "/"}, {"open": "/large"}, {"open": "/"}]));
    stage.limits.bytes = 10_000;
    stage.all("GET /", html(""));
    stage.all("GET /large", html(""));
    stage.at(B_PLUS, "GET /large", html(&"x".repeat(10_000)));
    let input = stage.records();
    assert_eq!(stage.asked(B_PLUS), ["GET /", "GET /large"]);
    assert_eq!(input.b_plus.steps.len(), 1);
}

/// All of the owner's journeys are played there, and nobody hostile wrote them. So that part has a limit of its own.
#[test]
fn the_plain_new_app_may_have_more_steps_than_a_version() {
    for (more, is_over) in [(9, false), (10, true)] {
        let mut stage = stage(opens(1));
        stage.limits.steps = 5;
        stage.limits.steps_of_the_owner = 11;
        stage.owner_checks = vec![check(&[("pupil-1", opens(2))])];
        stage.app.journeys = vec![journey("more", &[("pupil-1", opens(more))])];
        let ends = stage.tries_twice();
        if is_over {
            let Err(CheckError::BadCheck { why }) = ends else {
                panic!("{ends:?}");
            };
            assert!(why.contains("12 steps") && why.contains("11"), "{why}");
            assert_eq!(stage.seen(), []);
        } else {
            assert_eq!(ends.unwrap().steps.len(), 11);
        }
    }
}

/// Whatever the owner's part may have, a version gets no more than before.
#[test]
fn a_version_never_gets_the_limit_of_the_owner() {
    let limits = Limits::default();
    assert_eq!(limits.steps, 400);
    assert_eq!(limits.time, Duration::from_mins(10));
    assert_eq!(limits.bytes, 32 * 1024 * 1024);
    assert_eq!(limits.steps_of_the_owner, 2_000);
    assert_eq!(limits.bytes_of_the_owner, 64 * 1024 * 1024);
    for (more, is_over) in [(398, false), (399, true)] {
        let mut stage = stage(opens(2));
        // A scene has at most 50 steps.
        let parts = (0..more).step_by(50);
        let journeys = parts.map(|from| {
            let steps = opens(50.min(more - from));
            journey(&format!("more-{from}"), &[("pupil-1", steps)])
        });
        stage.app.journeys = journeys.collect();
        let ends = stage.tries();
        assert_eq!(ends.is_err(), is_over, "{more}");
        if is_over {
            assert!(matches!(ends, Err(CheckError::BadCheck { .. })));
            assert_eq!(stage.seen(), []);
        }
    }
}

/// The pages of an app grow with what people save. The plain new app has more room than a version, and a version has no more
/// than before.
#[test]
fn only_the_plain_new_app_may_have_more_bytes() {
    let with_pages_of = |size| {
        let mut stage = stage(opens(2));
        stage.limits.bytes = 10_000;
        stage.limits.bytes_of_the_owner = 15_000;
        stage.owner_checks = vec![check(&[("pupil-1", opens(2))])];
        stage.all("GET /", html(&"x".repeat(size)));
        stage
    };
    for (size, a_version, the_owner) in [
        (4_000, RunState::Complete, RunState::Complete),
        (6_000, RunState::Full, RunState::Complete),
        (8_000, RunState::Full, RunState::Full),
    ] {
        let input = with_pages_of(size).records();
        assert_eq!(input.b_plus.state, a_version, "{size}");
        let input = with_pages_of(size).tries_twice().unwrap();
        assert_eq!([input.a.state, input.a2.state], [the_owner; 2], "{size}");
    }
}
