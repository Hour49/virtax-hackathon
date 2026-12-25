//! The program behind the page "End our server" (spec 09): what it says about an end at every place of an update,
//! with the rule that pauses saves and without it.
#![allow(
    dead_code,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

mod ends;
#[path = "../run/held.rs"]
mod held;
#[path = "../run/held_fleet.rs"]
mod held_fleet;
#[path = "../run/outside.rs"]
mod outside;
#[path = "../run/stage.rs"]
mod stage;
#[path = "../run/turnstile.rs"]
mod turnstile;

use ends::{Usage, answer};
use serde_json::{Value, json};
use stage::{GOOD, Program, Stage, a_wish};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use yours_core::ports::platform::{Networks, Tag};
use yours_testkit::build::operation;
use yours_testkit::run;

const THREADS: usize = 6;
/// Somebody saves at so many places before the end, and after the restart.
const NEAR: usize = 60;
const WHENS: [&str; 9] = [
    "before",
    "after",
    "step-before",
    "step-started",
    "step-acted",
    "step-recorded",
    "undo-before",
    "undo-acted",
    "undo-recorded",
];

fn looks(_: usize, stage: &Stage, program: &Program) {
    ends::check(stage, program);
}

fn says(words: &[&str]) -> Result<Vec<Value>, Usage> {
    let mut lines = vec![];
    answer(words, &looks, &mut |line| {
        assert!(!line.contains('\n'), "one line at a time: {line}");
        lines.push(serde_json::from_str(&line).unwrap());
    })?;
    Ok(lines)
}

fn at(place: usize, rule: &[&str]) -> Value {
    let place = place.to_string();
    let mut lines = says(&[&["at", place.as_str()], rule].concat()).unwrap();
    assert_eq!(lines.len(), 1);
    lines.remove(0)
}

#[derive(Debug, Clone, PartialEq)]
struct End {
    place: usize,
    how: String,
    answered: usize,
    lost: usize,
}

fn end(line: &Value) -> End {
    let number = |at: usize| usize::try_from(line[at].as_u64().unwrap()).unwrap();
    assert_eq!(line.as_array().unwrap().len(), 4, "{line}");
    End {
        place: number(0),
        how: line[1].as_str().unwrap().to_owned(),
        answered: number(2),
        lost: number(3),
    }
}

/// An end at every place. Each thread takes every sixth one.
fn sweep(rule: &[&str]) -> Vec<End> {
    let step = THREADS.to_string();
    let mut ends: Vec<End> = std::thread::scope(|threads| {
        let each = (1..=THREADS).map(|first| {
            let (first, step) = (first.to_string(), step.as_str());
            threads.spawn(move || says(&[&["from", first.as_str(), step], rule].concat()).unwrap())
        });
        let each: Vec<_> = each.collect();
        let lines = each.into_iter().flat_map(|one| one.join().unwrap());
        lines.map(|line| end(&line)).collect()
    });
    ends.sort_by_key(|end| end.place);
    ends
}

static PLACES: LazyLock<Vec<(String, String)>> = LazyLock::new(|| {
    let lines = says(&["places"]).unwrap();
    let text = |value: &Value| value.as_str().unwrap().to_owned();
    for (number, line) in (1..).zip(&lines) {
        assert_eq!(line[0], json!(number), "a gap in the numbers");
        assert_eq!(line.as_array().unwrap().len(), 3, "{line}");
    }
    lines
        .iter()
        .map(|line| (text(&line[1]), text(&line[2])))
        .collect()
});
static WITH_THE_RULE: LazyLock<Vec<End>> = LazyLock::new(|| sweep(&[]));
static WITHOUT_IT: LazyLock<Vec<End>> = LazyLock::new(|| sweep(&["off"]));

/// The last place with this name.
fn last(when: &str, what: &str) -> usize {
    let is_it = |place: &(String, String)| place.0 == when && place.1 == what;
    let found = PLACES.iter().rposition(is_it);
    found.unwrap_or_else(|| panic!("no place {when} {what}")) + 1
}

/// The call that decides. An end here is the last one that leaves the old release.
fn before_the_switch() -> usize {
    last("before", "switch")
}

/// The last old version is tested, and that is stored. Then the update stores that the tests are over.
fn first_after_the_tests() -> usize {
    let tested = last("after", "test");
    let is_stored = |place: &(String, String)| place.0 == "after" && place.1 == "replace_update";
    let after = PLACES.iter().zip(1..).skip(tested);
    let mut stored = after.filter(|(place, _)| is_stored(place));
    stored.nth(1).unwrap().1
}

#[test]
fn every_place_has_a_name() {
    assert!(PLACES.len() > 100, "{} places", PLACES.len());
    for (when, what) in &*PLACES {
        assert!(WHENS.contains(&when.as_str()), "{when}");
        assert!(!what.is_empty());
    }
    let steps = [
        "begin",
        "hold pages",
        "pause saves",
        "write down open yeses",
        "take the point",
        "wait for the point",
        "change the database",
        "switch",
        "let saves in",
        "let pages in and clear up",
    ];
    for step in steps {
        for when in ["step-before", "step-started", "step-acted", "step-recorded"] {
            last(when, step);
        }
    }
    assert!(!PLACES.iter().any(|(when, _)| when.starts_with("undo")));
    assert_eq!(last("after", "switch"), before_the_switch() + 1);
}

#[test]
fn it_ends_at_every_place() {
    for ends in [&*WITH_THE_RULE, &*WITHOUT_IT] {
        let places: Vec<_> = ends.iter().map(|end| end.place).collect();
        assert_eq!(places, (1..=PLACES.len()).collect::<Vec<_>>());
    }
}

#[test]
fn no_answered_save_is_lost_at_any_place() {
    for end in &*WITH_THE_RULE {
        assert_eq!(end.lost, 0, "{end:?}");
        assert!(end.answered > 0, "nobody could save: {end:?}");
    }
}

#[test]
fn only_the_database_decides_which_release_is_live() {
    let mut order: Vec<&str> = WITH_THE_RULE.iter().map(|end| end.how.as_str()).collect();
    order.dedup();
    // Cut off in the copy or the tests, the update goes on after the restart. Cut off in the switch, it goes back.
    assert_eq!(order, ["none", "new", "old", "new"]);
    let how = |place: usize| WITH_THE_RULE[place - 1].how.as_str();
    assert_eq!(how(last("step-recorded", "begin")), "old");
    assert_eq!(how(before_the_switch()), "old");
    // It has happened, and the program never heard so.
    assert_eq!(how(before_the_switch() + 1), "new");
    assert_eq!(how(PLACES.len()), "new");
}

#[test]
fn without_the_rule_saves_are_lost_and_only_where_it_goes_back() {
    let snapshot = last("after", "capture");
    let lost: Vec<_> = WITHOUT_IT.iter().filter(|end| end.lost > 0).collect();
    assert!(!lost.is_empty(), "the rule does nothing here");
    for end in &lost {
        assert_eq!(end.how, "old", "{end:?}");
        assert!(end.place > snapshot, "{end:?}");
        assert!(end.place <= before_the_switch(), "{end:?}");
    }
    let worst = &WITHOUT_IT[before_the_switch() - 1];
    assert!(worst.lost > 1, "{worst:?}");
    // The rule changes who can save, and not how an update ends.
    let how = |ends: &[End]| ends.iter().map(|end| end.how.clone()).collect::<Vec<_>>();
    assert_eq!(how(&WITH_THE_RULE), how(&WITHOUT_IT));
    let answered = |ends: &[End]| ends.iter().map(|end| end.answered).sum::<usize>();
    assert!(answered(&WITHOUT_IT) > answered(&WITH_THE_RULE));
}

#[test]
fn an_end_just_before_the_switch_is_told_in_full() {
    let place = before_the_switch();
    let story = at(place, &[]);
    assert_eq!(story["place"], json!(place));
    assert_eq!(
        (&story["when"], &story["what"]),
        (&json!("before"), &json!("switch"))
    );

    let old = json!([
        ["pupil-3", "fits", "release-1"],
        ["pupil-1", "rebuilt", "release-1"],
        ["pupil-2", "stays", "release-1"]
    ]);
    let died = &story["died"];
    assert_eq!(died["release"], "release-1");
    assert_eq!(died["half_done"].as_array().unwrap().len(), 1, "{died}");
    let after = &story["after"];
    assert_eq!(after["release"], "release-1");
    assert_eq!(after["people"], old);
    assert_eq!(after["half_done"], json!([]));
    assert_eq!(after["test_worlds"], json!(0));
    let count = |what: &Value| what["snapshots"].as_u64().unwrap();
    assert!(count(died) > count(after), "{died} {after}");
    assert!(after["machines"].as_u64().unwrap() > 0);

    let repair = story["repair"].as_array().unwrap();
    assert!(repair.contains(&json!(["after", "go_back"])), "{repair:?}");
    assert!(repair.contains(&json!(["undo-recorded", "change the database"])));
    let saves = &story["saves"];
    // Whoever saves during the tests changes the places after it, so here they begin when the tests are over.
    let since_the_tests = place + 1 - first_after_the_tests();
    let near = NEAR.min(since_the_tests) + NEAR.min(repair.len());
    assert_eq!(saves["tried"], json!(near));
    assert!(
        saves["answered"].as_u64() < saves["tried"].as_u64(),
        "nobody had to wait"
    );
    assert_eq!(saves["lost"], json!([]));
}

#[test]
fn an_end_just_after_the_switch_goes_on() {
    let story = at(before_the_switch() + 1, &[]);
    assert_eq!(story["died"]["release"], "release-2");
    let after = &story["after"];
    assert_eq!(after["release"], "release-2");
    let people = json!([
        ["pupil-3", "fits", "release-2"],
        ["pupil-1", "rebuilt", "release-2"],
        ["pupil-2", "stays", "release-1"]
    ]);
    assert_eq!(after["people"], people);
    let repair = story["repair"].as_array().unwrap();
    assert!(!repair.contains(&json!(["after", "go_back"])), "{repair:?}");
    assert!(repair.contains(&json!(["step-recorded", "let saves in"])));
}

#[test]
fn a_lost_save_has_its_place_and_its_person() {
    let place = before_the_switch();
    let story = at(place, &["off"]);
    let lost = story["saves"]["lost"].as_array().unwrap();
    assert_eq!(lost.len(), WITHOUT_IT[place - 1].lost);
    // Without the rule every save gets an answer. A save still gets into the snapshot until that is ready. So all of them
    // are lost from then on until the repair has put it back, and no other. The places after the restart count on.
    assert_eq!(story["saves"]["answered"], story["saves"]["tried"]);
    let snapshot = last("before", "ready");
    let repair = story["repair"].as_array().unwrap();
    let back = repair
        .iter()
        .position(|one| *one == json!(["after", "go_back"]));
    let mut places = vec![];
    for one in lost {
        places.push(usize::try_from(one[0].as_u64().unwrap()).unwrap());
        assert!(["pupil-1", "pupil-2", "pupil-3"].contains(&one[1].as_str().unwrap()));
    }
    let expected: Vec<_> = (snapshot + 1..=place + back.unwrap()).collect();
    assert_eq!(places, expected);
    assert!(snapshot < place, "nothing is lost before the end");
}

#[test]
fn a_story_and_its_short_line_say_the_same() {
    for (rule, ends) in [(&[][..], &*WITH_THE_RULE), (&["off"][..], &*WITHOUT_IT)] {
        for end in ends.iter().step_by(37) {
            let story = at(end.place, rule);
            assert_eq!(story["how"], json!(end.how), "{end:?}");
            assert_eq!(story["saves"]["answered"], json!(end.answered));
            assert_eq!(story["saves"]["lost"].as_array().unwrap().len(), end.lost);
            let (when, what) = &PLACES[end.place - 1];
            assert_eq!(
                (&story["when"], &story["what"]),
                (&json!(when), &json!(what))
            );
        }
    }
}

/// The switched-off rule belongs to one school. Another one that runs at the same time keeps it.
#[test]
fn two_schools_at_the_same_time_have_their_own_rules() {
    let place = before_the_switch();
    let expected = [at(place, &[]), at(place, &["off"])];
    std::thread::scope(|threads| {
        for number in 0..THREADS {
            let expected = &expected;
            threads.spawn(move || {
                for round in 0..5 {
                    let is_off = (number + round) % 2;
                    let rule: &[&str] = if is_off == 1 { &["off"] } else { &[] };
                    assert_eq!(at(place, rule), expected[is_off]);
                }
            });
        }
    });
}

#[test]
fn from_takes_each_place_of_its_steps() {
    let ends: Vec<_> = says(&["from", "5", "50"])
        .unwrap()
        .iter()
        .map(end)
        .collect();
    let expected: Vec<_> = WITH_THE_RULE.iter().skip(4).step_by(50).cloned().collect();
    assert_eq!(ends, expected);
}

#[test]
fn after_the_last_place_there_is_nothing() {
    let next = (PLACES.len() + 1).to_string();
    assert_eq!(says(&["at", &next]), Ok(vec![Value::Null]));
    assert_eq!(says(&["from", &next, "1"]), Ok(vec![]));
}

#[test]
fn other_words_are_no_command() {
    let wrong: [&[&str]; 14] = [
        &[],
        &["off"],
        &["help"],
        &["places", "3"],
        &["places", "off", "off"],
        &["at"],
        &["at", "off"],
        &["at", "0"],
        &["at", "-1"],
        &["at", "seven"],
        &["at", "7", "on"],
        &["from", "1"],
        &["from", "1", "0"],
        &["from", "1", "1", "1"],
    ];
    for words in wrong {
        let mut lines = 0;
        let said = answer(words, &looks, &mut |_| lines += 1);
        assert_eq!(said, Err(Usage), "{words:?}");
        assert_eq!(lines, 0, "{words:?}");
    }
}

/// Something that nobody knows is left on the platform. If the program did not look, it would say that all is well.
#[test]
fn the_checks_of_the_crash_tests_look_too() {
    let stage = Stage::new(&[a_wish("fits", &["pupil-3"], &[GOOD], None)]);
    let program = stage.updates();
    ends::check(&stage, &program);
    let tag = Tag {
        operation: operation("nobody-knows-it"),
        step: 0,
    };
    run(Networks::create(&*stage.platform, &tag)).unwrap();
    let looks = catch_unwind(AssertUnwindSafe(|| ends::check(&stage, &program)));
    assert!(looks.is_err(), "nobody noticed the network that was left");
}

/// A check that fails ends the program before it says anything about that place.
#[test]
fn a_place_whose_check_fails_has_no_line() {
    let said = |words: &[&str], bad: usize| {
        let look = |place, _: &Stage, _: &Program| assert!(place != bad, "planted");
        let mut lines = vec![];
        let ended = catch_unwind(AssertUnwindSafe(|| {
            answer(words, &look, &mut |line| {
                lines.push(serde_json::from_str::<Value>(&line).unwrap()[0].clone());
            })
        }));
        assert!(ended.is_err(), "nobody looked: {words:?}");
        lines
    };
    for rule in [&[][..], &["off"][..]] {
        assert_eq!(said(&[&["at", "5"], rule].concat(), 5), [json!(null); 0]);
        assert_eq!(said(&[&["from", "1", "2"], rule].concat(), 7), [1, 3, 5]);
    }
    // The program behind the page looks with the checks of the crash tests.
    let program = include_str!("show/main.rs");
    assert!(program.contains("|_, stage, program| ends::check(stage, program)"));
}

fn rust_files(folder: &Path, found: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            rust_files(&path, found);
        } else if path.extension().is_some_and(|end| end == "rs") {
            found.push(path);
        }
    }
}

/// The rule can be switched off in the fake only, and nothing that we ship asks for it.
#[test]
fn nothing_that_we_ship_can_switch_the_rule_off() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let (mut files, mut packages) = (vec![], 0);
    for group in ["apps", "crates", "crates/adapters"] {
        for package in std::fs::read_dir(root.join(group)).unwrap() {
            let source = package.unwrap().path().join("src");
            if source.is_dir() && !source.ends_with("testkit/src") {
                packages += 1;
                rust_files(&source, &mut files);
            }
        }
    }
    assert!(
        packages > 10 && files.len() > 100,
        "{packages} {}",
        files.len()
    );
    for file in files {
        let text = std::fs::read_to_string(&file).unwrap();
        assert!(!text.contains("ThroughThePause"), "{}", file.display());
    }
    let fake = std::fs::read_to_string(root.join("crates/testkit/src/live.rs")).unwrap();
    assert!(fake.contains("ThroughThePause"));
    assert!(
        !fake.contains("static "),
        "a switch for every school at once"
    );
}
