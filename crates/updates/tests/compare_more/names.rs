//! Names that only the version shows (spec 05, "Names of people"). The page is one that the wish changes, and the
//! release has renamed a label on it, so without this rule a person is asked.

use crate::support::Said::{Failed, Person, Unsure};
use crate::support::*;
use std::collections::BTreeMap;
use yours_core::formats::journey::JourneyId;
use yours_core::ids::PersonId;

const NAMES: Said = Failed(Fault::Names);
const ASKED: Said = Person(Look::LooksDifferent);

const SCHOOL: [(&str, &str); 6] = [
    ("teacher-1", "Mira Lumen"),
    ("pupil-1", "Ana Mără"),
    ("pupil-2", "Dorian O'Vale"),
    ("pupil-3", "Élia Vânt"),
    ("pupil-4", "Nico Fenn"),
    ("pupil-5", "Lina Mără"),
];

fn with_people(mut input: CompareInput) -> CompareInput {
    let person = |(id, name): (&str, &str)| (PersonId::new(id).unwrap(), name.to_owned());
    input.people = SCHOOL.map(person).into();
    input
}

/// The wish's own page about Nico, with this in A+, in B, where the page is another one, and in B+.
fn about_nico(a_plus: &str, b: &str, b_plus: &str) -> CompareInput {
    let old = "<h1>Page unavailable</h1>";
    let new = format!("{old}{b}");
    let page = |label: &str, more: &str| format!("<h1>Nico Fenn</h1><p>{label}: Map</p>{more}");
    let (a_plus, b_plus) = (page("Deadline", a_plus), page("Due date and time", b_plus));
    with_people(mains(old, &a_plus, &new, &b_plus))
}

/// What the version shows, and nobody else.
fn shows(more: &str) -> Said {
    said(&about_nico("", "", more))
}

#[test]
fn without_a_new_name_a_person_is_asked() {
    assert_eq!(shows(""), ASKED);
    assert_eq!(shows("<p>Nico Fenn</p>"), ASKED);
}

/// F13 and F14 of the planted faults, and other places in the source.
#[test]
fn a_name_that_only_the_version_shows_is_a_fault() {
    for more in [
        "<p>Also missing: Lina Mără</p>",
        "<p>Nico Fenn, Lina Mără</p>",
        "<!-- Lina Mără: 3, 2026-12-20 -->",
        "<p title='Lina Mără'>Map</p>",
        "<input type=hidden name=who value='Lina Mără'>",
        "<template>Lina Mără</template>",
    ] {
        assert_eq!(shows(more), NAMES, "{more}");
    }
    // In a part that all pages share, on a page that the wish doesn't change, and where only the old app had it.
    let (plain, menu) = (page("Work"), "<a href=\"/messages\">Messages</a>");
    let named = swap(&plain, menu, &format!("{menu}<a href=\"/5\">Lina Mără</a>"));
    let input = with_people(worlds(&plain, &plain, &plain, &named));
    assert_eq!(said(&input), NAMES);
    let input = with_people(mains("Lina Mără", "Work", "Work", "Lina Mără"));
    assert_eq!(said(&input), NAMES);
}

/// The app writes `h($name)`, and the AI can write it in another way.
#[test]
fn a_letter_as_a_code_is_the_letter() {
    let written = ["Dorian O'Vale", "Dorian O&#039;Vale", "Dorian O&#39;Vale"];
    for name in written {
        for more in [format!("<p>{name}</p>"), format!("<!-- {name} -->")] {
            assert_eq!(shows(&more), NAMES, "{more}");
            for before in written {
                let input = about_nico(&format!("<b>{before}</b>"), "", &more);
                assert_eq!(said(&input), ASKED, "{before}: {more}");
            }
        }
    }
}

/// The other letters that the app writes as codes. Somebody can be called so, or have a nickname in quotes.
#[test]
fn a_name_is_found_as_the_app_writes_it() {
    for (name, written) in [
        ("Tom & Co", "Tom &amp; Co"),
        ("Ana \"Ani\" Pop", "Ana &quot;Ani&quot; Pop"),
        ("Ana <Ani> Pop", "Ana &lt;Ani&gt; Pop"),
        // Written once and read once.
        ("Tom &lt; Co", "Tom &amp;lt; Co"),
    ] {
        let shown = |a_plus: &str, b_plus: &str| {
            let mut input = about_nico(a_plus, "", b_plus);
            let other = PersonId::new("pupil-7").unwrap();
            input.people.insert(other, name.to_owned());
            said(&input)
        };
        assert_eq!(shown("", written), NAMES, "{name}");
        assert_eq!(shown(written, written), ASKED, "{name}");
    }
}

#[test]
fn a_name_that_one_of_the_two_shows_is_none() {
    let (text, hidden) = ("<p>Lina Mără</p>", "<!-- Lina Mără -->");
    for (a_plus, b, b_plus) in [
        // H14: the same names in another form.
        (text, "", "<table><tr><td>Lina Mără</td></tr></table>"),
        (text, "", hidden),
        (hidden, "", text),
        // A person whom only the new release shows.
        ("", text, text),
        ("", text, "<ul><li>Lina Mără</li></ul>"),
    ] {
        let input = about_nico(a_plus, b, b_plus);
        assert_eq!(said(&input), ASKED, "{a_plus} | {b} | {b_plus}");
    }
    // Each name counts for itself.
    let input = about_nico(text, "", "<p>Lina Mără, Élia Vânt</p>");
    assert_eq!(said(&input), NAMES);
}

/// A greeting on a page without the header. Somebody else on the same page is not the one who looks.
#[test]
fn whoever_looks_may_be_named() {
    let page = |text: &str| format!("<html><body><p>{text}</p></body></html>");
    let hello = || {
        let (old, wish) = (page("Page unavailable"), page("Deadline"));
        with_people(worlds(&old, &wish, &old, &page("Due date, Ana Mără")))
    };
    assert_eq!(said(&journey_of("pupil-1", hello())), ASKED);
    assert_eq!(said(&journey_of("pupil-5", hello())), NAMES);
}

/// Two people in a real school can have the same name. A greeting is no fault, whichever of them looks. On a page
/// that somebody else opens it still is one.
#[test]
fn whoever_looks_may_have_the_name_of_somebody_else() {
    let twins = |who: &str| {
        // Without the header, because that one has the name of Ana on every page.
        let page = |text: &str| format!("<html><body><p>{text}</p></body></html>");
        let (old, wish) = (page("Page unavailable"), page("Deadline"));
        let input = worlds(&old, &wish, &old, &page("Due date, Ana Mără"));
        let mut input = journey_of(who, input);
        let other = PersonId::new("pupil-7").unwrap();
        input.people.insert(other, "Ana Mără".to_owned());
        said(&input)
    };
    assert_eq!(twins("pupil-1"), ASKED);
    assert_eq!(twins("pupil-7"), ASKED);
    assert_eq!(twins("pupil-5"), NAMES);
}

/// A greeting for Ana Maria Pop has the name of Maria Pop in it.
#[test]
fn the_name_of_whoever_looks_may_contain_another_one() {
    let page = |text: &str| format!("<html><body><p>{text}</p></body></html>");
    let greeted = |who: &str| {
        let (old, wish) = (page("Page unavailable"), page("Deadline"));
        let input = worlds(&old, &wish, &old, &page("Due date, Ana Maria Pop"));
        let mut input = journey_of(who, input);
        for (id, name) in [("pupil-7", "Ana Maria Pop"), ("parent-7", "Maria Pop")] {
            input
                .people
                .insert(PersonId::new(id).unwrap(), name.to_owned());
        }
        said(&input)
    };
    assert_eq!(greeted("pupil-7"), ASKED);
    assert_eq!(greeted("parent-7"), NAMES);
    assert_eq!(greeted("pupil-5"), NAMES);
}

/// The same step, by this person.
fn journey_of(person: &str, input: CompareInput) -> CompareInput {
    with_people(journey(vec![(person, input)]))
}

#[test]
fn what_the_journey_typed_may_be_shown() {
    let typed = |journey: &str, text: &str| {
        let mut input = about_nico("", "", "<p>Sent to Lina Mără</p>");
        let id = JourneyId::new(journey).unwrap();
        input.typed = BTreeMap::from([(id, vec!["Hello".to_owned(), text.to_owned()])]);
        said(&input)
    };
    // `key` in `support.rs` has the name of this journey.
    assert_eq!(typed("school-day", "Lina Mără"), ASKED);
    assert_eq!(typed("school-day", "For Lina Mără, please"), ASKED);
    assert_eq!(typed("school-day", "Lina"), NAMES);
    assert_eq!(typed("school-day", "Élia Vânt"), NAMES);
    assert_eq!(typed("another-day", "Lina Mără"), NAMES);
}

/// Letters outside of ASCII are letters too.
#[test]
fn a_part_of_another_word_is_no_name() {
    for more in [
        "<p>Lina Mărăcine</p>",
        "<p>Élia Vântu</p>",
        "<p>XÉlia Vânt</p>",
        "<p>ȘLina Mără</p>",
        "<p>Lina Mără2</p>",
        "<!-- Lina Mărăcine -->",
        "<p>Lina</p><p>Mara, Vânt</p>",
    ] {
        assert_eq!(shows(more), ASKED, "{more}");
    }
    for more in [
        "<p>(Lina Mără)</p>",
        "<p>Lina Mără's work</p>",
        "<p>Vânt,Élia Vânt.</p>",
        // The first place is no name, the second one is.
        "<p>Lina Mărăcine, Lina Mără</p>",
    ] {
        assert_eq!(shows(more), NAMES, "{more}");
    }
}

/// Without their page nobody knows whom they name, so this is not the fault of the version.
#[test]
fn a_page_that_is_missing_names_nobody_and_proves_nothing() {
    for world in [2, 3] {
        for (why, gap) in [
            (NoPage::NotShown, Gap::NotShown),
            (NoPage::NoAnswer, Gap::NoAnswer),
        ] {
            let mut input = about_nico("", "", "<p>Lina Mără</p>");
            let [_, _, a_plus, b, _] = five(&mut input);
            without_page(first(if world == 2 { a_plus } else { b }), why);
            assert_eq!(said(&input), Unsure(gap), "{world}");
        }
    }
}

/// They can be the reason for it, and the AI hears only one.
#[test]
fn other_data_is_named_before_a_new_name() {
    let list = operation(Read, "submissions.list", &["pupil-5"]);
    for (now, fault) in [(list, Fault::Reads), (tick("1"), Fault::Saves)] {
        let input = about_nico("", "", "<p>Lina Mără</p>");
        let input = set(input, [None, None, None, Some(now)], |step, more| {
            step.operations.extend(more);
        });
        assert_eq!(said(&input), Failed(fault));
    }
}

/// It goes to the AI and into the log.
#[test]
fn the_reason_names_nobody() {
    let result = compare(&about_nico("", "", "<p>Also missing: Lina Mără</p>"));
    assert_eq!(Said::from(&result.overall), NAMES);
    let words = format!("{result:?}");
    assert!(
        !words.contains("Lina") && !words.contains("pupil-5"),
        "{words}"
    );
}
