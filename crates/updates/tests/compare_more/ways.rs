//! Which words of two rows are the same: what the tables in `pages.rs` leave open.

use crate::support::Said::{Person, Same};
use crate::support::*;

/// Only the first 200 words of a row are read. Below a long text stands until when each task is due, and the release writes in
/// front of it when the task was set. Then the day below isn't read any more, but the new place has not come for the old one:
/// Map was set on the day on which Poem is due. With one or two words less the day below is still read, also behind a sign.
#[test]
fn what_stands_too_far_down_was_not_replaced() {
    let different = Person(Look::LooksDifferent);
    for (words, sign, right) in [(198, "", different), (197, "(", Same), (196, ", (", Same)] {
        let text: Vec<_> = (0..words).map(|word| format!("w{word}")).collect();
        let text = text.join(" ");
        let row = |set: &str, due: &str, mark: &str| {
            format!("<li>{set}<p>{text}</p><i>{sign}{due}</i>{mark}</li>")
        };
        let old = |mark: &str| row("", "5 May", "") + &row("", "6 May", mark);
        let new = |[map, poem]: [&str; 2]| {
            row("<s>6 May</s>", "5 May", map) + &row("<s>1 May</s>", "6 May", poem)
        };
        let soon = "<b>Soon</b>";
        for (marks, verdict) in [(["", soon], right), ([soon, ""], different)] {
            let found = said(&mains(&old(""), &old(soon), &new(["", ""]), &new(marks)));
            assert_eq!(found, verdict, "{words} words, {marks:?}");
        }
    }
}

/// A release can put a part that is compared on its own into another element. The names around that part say nothing about
/// the words in it, or no link of the menu would be known any more.
#[test]
fn what_stands_around_a_shared_part_is_no_way() {
    let with_menu = |start: &str, class: &str, mark: &str, end: &str| {
        let link =
            |name: &str, mark: &str| format!("<li{class}><a>{name}</a><i>Open</i>{mark}</li>");
        let menu = link("Tasks", mark) + &link("Messages", "");
        let html = swap(&page("A"), "<nav", &format!("{start}<nav"));
        swap(&html, "</nav>", &format!("<ul>{menu}</ul></nav>{end}"))
    };
    let new = "<b>3 new</b>";
    let [a, a_plus] = ["", new].map(|mark| with_menu("", "", mark, ""));
    let [b, b_plus] = ["", new].map(|mark| with_menu("<div>", " class=x", mark, "</div>"));
    assert_eq!(said(&worlds(&a, &a_plus, &b, &b_plus)), Same);
}

/// The wish puts an element around all that the page has. The way of a script in it is another one then, but the new app runs
/// the same script.
#[test]
fn a_script_that_only_stands_in_another_element_is_not_new() {
    let app = "<p>Map</p><script src=/app.js></script>";
    let wish = format!("<div>{app}</div>");
    assert_eq!(said(&mains(app, &wish, app, &wish)), Same);
}
