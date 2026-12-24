//! Pages that want to break whoever compares them.

use crate::hostile_pages::{readable, too_much};
use crate::support::Said::{Failed, Person, Same, Unsure};
use crate::support::*;

/// `yours_pages::tree` has a limit for each of these, and its README says why.
#[test]
fn a_page_that_is_too_much_is_never_the_same() {
    for (name, body) in too_much() {
        let mut input = untouched();
        first(&mut input.b_plus).page.body = body.clone();
        assert_eq!(said(&input), Failed(Fault::TooMuch), "{name}");
        for run in five(&mut input) {
            first(run).page.body = body.clone();
        }
        assert_eq!(said(&input), Unsure(Gap::TooMuch), "{name}");
    }
}

/// These are just under the limits. The last one has broken bytes.
#[test]
fn a_page_that_is_almost_too_much_is_compared() {
    for (name, body) in readable() {
        let is_text = std::str::from_utf8(&body).is_ok();
        let mut input = untouched();
        for run in five(&mut input) {
            first(run).page.body = body.clone();
        }
        let verdict = if is_text {
            Same
        } else {
            Unsure(Gap::Unreadable)
        };
        assert_eq!(said(&input), verdict, "{name}");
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
fn long_lists_that_differ_everywhere_come_to_an_end() {
    let worlds = ["a", "b", "c", "d"];
    let of = |item: &dyn Fn(String) -> String| {
        worlds.map(|world| {
            (0..20_000)
                .map(|number| item(format!("{world}{number}")))
                .collect::<String>()
        })
    };
    let [a, a_plus, b, b_plus] = of(&|word| format!("<p>{word}</p>"));
    let verdict = said(&mains(&a, &a_plus, &b, &b_plus));
    assert_eq!(verdict, Person(Look::LooksDifferent));

    let styles = set(
        untouched(),
        of(&|word| format!(".{word} {{}}\n")),
        |step, css| {
            step.styles.insert("/app.css".into(), css.into());
        },
    );
    assert_eq!(said(&styles), Person(Look::LooksDifferent));

    let saves = worlds.map(|world| {
        let save = |number| operation(Write, "extras.put", &[&format!("{world}{number}")]);
        (0..20_000).map(save).collect()
    });
    assert_eq!(said(&operations(saves)), Failed(Fault::Saves));
}

/// Read as text, a broken byte becomes the character that stands for one, and two pages look the same. If
/// only the version has such a page, the AI has to hear it. If another world has one too, nobody knows what
/// is right, also if the trouble is another one there.
#[test]
fn a_page_that_nobody_can_read_is_never_the_same() {
    let right = page("<p>A\u{fffd}</p>");
    let at = right.find('\u{fffd}').unwrap();
    let mut broken = right.clone().into_bytes();
    broken.splice(at..at + 3, [0xff]);
    let large = page(&"x".repeat(600 * 1024)).into_bytes();
    let right = worlds(&right, &right, &right, &right);
    assert_eq!(said(&right), Same);
    let troubles = [
        (broken, Gap::Unreadable, Fault::Unreadable),
        (large, Gap::TooMuch, Fault::TooMuch),
    ];
    for (body, gap, fault) in &troubles {
        let mut version = right.clone();
        first(&mut version.b_plus).page.body = body.clone();
        assert_eq!(said(&version), Failed(*fault));
        for world in 0..4 {
            let mut other = right.clone();
            first(five(&mut other)[world]).page.body = body.clone();
            assert_eq!(said(&other), Unsure(*gap), "{world}");
            for (body, another, _) in &troubles {
                let mut both = other.clone();
                first(&mut both.b_plus).page.body = body.clone();
                assert_eq!(said(&both), Unsure(*gap.max(another)), "{world}");
            }
        }
        let mut everywhere = right.clone();
        for run in five(&mut everywhere) {
            first(run).page.body = body.clone();
        }
        assert_eq!(said(&everywhere), Unsure(*gap));
    }
}
