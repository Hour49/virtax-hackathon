//! Which words of two rows are the same: what the tables in `pages.rs` leave open.

use crate::support::Said::{Person, Same};
use crate::support::*;

/// The old rows and the new ones. `W` is what the wish adds, and in the version it stands at another task now. In most of them
/// the new row of Map doesn't say "Map" any more, but it names Poem, the next one.
const ANOTHER_RECORD: &str = "
the titles were in an attribute and are a text now \
    | <li><b title=Map>Open</b><i>5 May</i></li><li><b title=Poem>Open</b><i>6 May</i>W</li> \
    | <li><b>Open</b><h3>Map</h3><i>6 May</i>W</li><li><b>Open</b><h3>Poem</h3><i>7 May</i></li>
the titles are gone, and a new attribute names the next one | <li><b>Map</b><i>Open</i></li><li><b>Poem</b><i>Open</i>W</li> \
    | <li><i title=Poem>Open</i>W</li><li><i title=Trip>Open</i></li>
the same with a new comment | <li><b>Map</b><i>Open</i></li><li><b>Poem</b><i>Open</i>W</li> \
    | <li><!-- Poem --><i>Open</i>W</li><li><!-- Trip --><i>Open</i></li>
the same with two new lines | <li><b>Map</b><i>Open</i></li><li><b>Poem</b><i>Open</i>W</li> \
    | <li><em>Poem</em><u>Poem</u><i>Open</i>W</li><li><em>Trip</em><u>Trip</u><i>Open</i></li>
they stood at two places, and a new line names the next one \
    | <li><b>Map</b><u>Map</u><i>Open</i></li><li><b>Poem</b><u>Poem</u><i>Open</i>W</li> \
    | <li><em>Poem</em><i>Open</i>W</li><li><em>Trip</em><i>Open</i></li>
the same with two new lines, too | <li><b>Map</b><u>Map</u><i>Open</i></li><li><b>Poem</b><u>Poem</u><i>Open</i>W</li> \
    | <li><em>Poem</em><s>Poem</s><i>Open</i>W</li><li><em>Trip</em><s>Trip</s><i>Open</i></li>
an attribute with the titles is gone, and another one names the next one \
    | <li><b title=Map>Open</b></li><li><b title=Poem>Open</b>W</li> \
    | <li><b lang=Poem>Open</b>W</li><li><b lang=Trip>Open</b></li>
titles and subjects have changed places, and one title is a new one \
    | <li><b>Art</b><i>Map</i><s>5 May</s></li><li><b>Art</b><i>Poem</i><s>6 May</s>W</li> \
    | <li><b>Plan</b><i>Art</i><s>6 May</s>W</li><li><b>Poem</b><i>Art</i><s>7 May</s></li>
title and day are two attributes of one element \
    | <li><b lang='6 May' title='Unit 6'>Open</b></li><li><b lang='6 May' title='Unit 7'>Open</b>W</li> \
    | <li><b lang='7 May' title='Unit 6'>Open</b>W</li><li><b lang='7 May' title='Unit 7'>Open</b></li>
";

/// Here it stands at the right one.
const THIS_RECORD: &str = "
title and day are two attributes of one element \
    | <li><b lang='6 May' title='Unit 6'>Open</b></li><li><b lang='6 May' title='Unit 7'>Open</b>W</li> \
    | <li><b lang='7 May' title='Unit 6'>Open</b></li><li><b lang='7 May' title='Unit 7'>Open</b>W</li>
a text and the attribute with the title are in another element now \
    | <li><b title='Unit 6'>Open</b><i>6 May</i></li><li><b title='Unit 7'>Open</b><i>6 May</i>W</li> \
    | <li><u title='Unit 6'>Open</u><i>7 May</i></li><li><u title='Unit 7'>Open</u><i>7 May</i>W</li>
the same with one more attribute \
    | <li><b lang=x title='Unit 6'>Open</b><i>6 May</i></li><li><b lang=x title='Unit 7'>Open</b><i>6 May</i>W</li> \
    | <li><u lang=x title='Unit 6'>Open</u><i>7 May</i></li><li><u lang=x title='Unit 7'>Open</u><i>7 May</i>W</li>
a text and a comment with the title are in another element now \
    | <li><b><!-- Unit 6 -->Open</b><i>6 May</i></li><li><b><!-- Unit 7 -->Open</b><i>6 May</i>W</li> \
    | <li><u><!-- Unit 6 -->Open</u><i>7 May</i></li><li><u><!-- Unit 7 -->Open</u><i>7 May</i>W</li>
only an attribute without a value tells them apart | <li><i hidden>Open</i>W</li><li><i>Open</i></li> \
    | <li class=x><i hidden>Open</i>W</li><li class=x><i>Open</i></li>
";

/// **These are known limits, and nobody wants them:** the mark stands at another task, or in the last table in another column, and no
/// person is asked. KNOWN.md says so. Only an ID in each row helps, and for the column nothing does. If one of them is a question one
/// day, its row goes, and its sentence in KNOWN.md too.
const NOBODY_IS_ASKED: &str = "
the titles are gone, and one new line names the next one | <li><b>Map</b><i>Open</i></li><li><b>Poem</b><i>Open</i>W</li> \
    | <li><em>Poem</em><i>Open</i>W</li><li><em>Trip</em><i>Open</i></li>
the titles are gone, and every day moves by one | <li><b>Map</b><i>7 May</i></li><li><b>Poem</b><i>8 May</i>W</li> \
    | <li><i>8 May</i>W</li><li><i>9 May</i></li>
the titles are in another element, every day moves by one, and a new line names the other one \
    | <li><b>Essay</b><i>8 May</i>W</li><li><b>Unit 6</b><i>7 May</i></li> \
    | <li><em>Next: Unit 6</em><h3>Essay</h3><i>9 May</i></li><li><em>Next: Essay</em><h3>Unit 6</h3><i>8 May</i>W</li>
title and day are in two elements of one name, and it is no table \
    | <li><span>Unit 6</span><span>6 May</span><span>Open</span></li><li><span>Unit 7</span><span>6 May</span><span>Open</span>W</li> \
    | <li><span>Unit 6</span><span>7 May</span><span>Open</span>W</li><li><span>Unit 7</span><span>7 May</span><span>Open</span></li>
the titles have another word, and a new column names the next one by its old title \
    | <table><tr><td>Unit 1<td>Open<tr><td>Unit 2<td>Open<tr><td>Unit 3<td>OpenW</table> \
    | <table><tr><td>Chapter 1<td>Next: Unit 2<td>Open<tr><td>Chapter 2<td>Next: Unit 3<td>OpenW<tr><td>Chapter 3<td><td>Open</table>
a start and an end move by one day, and the row has an ID | <table><tr id=a><td>Map<td>6 May<td>7 MayW</table> \
    | <table><tr id=a><td>Map<td>7 MayW<td>8 May</table>
";

/// Texts, comments and each attribute are asked on their own, and only one place that is gone and one that is new are the same.
#[test]
fn only_one_replaced_place_counts_as_the_old_one() {
    check(ANOTHER_RECORD, Person(Look::LooksDifferent));
    check(THIS_RECORD, Same);
}

#[test]
fn known_limits_where_nobody_is_asked() {
    check(NOBODY_IS_ASKED, Same);
}

fn check(table: &'static str, verdict: Said) {
    for [name, old, new] in rows(table) {
        let [[a, a_plus], [b, b_plus]] =
            [old, new].map(|rows| ["", "<b>Soon</b>"].map(|mark| rows.replace('W', mark)));
        assert_eq!(said(&mains(&a, &a_plus, &b, &b_plus)), verdict, "{name}");
    }
}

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

/// Of a text only the first 200 parts are read, and each sign makes one. So a title behind 200 signs isn't read, but its place is
/// still there. The new line names the next task, and it has not come for the title.
#[test]
fn what_stands_behind_many_signs_was_not_replaced() {
    let different = Person(Look::LooksDifferent);
    for (signs, right) in [(200, different), (199, Same)] {
        let signs = "(".repeat(signs);
        let row = |next: &str, title: &str, mark: &str| {
            format!("<li>{next}<b>{title}</b><i>Open</i>{mark}</li>")
        };
        let old = |mark: &str| row("", "Map", "") + &row("", "Poem", mark);
        let new = |[map, poem]: [&str; 2]| {
            let map = row("<h3>Poem</h3>", &format!("{signs}Map"), map);
            map + &row("<h3>Trip</h3>", &format!("{signs}Poem"), poem)
        };
        let soon = "<b>Soon</b>";
        for (marks, verdict) in [(["", soon], right), ([soon, ""], different)] {
            let found = said(&mains(&old(""), &old(soon), &new(["", ""]), &new(marks)));
            assert_eq!(found, verdict, "{} signs, {marks:?}", signs.len());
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
