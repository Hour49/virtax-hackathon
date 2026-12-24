//! Status, headers, silent steps of another journey, our own wrong lists, and how a place is named.

use crate::support::Said::{Failed, Same, Unsure};
use crate::support::*;
use yours_core::formats::journey::JourneyId;

/// The recorder writes down 200 for a page over the router's limit, because nobody knows its real status.
#[test]
fn the_status_next_to_a_page_that_is_too_much_says_nothing() {
    let mut input = set(untouched(), [404; 4], |step, status| {
        shown(step).status = status
    });
    let new_app = shown(first(&mut input.b));
    new_app.status = 200;
    new_app.body = vec![b' '; 600 * 1024];
    assert_eq!(said(&input), Unsure(Gap::TooMuch));
}

/// The wish changes one header and the release another one, or adds one.
#[test]
fn each_header_is_compared_on_its_own() {
    let old = "a=1 b=1";
    for (new, both, only_the_wish) in [
        ("a=1 b=2", "a=2 b=2", "a=2 b=1"),
        ("a=1 b=1 c=1", "a=2 b=1 c=1", "a=2 b=1"),
        ("a=1", "a=2", "a=2 b=1"),
    ] {
        for (now, verdict) in [
            (both, Same),
            (only_the_wish, Failed(Fault::Headers)),
            (new, Failed(Fault::Headers)),
        ] {
            let input = set(untouched(), [old, "a=2 b=1", new, now], |step, list| {
                let headers = list.split(' ').filter_map(|header| header.split_once('='));
                let headers = headers.map(|(name, value)| (name.into(), value.into()));
                shown(step).headers = headers.collect();
            });
            assert_eq!(said(&input), verdict, "{new}: {now}");
        }
    }
}

/// The order of headers with different names means nothing, whether the wish changes one of them or not. Of two with
/// one name, the order counts.
#[test]
fn headers_can_come_in_another_order() {
    for (a_plus, now, verdict) in [
        ("a=1 b=1 a=2", "b=1 a=1 a=2", Same),
        ("a=1 b=2 a=2", "b=2 a=1 a=2", Same),
        ("a=1 b=1 a=2", "a=2 b=1 a=1", Failed(Fault::Headers)),
        ("a=1 b=1 a=2", "a=1 b=1", Failed(Fault::Headers)),
        ("a=1 b=1 a=2", "a=1 b=1 a=2 c=1", Failed(Fault::Headers)),
    ] {
        let old = "a=1 b=1 a=2";
        let input = set(untouched(), [old, a_plus, old, now], |step, list| {
            let headers = list.split(' ').filter_map(|header| header.split_once('='));
            let headers = headers.map(|(name, value)| (name.into(), value.into()));
            shown(step).headers = headers.collect();
        });
        assert_eq!(said(&input), verdict, "{a_plus}: {now}");
    }
}

/// Every journey starts anew, so a silence in one of them says nothing about another one.
#[test]
fn a_silence_ends_only_its_own_journey() {
    let mut silent = touched();
    without_page(first(&mut silent.b_plus), NoPage::NoAnswer);
    let mut wrong = mains("A", "A", "A", "B");
    let mut input = journey(vec![("pupil-1", silent)]);
    let other = StepKey {
        journey: JourneyId::new("trip").unwrap(),
        ..key(2, "pupil-1")
    };
    for (run, one) in five(&mut input).into_iter().zip(five(&mut wrong)) {
        run.steps.insert(other.clone(), first(one).clone());
    }
    input.steps.insert(other);
    assert_eq!(said(&input), Failed(Fault::Content));
}

/// Of what was missing in several worlds, the step names the same as the whole version.
#[test]
fn a_step_names_the_last_of_several_gaps() {
    let mut input = touched();
    for (run, state) in [
        (&mut input.a, RunState::CutOff),
        (&mut input.b, RunState::Missing),
    ] {
        run.state = state;
        run.steps.clear();
    }
    let result = compare(&input);
    let found: Vec<_> = result.steps.values().map(Said::from).collect();
    assert_eq!(found, [Unsure(Gap::MissingRun)]);
    assert_eq!(said(&input), Unsure(Gap::MissingRun));
}

/// It is about no step, and testing again would not help. A step that says "the same" would be a lie.
#[test]
fn no_step_is_the_same_with_a_wrong_selector() {
    let mut input = journey(vec![("pupil-1", untouched()), ("pupil-1", touched())]);
    input.shared_parts.push("nav[".into());
    let result = compare(&input);
    for verdict in result.steps.values().chain([&result.overall]) {
        let Verdict::Unsure(why) = verdict else {
            panic!("{verdict:?}")
        };
        assert_eq!((why.kind, &why.step), (Gap::BadSelector, &None));
    }
}

/// Only a page that the version showed counts as opened.
#[test]
fn a_known_page_is_opened_by_the_version_and_with_an_answer() {
    let known = ["/assignment", "/messages", "/steps", "/week"];
    let mut input = journey(vec![("pupil-1", untouched()), ("pupil-1", untouched())]);
    input.known_pages = known.map(Into::into).into();
    for run in five(&mut input) {
        first(run).address = "/steps".into();
    }
    let mut version = input.b_plus.steps.values_mut();
    version.next().unwrap().address = "/week#friday".into();
    let last = version.next().unwrap();
    last.address = "/messages".into();
    without_page(last, NoPage::NotShown);
    let unreached = compare(&input).unreached;
    assert_eq!(
        unreached,
        ["/assignment", "/messages", "/steps"]
            .map(Into::into)
            .into()
    );
}

fn place(input: &CompareInput) -> String {
    let place = match compare(input).overall {
        Verdict::Same => None,
        Verdict::NeedsPerson(why) => why.place,
        Verdict::Unsure(why) => why.place,
        Verdict::Failed(why) => why.place,
    };
    place.unwrap()
}

/// The AI reads it, so it has to be right: the nodes are counted as the parser found them, from the outside to
/// the inside, and each part that is compared on its own begins at one.
#[test]
fn a_place_is_the_first_thing_that_is_wrong() {
    // The nodes are `html`, the mark of `head`, `body`, `main`, `p`, `A`, `p` and `B`.
    let of = |main: &str| format!("<main>{main}</main>");
    for (a_plus, b_plus, wrong) in [
        ("<p>A</p><p>B</p>", "<p>A</p><p>C</p>", "node 8"),
        ("<p>A</p><p>B</p>", "<p>A</p><b>B</b>", "node 7"),
        ("<p>A</p><p>B</p>", "<p>A</p>", "node 7"),
        ("<p>A</p><p>B</p>", "<p>A</p><p>B</p><p>C</p>", "node 9"),
        (
            "<p>A</p><p>B</p><i>W</i>",
            "<p>A</p><p>B</p><i>X</i>",
            "node 10",
        ),
        (
            "<p>A</p><p>B</p>",
            "<p>A</p><p>B</p></x>",
            "something that a browser leaves out",
        ),
    ] {
        let a = of("<p>A</p><p>B</p>");
        let input = worlds(&a, &of(a_plus), &a, &of(b_plus));
        assert_eq!(place(&input), wrong, "{b_plus}");
    }
    let menus = |second: &str| format!("<nav>A</nav><nav><b>B</b>{second}</nav>");
    let input = mains(&menus("C"), &menus("C"), &menus("C"), &menus("D"));
    assert_eq!(place(&input), "nav 3, node 4");
    let input = mains("A", "A", "A", "<nav>B</nav>");
    assert_eq!(place(&input), "node 11");
}

#[test]
fn a_place_can_be_a_save_a_read_or_a_line() {
    let read = |name| operation(Read, name, &["pupil-1"]);
    let right = || vec![tick("1"), read("me.get"), tick("2")];
    for (now, wrong) in [
        (vec![tick("1"), read("me.get"), tick("3")], "save 2"),
        (vec![tick("1"), read("me.get")], "save 2"),
        (vec![tick("1"), tick("2")], "one that is missing"),
        (
            vec![read("me.get"), tick("1"), read("marks.list"), tick("2")],
            "read 2",
        ),
    ] {
        let input = operations([right(), right(), right(), now]);
        assert_eq!(place(&input), wrong);
    }
    let css = [CSS, CSS, CSS, &swap(CSS, "18px", "20px")].map(str::to_owned);
    let styled = set(untouched(), css, |step, css| {
        step.styles.insert("/b.css".into(), css.into());
    });
    assert_eq!(place(&styled), "style file 2, line 4");
}
