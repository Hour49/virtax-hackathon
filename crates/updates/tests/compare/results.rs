//! The verdict for the whole version, and what has to be there before anything counts as the same.

use crate::support::Said::{Failed, Person, Same, Unsure};
use crate::support::*;
use std::collections::BTreeMap;

const DIFFERENT: Said = Person(Look::LooksDifferent);

/// Nobody can read the page of the new app.
fn unreadable() -> CompareInput {
    let mut input = touched();
    shown(first(&mut input.b)).body = vec![0xff];
    input
}

/// Only the version has this page.
fn only_the_version_has(body: Vec<u8>) -> CompareInput {
    let mut input = touched();
    shown(first(&mut input.b_plus)).body = body;
    input
}

fn too_much() -> Vec<u8> {
    vec![b' '; 4 << 20]
}

/// Failed counts most, then unsure, then a person, then the same.
#[test]
fn the_worst_step_counts() {
    let from_best_to_worst = [
        (untouched(), Same),
        (looks_different(), DIFFERENT),
        (unreadable(), Unsure(Gap::Unreadable)),
        (mains("A", "A", "A", "B"), Failed(Fault::Content)),
    ];
    let mut steps = vec![];
    for (step, verdict) in from_best_to_worst {
        steps.push(("pupil-1", step));
        assert_eq!(said(&journey(steps.clone())), verdict);
        let back = steps.iter().rev().cloned().collect();
        assert_eq!(said(&journey(back)), verdict);
    }
}

/// The owner may only be asked when everything else fits. A yes would settle it all.
#[test]
fn nothing_hides_behind_a_page_that_looks_different() {
    let tick = [vec![], vec![tick("1")], vec![], vec![]];
    let read = [vec![], vec![], vec![], vec![operation(Read, "me.get", &[])]];
    let put = |step: &mut RecordedStep, operations| step.operations = operations;
    let status = |step: &mut RecordedStep, status| shown(step).status = status;
    for (input, verdict) in [
        (
            set(looks_different(), tick.clone(), put),
            Failed(Fault::Saves),
        ),
        (set(looks_different(), read, put), Failed(Fault::Reads)),
        (
            set(looks_different(), [200, 200, 200, 500], status),
            Failed(Fault::Status),
        ),
        (set(unreadable(), tick, put), Failed(Fault::Saves)),
        (
            CompareInput {
                locked_check: LockedCheck::Unknown,
                ..looks_different()
            },
            Unsure(Gap::CheckUnknown),
        ),
    ] {
        assert_eq!(said(&input), verdict);
    }
}

#[test]
fn what_is_missing_is_never_the_same() {
    for world in 0..5 {
        let after = |change: &dyn Fn(&mut Run)| {
            let mut input = touched();
            change(five(&mut input)[world]);
            said(&input)
        };
        assert_eq!(
            after(&|run| run.state = RunState::Missing),
            Unsure(Gap::MissingRun)
        );
        assert_eq!(
            after(&|run| run.state = RunState::CutOff),
            Unsure(Gap::CutOffRun)
        );
        assert_eq!(after(&|run| run.steps.clear()), Unsure(Gap::MissingStep));
        // As they really look: with no steps, or only the first ones.
        for (state, gap) in [
            (RunState::Missing, Gap::MissingRun),
            (RunState::CutOff, Gap::CutOffRun),
            (RunState::Full, Gap::FullRun),
        ] {
            let without_steps = after(&|run| {
                run.state = state;
                run.steps.clear();
            });
            assert_eq!(without_steps, Unsure(gap));
        }
        // Somebody else's page is not the one we wanted.
        let of_another = after(&|run| {
            let step = first(run).clone();
            run.steps = BTreeMap::from([(key(1, "pupil-2"), step)]);
        });
        assert_eq!(of_another, Unsure(Gap::MissingStep));
        // Nobody planned this step, so nobody would look at it.
        let one_more = after(&|run| {
            let step = first(run).clone();
            run.steps.insert(key(2, "pupil-1"), step);
        });
        assert_eq!(one_more, Unsure(Gap::MissingStep));
    }
    assert_eq!(said(&journey(vec![])), Unsure(Gap::NothingToCompare));
}

/// Whichever run it was.
#[test]
fn a_fault_that_we_saw_counts_in_a_run_that_was_cut_off() {
    let cut_off = |step: &CompareInput, world: usize, steps_left: usize| {
        let mut input = journey(vec![("pupil-1", step.clone()), ("pupil-1", touched())]);
        let runs = five(&mut input);
        runs[world].state = RunState::CutOff;
        while runs[world].steps.len() > steps_left {
            runs[world].steps.pop_last();
        }
        said(&input)
    };
    let large = only_the_version_has(too_much());
    for world in 0..5 {
        let content = cut_off(&mains("A", "A", "A", "B"), world, 1);
        assert_eq!(content, Failed(Fault::Content), "{world}");
        assert_eq!(cut_off(&large, world, 1), Failed(Fault::TooMuch), "{world}");
        // Its page could be too much as well.
        assert_eq!(cut_off(&large, world, 0), Unsure(Gap::CutOffRun), "{world}");
    }
}

/// Also when no journey shows the wish.
#[test]
fn the_check_counts_for_the_whole_version() {
    for (locked_check, verdict) in [
        (LockedCheck::Passed, Same),
        (LockedCheck::Failed, Failed(Fault::CheckFailed)),
        (LockedCheck::Unknown, Unsure(Gap::CheckUnknown)),
    ] {
        for input in [touched(), untouched()] {
            assert_eq!(
                said(&CompareInput {
                    locked_check,
                    ..input
                }),
                verdict
            );
        }
    }
}

/// The same difference as in the old app: what the wish doesn't change is as in the new app, and what it
/// changes is as in the old version. In all 16 ways.
#[test]
fn a_step_is_possible_or_not_as_before() {
    for bits in 0..16 {
        let of = [8, 4, 2, 1].map(|bit| bits & bit != 0);
        let [a, a_plus, b, b_plus] = of;
        let right = if a == a_plus { b } else { a_plus };
        let input = set(untouched(), of, |step, possible| step.possible = possible);
        let verdict = if b_plus == right {
            Same
        } else {
            Failed(Fault::Way)
        };
        assert_eq!(said(&input), verdict, "{of:?}");
    }
}

#[test]
fn a_status_is_as_before() {
    for (name, of, right) in [
        ("an error", [200, 200, 200, 500], false),
        ("the wish adds a page", [404, 200, 404, 200], true),
        ("it is gone", [404, 200, 404, 404], false),
        ("now the app has it too", [404, 200, 200, 200], true),
        ("the release takes a page away", [200, 200, 404, 404], true),
        ("the version still has it", [200, 200, 404, 200], false),
        ("another error", [404, 404, 404, 500], false),
        ("not allowed, and not missing", [404, 404, 404, 403], false),
    ] {
        let input = set(untouched(), of, |step, status| shown(step).status = status);
        let verdict = if right { Same } else { Failed(Fault::Status) };
        assert_eq!(said(&input), verdict, "{name}");
    }
}

/// An error page has other words too, and a step that can't be done saves nothing. The AI has to hear the
/// reason and not what came of it.
#[test]
fn the_reason_counts_more_than_what_came_of_it() {
    let input = operations([(); 4].map(|()| vec![tick("1")]));
    let mut input = set(input, [200, 200, 200, 500], |step, status| {
        shown(step).status = status
    });
    let version = first(&mut input.b_plus);
    shown(version).body = page("Sorry").into();
    version.operations.clear();
    assert_eq!(said(&input), Failed(Fault::Status));
    first(&mut input.b_plus).possible = false;
    assert_eq!(said(&input), Failed(Fault::Way));
    // Without a page that somebody can read, there is no link for the next step either.
    let mut not_shown = touched();
    without_page(first(&mut not_shown.b_plus), NoPage::NotShown);
    for (step, fault) in [
        (only_the_version_has(vec![0xff]), Fault::Unreadable),
        (only_the_version_has(too_much()), Fault::TooMuch),
        (not_shown, Fault::NotShown),
    ] {
        let steps = vec![("pupil-1", step), ("pupil-1", input.clone())];
        assert_eq!(said(&journey(steps)), Failed(fault));
    }
}

#[test]
fn headers_are_as_before() {
    for (of, right) in [
        (["", "", "", "bob=2"], false),
        (["", "", "a=1", "a=1"], true),
        (["", "", "a=1", ""], false),
        (["", "a=1", "", "a=1"], true),
        (["", "a=1", "", ""], false),
    ] {
        let input = set(untouched(), of, |step, cookie| {
            shown(step).headers = vec![("set-cookie".into(), cookie.into())];
        });
        let verdict = if right { Same } else { Failed(Fault::Headers) };
        assert_eq!(said(&input), verdict, "{of:?}");
    }
}

/// Nobody sees these on a page, so the owner can't judge them. Another recording may help. Until then nobody
/// knows if the version is right there, so it doesn't cost the AI one of its tries.
#[test]
fn the_old_app_has_to_do_the_same_twice() {
    let read = || operation(Read, "me.get", &["pupil-1"]);
    type Change = fn(&mut RecordedStep);
    let changes: [(&str, Change); 5] = [
        ("a step that is not possible", |step| step.possible = false),
        ("another status", |step| shown(step).status = 500),
        ("another header", |step| {
            shown(step).headers = vec![("age".into(), "1".into())]
        }),
        ("a save", |step| step.operations = vec![tick("1")]),
        ("a read", |step| {
            step.operations = vec![operation(Read, "me.get", &["pupil-1"])]
        }),
    ];
    for (name, change) in changes {
        let mut input = touched();
        change(first(&mut input.a2));
        assert_eq!(said(&input), Unsure(Gap::ControlsDiffer), "{name}");
        change(first(&mut input.b_plus));
        assert_eq!(said(&input), Unsure(Gap::ControlsDiffer), "{name}");
        // It excuses nothing else.
        let mut input = mains("A", "A", "A", "B");
        change(first(&mut input.a2));
        assert_eq!(said(&input), Failed(Fault::Content), "{name}");
    }
    let mut input = operations([(); 4].map(|()| vec![read()]));
    first(&mut input.a2).operations = vec![read(), read()];
    assert_eq!(said(&input), Same);
}

/// The second visit can't hide behind the first one, and one person not behind another.
#[test]
fn every_visit_of_every_person_counts() {
    let result = compare(&journey(vec![
        ("pupil-1", touched()),
        ("pupil-1", mains("A", "A", "A", "B")),
        ("pupil-2", looks_different()),
    ]));
    let found: Vec<_> = result.steps.values().map(Said::from).collect();
    assert_eq!(found, [Same, Failed(Fault::Content), DIFFERENT]);
}

fn why(verdict: &Verdict) -> (&Option<StepKey>, &Option<String>) {
    match verdict {
        Verdict::Same => panic!("there is no reason"),
        Verdict::NeedsPerson(why) => (&why.step, &why.place),
        Verdict::Unsure(why) => (&why.step, &why.place),
        Verdict::Failed(why) => (&why.step, &why.place),
    }
}

/// It goes to the AI and into the log. The page chose these names, so they can say anything.
#[test]
fn a_reason_says_where_and_nothing_of_the_page() {
    const SECRET: &str = "bob-4729";
    let mut inputs = vec![];
    for wrong in [
        "<p>bob-4729</p>",
        "<bob-4729>A</bob-4729>",
        "<p bob-4729>A</p>",
        "<p id='bob-4729'>A</p>",
        "<p>A</p><!-- bob-4729 -->",
    ] {
        inputs.push(mains("<p>A</p>", "<p>A</p>", "<p>A</p>", wrong));
        inputs.push(mains("<p>A</p>", "<p>A</p><p>B</p>", "<p>A</p>", wrong));
    }
    let mut styled = untouched();
    let file = ("/bob-4729.css".to_owned(), b"p {}".to_vec());
    first(&mut styled.b_plus).styles.extend([file]);
    inputs.push(styled);
    let tasks = || operation(Read, "assignments.list", &[]);
    let of_a_class = vec![in_class(tasks(), "class-7a")];
    inputs.push(operations([vec![], vec![tasks()], vec![], of_a_class]));
    for mut input in inputs {
        first(&mut input.b_plus).address = "/week?of=bob-4729".into();
        let result = compare(&input);
        let (step, place) = why(&result.overall);
        assert_eq!(step, &Some(key(1, "pupil-1")));
        assert!(place.as_ref().is_some_and(|place| !place.is_empty()));
        assert!(!format!("{result:?}").contains(SECRET), "{result:?}");
    }
}

/// We only say so. The owner could not look at such a page either.
#[test]
fn pages_that_no_step_opened_are_listed() {
    let mut input = untouched();
    input.known_pages = ["/assignment", "/messages", "/week"].map(Into::into).into();
    for run in five(&mut input) {
        first(run).address = "/messages".into();
    }
    first(&mut input.b_plus).address = "/assignment?id=5".into();
    let result = compare(&input);
    assert_eq!(
        result.unreached,
        ["/messages", "/week"].map(Into::into).into()
    );
    assert_eq!(result.overall, Verdict::Same);
}
