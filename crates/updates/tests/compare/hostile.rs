//! Pages that want to break whoever compares them. The reader of the check runner (#27) stands them all.

use crate::support::Said::{Failed, Person, Same, Unsure};
use crate::support::*;

/// Every reader needs limits for these. Without them, the second one overflows the stack, the third becomes
/// four million elements, and the last keeps the parser busy for minutes: it compares each new `<b>` with
/// all open ones.
fn too_much() -> [(&'static str, String); 4] {
    let many = |count: usize, unit: &dyn Fn(usize) -> String| (0..count).map(unit).collect();
    let open: String = many(2_000, &|number| format!("<b a={number}>"));
    let names: String = many(40, &|number| format!(" a{number}"));
    let long: String = many(100, &|number| format!("<b b={number}{names}>"));
    [
        ("600 KiB", "x".repeat(600 * 1024)),
        (
            "100,000 elements inside each other",
            "<div>".repeat(100_000),
        ),
        (
            "27 KB that become a lot",
            format!("<p>{open}{}", "<p>x".repeat(2_000)),
        ),
        (
            "tags that take long",
            format!("{long}{}", "<b></b>".repeat(50_000)),
        ),
    ]
}

#[test]
fn a_page_that_is_too_much_is_never_the_same() {
    for (name, main) in too_much() {
        let main = page(&main);
        let same_everywhere = worlds(&main, &main, &main, &main);
        assert_eq!(said(&same_everywhere), Unsure(Gap::TooMuch), "{name}");
        let mut only_the_version = untouched();
        first(&mut only_the_version.b_plus).page.body = main.into();
        assert_eq!(said(&only_the_version), Unsure(Gap::TooMuch), "{name}");
    }
}

#[test]
fn a_large_page_is_compared_to_its_end() {
    let row = |number: usize| {
        format!(
            "<tr id='person-{number}'><th>Ana Mara</th><td>Handed in</td><td><p>My work</p></td></tr>"
        )
    };
    let table = |rows: String| format!("<table>{rows}</table>");
    let rows: String = (0..5_500).map(row).collect();
    let last = swap(
        &rows,
        &row(5_499),
        &row(5_499).replace("Handed", "Not handed"),
    );
    let (right, wrong) = (table(rows), table(last));
    assert!(right.len() > 400 * 1024);
    assert_eq!(said(&mains(&right, &right, &right, &right)), Same);
    let verdict = said(&mains(&right, &right, &right, &wrong));
    assert_eq!(verdict, Failed(Fault::Content));
}

/// A table of all pairs would have 400 million cells.
#[test]
fn large_pages_that_differ_everywhere_come_to_an_end() {
    let [a, a_plus, b, b_plus] = ["a", "b", "c", "d"].map(|world| {
        let items = (0..20_000).map(|number| format!("<p>{world}{number}</p>"));
        items.collect::<String>()
    });
    let verdict = said(&mains(&a, &a_plus, &b, &b_plus));
    assert_eq!(verdict, Person(Look::LooksDifferent));
}

/// Read as text, a broken byte becomes the character that stands for one, and two pages look the same.
#[test]
fn a_page_that_is_no_text_is_never_the_same() {
    let right = page("<p>A\u{fffd}</p>");
    let at = right.find('\u{fffd}').unwrap();
    let mut broken = right.clone().into_bytes();
    broken.splice(at..at + 3, [0xff]);
    let mut input = worlds(&right, &right, &right, &right);
    assert_eq!(said(&input), Same);
    first(&mut input.b_plus).page.body = broken.clone();
    assert_eq!(said(&input), Unsure(Gap::Unreadable));
    for run in five(&mut input) {
        first(run).page.body = broken.clone();
    }
    assert_eq!(said(&input), Unsure(Gap::Unreadable));
}
