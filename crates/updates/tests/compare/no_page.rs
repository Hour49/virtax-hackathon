//! Steps whose page nobody can read, or that ended without one.

use crate::support::Said::{Failed, Same, Unsure};
use crate::support::*;

const SILENT: Said = Unsure(Gap::SilentVersion);

/// What goes wrong with a step, what it means if another world has it too, and what if only the version has it.
type Trouble<'a> = (&'a dyn Fn(&mut RecordedStep), Gap, Said);

/// Read as text, a broken byte becomes the character that stands for one, and two pages look the same. If
/// only the version has such a page, the AI has to hear it. If another world has one too, nobody knows what
/// is right, also if the trouble is another one there. The same if there is no page at all, but a silence can
/// be a hiccup, so the first one is no fault.
#[test]
fn a_page_that_nobody_can_read_is_never_the_same() {
    let right = page("<p>A\u{fffd}</p>");
    let at = right.find('\u{fffd}').unwrap();
    let mut broken = right.clone().into_bytes();
    broken.splice(at..at + 3, [0xff]);
    let large = page(&"x".repeat(600 * 1024)).into_bytes();
    let right = worlds(&right, &right, &right, &right);
    assert_eq!(said(&right), Same);
    let troubles: [Trouble; 4] = [
        (
            &|step| shown(step).body = large.clone(),
            Gap::TooMuch,
            Failed(Fault::TooMuch),
        ),
        (
            &|step| shown(step).body = broken.clone(),
            Gap::Unreadable,
            Failed(Fault::Unreadable),
        ),
        (
            &|step| without_page(step, NoPage::NotShown),
            Gap::NotShown,
            Failed(Fault::NotShown),
        ),
        (
            &|step| without_page(step, NoPage::NoAnswer),
            Gap::NoAnswer,
            SILENT,
        ),
    ];
    for (spoil, gap, alone) in &troubles {
        let mut version = right.clone();
        spoil(first(&mut version.b_plus));
        assert_eq!(said(&version), *alone);
        for world in 0..4 {
            let mut other = right.clone();
            spoil(first(five(&mut other)[world]));
            assert_eq!(said(&other), Unsure(*gap), "{world}");
            for (spoil, another, _) in &troubles {
                let mut both = other.clone();
                spoil(first(&mut both.b_plus));
                assert_eq!(said(&both), Unsure(*gap.max(another)), "{world}");
            }
        }
        let mut everywhere = right.clone();
        for run in five(&mut everywhere) {
            spoil(first(run));
        }
        assert_eq!(said(&everywhere), Unsure(*gap));
    }
}

/// The app saves a task. The wish reads the work of a pupil and saves two ticks.
fn saves() -> CompareInput {
    let with_the_wish = || {
        let work = operation(Read, "submissions.list", &["pupil-1"]);
        vec![work, task("A"), tick("1"), tick("2")]
    };
    let app = || vec![task("A")];
    operations([app(), with_the_wish(), app(), with_the_wish()])
}

/// What was recorded has happened. What is missing could still have come, so it proves nothing.
#[test]
fn a_silent_step_proves_only_what_was_recorded() {
    let begun = |more: &[DataOperation]| [&[task("A"), tick("1")][..], more].concat();
    for (name, recorded, verdict) in [
        ("nothing", vec![], SILENT),
        ("the first ones", begun(&[]), SILENT),
        ("all saves", begun(&[tick("2")]), SILENT),
        ("one twice", begun(&[tick("1")]), Failed(Fault::Saves)),
        (
            "one more",
            begun(&[tick("2"), tick("3")]),
            Failed(Fault::Saves),
        ),
        (
            "one was left out",
            vec![task("A"), tick("2")],
            Failed(Fault::Saves),
        ),
        (
            "for another person",
            vec![task("A"), for_another(tick("1"))],
            Failed(Fault::Saves),
        ),
        (
            "the work of another pupil",
            vec![operation(Read, "submissions.list", &["pupil-2"])],
            Failed(Fault::Reads),
        ),
        // The whole of it could still have come.
        (
            "a part of the work",
            vec![in_class(
                operation(Read, "submissions.list", &["pupil-1"]),
                "class-7a",
            )],
            SILENT,
        ),
    ] {
        let mut input = saves();
        let step = first(&mut input.b_plus);
        step.operations = recorded;
        without_page(step, NoPage::NoAnswer);
        assert_eq!(said(&input), verdict, "{name}");
    }
}

/// Otherwise a right version would fail because another world has recorded too little.
#[test]
fn a_world_without_a_page_is_no_measure_for_saves() {
    for (why, gap) in [
        (NoPage::NotShown, Gap::NotShown),
        (NoPage::NoAnswer, Gap::NoAnswer),
    ] {
        for world in 0..4 {
            let mut input = saves();
            let step = first(five(&mut input)[world]);
            step.operations.clear();
            without_page(step, why);
            assert_eq!(said(&input), Unsure(gap), "{world}");
        }
    }
}

/// Nobody knows what a silent step saved, so the pages after it can differ for that reason alone, whoever opens
/// them. An answer that is only not shown leaves no such doubt.
#[test]
fn nothing_counts_after_a_silent_step() {
    let fault = || ("pupil-2", mains("A", "A", "A", "B"));
    for world in 0..5 {
        let of_version = world == 4;
        let without = |why| {
            let mut step = touched();
            without_page(first(five(&mut step)[world]), why);
            ("pupil-1", step)
        };
        let silent = || without(NoPage::NoAnswer);
        let gap = if of_version {
            Gap::SilentVersion
        } else {
            Gap::NoAnswer
        };
        let after = said(&journey(vec![silent(), fault()]));
        assert_eq!(after, Unsure(gap), "{world}");
        let before = said(&journey(vec![fault(), silent()]));
        assert_eq!(before, Failed(Fault::Content), "{world}");

        let known = if of_version {
            Fault::NotShown
        } else {
            Fault::Content
        };
        let after = said(&journey(vec![without(NoPage::NotShown), fault()]));
        assert_eq!(after, Failed(known), "{world}");
    }
}

/// The whole update counts the silences of the version, and it only sees the one that is named.
#[test]
fn the_silence_of_the_version_is_named_with_its_step() {
    let mut silent = touched();
    without_page(first(&mut silent.b_plus), NoPage::NoAnswer);
    let mut controls_differ = touched();
    first(&mut controls_differ.a2).possible = false;
    let mut unreadable = touched();
    shown(first(&mut unreadable.a)).body = vec![0xff];
    let steps = [controls_differ, unreadable, silent.clone(), touched()];
    let mut input = journey(steps.map(|step| ("pupil-1", step)).into());
    input.locked_check = LockedCheck::Unknown;
    // The recorder may stop the run there.
    input.b_plus.steps.remove(&key(4, "pupil-1"));
    for state in [RunState::Complete, RunState::CutOff] {
        input.b_plus.state = state;
        assert_eq!(said(&input), SILENT);
        let Verdict::Unsure(why) = compare(&input).overall else {
            panic!("it is not unsure")
        };
        assert_eq!(why.step, Some(key(3, "pupil-1")));
    }
    // A world that was never asked could have been silent too.
    for world in 0..4 {
        let mut input = silent.clone();
        let runs = five(&mut input);
        runs[world].state = RunState::CutOff;
        runs[world].steps.clear();
        assert_eq!(said(&input), Unsure(Gap::CutOffRun), "{world}");
    }
}

fn answers(of: [u16; 5]) -> CompareInput {
    let mut input = touched();
    for (run, status) in five(&mut input).into_iter().zip(of) {
        let step = first(run);
        if status != 200 {
            shown(step).body = page("Sorry").into();
            step.operations.clear();
        }
        shown(step).status = status;
    }
    input
}

/// The app says 502 when our doorman gave up, and nobody can tell that from a broken version. If the old app has an
/// error there too, it is a page like any other.
#[test]
fn an_error_page_of_one_world_is_a_silence() {
    let unknown = Unsure(Gap::NoAnswer);
    let wrong = Failed(Fault::Status);
    for error in [502, 503, 504] {
        for (of, says) in [
            ([200, 200, 200, 200, error], SILENT),
            ([404, 404, 200, 404, error], SILENT),
            // The wish repairs a page, and the version doesn't.
            ([error, error, 200, error, error], SILENT),
            ([error, 200, 200, 200, 200], unknown),
            ([200, error, 200, 200, 200], unknown),
            ([200, 200, error, 200, 200], unknown),
            ([200, 200, 200, error, 200], unknown),
            ([200, 200, 200, error, 404], unknown),
            // The version hides an error that the app has everywhere.
            ([error, error, error, error, 200], wrong),
            ([error, error, error, error, 404], wrong),
        ] {
            assert_eq!(said(&answers(of)), says, "{of:?}");
        }
        assert_eq!(
            said(&set(untouched(), [error; 4], |step, to| shown(step).status = to)),
            Same
        );
    }
    for error in [500, 501, 505] {
        assert_eq!(
            said(&answers([200, 200, 200, 200, error])),
            wrong,
            "{error}"
        );
    }
}

/// As after a step without an answer. And the place has a name, or two rounds could not end in the same one.
#[test]
fn nothing_counts_after_an_error_page_that_is_a_silence() {
    let steps = vec![
        ("pupil-1", touched()),
        ("pupil-1", answers([200, 200, 200, 200, 502])),
        ("pupil-2", mains("A", "A", "A", "B")),
    ];
    let input = journey(steps);
    assert_eq!(said(&input), SILENT);
    let Verdict::Unsure(why) = compare(&input).overall else {
        panic!("it is not unsure")
    };
    assert_eq!(why.step, Some(key(2, "pupil-1")));
}
