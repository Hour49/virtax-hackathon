//! In a table the column belongs to the place of a word. All cells of a row have one name, so without it the 7 of
//! "Homework 7" would be the 7 of "7 January".

use crate::support::Said::{Person, Same};
use crate::support::*;

const DIFFERENT: Said = Person(Look::LooksDifferent);

/// The old rows and the new ones, with `;` between two rows and `,` between two cells. A cell can begin with its tag. `W` is
/// the place of a mark. The new rows stand in the order of the old ones.
const THE_SAME_COLUMNS: &str = "
the third cell stays, and the mark is in it | Homework 6, 6 January, OpenW; Homework 7, 6 January, OpenW \
    | Homework 6, 7 January, OpenW; Homework 7, 7 January, OpenW
a column that was empty until now | Homework 6, 6 January, W; Homework 7, 6 January, W \
    | Homework 6, 7 January, W; Homework 7, 7 January, W
the cell beside it has another text too | Homework 6, 6 January, Open, W; Homework 7, 6 January, Open, W \
    | Homework 6, 7 January, Open now, W; Homework 7, 7 January, Open now, W
two columns have days, and every day moves by a week | Map, 5 January, 7 January, OpenW; Poem, 6 January, 8 January, OpenW \
    | Map, 12 January, 14 January, OpenW; Poem, 13 January, 15 January, OpenW
the titles are in another kind of cell now | Homework 6, 6 January, OpenW; Homework 7, 6 January, OpenW \
    | <th>Homework 6, 7 January, OpenW; <th>Homework 7, 7 January, OpenW
one title spans two columns | 7a, Homework 6, 6 January, OpenW; <td colspan=2>Homework 7, 6 January, OpenW \
    | 7a, Homework 6, 7 January, OpenW; <td colspan=2>Homework 7, 7 January, OpenW
";

/// A column is new or gone, or two have changed places. By the number alone, old days would often be compared with new titles.
const OTHER_COLUMNS: &str = "
a new first column | Homework 6, 6 January, OpenW; Homework 7, 6 January, OpenW \
    | 7a, Homework 6, 7 January, OpenW; 7a, Homework 7, 7 January, OpenW
a new column between the others | Homework 6, 6 January, OpenW; Homework 7, 6 January, OpenW \
    | Homework 6, 7a, 7 January, OpenW; Homework 7, 7a, 7 January, OpenW
a new last column | Homework 6, 6 January, OpenW; Homework 7, 6 January, OpenW \
    | Homework 6, 7 January, OpenW, 7a; Homework 7, 7 January, OpenW, 7a
a new first column, and each title has the day of the other row | Homework 4, 5 January, OpenW; Homework 5, 4 January, OpenW \
    | 7a, Homework 4, 5 January, OpenW; 7a, Homework 5, 4 January, OpenW
the same if the new one is empty | Homework 4, 5 January, OpenW; Homework 5, 4 January, OpenW \
    | , Homework 4, 5 January, OpenW; , Homework 5, 4 January, OpenW
two new first columns | Homework 4, 5 January, OpenW; Homework 5, 4 January, OpenW \
    | 7a, 3, Homework 4, 5 January, OpenW; 7a, 3, Homework 5, 4 January, OpenW
the first column is gone | 7a, Homework 4, 5 January, OpenW; 7a, Homework 5, 4 January, OpenW \
    | Homework 4, 5 January, OpenW; Homework 5, 4 January, OpenW
a column with numbers is gone, and the one that stays has some of them | Map, 3, 5, OpenW; Poem, 5, 1, OpenW \
    | Map, 5, OpenW; Poem, 1, OpenW
titles and days have changed places | Homework 4, 5 January, OpenW; Homework 5, 4 January, OpenW \
    | 5 January, Homework 4, OpenW; 4 January, Homework 5, OpenW
they have, and every day moves by one | Homework 6, 6 January, OpenW; Homework 7, 6 January, OpenW \
    | 7 January, Homework 6, OpenW; 7 January, Homework 7, OpenW
no title is a number, and there is a new first column | Map, 5 January, OpenW; Poem, 8 January, OpenW \
    | 7a, Map, 6 January, OpenW; 7a, Poem, 9 January, OpenW
";

/// The new column has as many words of the old titles as the column with the titles, so nobody knows which one it is. Without the
/// titles only the days would say which row is which, and in the first table the first task has the old day of the second one now.
/// In the table before the last one, the two columns have the same words in all rows together, so they seem to have stayed. In the
/// last one the second row has a cell less, so there each column has another number than in the first one.
const UNCLEAR_COLUMNS: &str = "
in front, and every day moves by one | Homework 4, 5 January, OpenW; Homework 5, 6 January, OpenW \
    | Next: Homework 5, Homework 4, 6 January, OpenW; Next: Homework 4, Homework 5, 7 January, OpenW
in front | Homework 4, 4 January, OpenW; Homework 5, 4 January, OpenW \
    | Next: Homework 5, Homework 4, 5 January, OpenW; Next: Homework 4, Homework 5, 5 January, OpenW
in front, with three tasks | Homework 4, 4 January, OpenW; Homework 5, 4 January, OpenW; Homework 6, 4 January, OpenW \
    | Next: Homework 5, Homework 4, 5 January, OpenW; Next: Homework 6, Homework 5, 5 January, OpenW; \
      Next: Homework 4, Homework 6, 5 January, OpenW
at the end | Homework 4, 4 January, OpenW; Homework 5, 4 January, OpenW \
    | Homework 4, 5 January, OpenW, Next: Homework 5; Homework 5, 5 January, OpenW, Next: Homework 4
two columns have the same words, and they change places | Ana, Ben, 6 January, OpenW; Ben, Ana, 6 January, OpenW \
    | Ben, Ana, 7 January, OpenW; Ana, Ben, 7 January, OpenW
one cell spans both rows | <td rowspan=2>7a, Homework 6, 6 January, OpenW; Homework 7, 6 January, OpenW \
    | <td rowspan=2>7a, Homework 6, 7 January, OpenW; Homework 7, 7 January, OpenW
";

/// Each cell around a word counts, and not only the closest one, or only the one of the row itself. The third one is about the browser
/// (evidence/past-us): a `usize` has 32 bits there, and the outermost of three cells doesn't fit into the same number any more.
const TABLES_INSIDE: &str = "
title and day are each in a table of their own | <td><table><td>Homework 6</table>, <td><table><td>6 January</table>, OpenW; \
      <td><table><td>Homework 7</table>, <td><table><td>6 January</table>, OpenW \
    | <td><table><td>Homework 6</table>, <td><table><td>7 January</table>, OpenW; \
      <td><table><td>Homework 7</table>, <td><table><td>7 January</table>, OpenW
they are in one table | <td><table><td>Homework 6<td>6 January</table>, OpenW; <td><table><td>Homework 7<td>6 January</table>, OpenW \
    | <td><table><td>Homework 6<td>7 January</table>, OpenW; <td><table><td>Homework 7<td>7 January</table>, OpenW
each is in a table of its own, and that is in another one | \
      <td><table><td><table><td>Homework 6</table></table>, <td><table><td><table><td>6 January</table></table>, OpenW; \
      <td><table><td><table><td>Homework 7</table></table>, <td><table><td><table><td>6 January</table></table>, OpenW \
    | <td><table><td><table><td>Homework 6</table></table>, <td><table><td><table><td>7 January</table></table>, OpenW; \
      <td><table><td><table><td>Homework 7</table></table>, <td><table><td><table><td>7 January</table></table>, OpenW
";

/// The mark stands in the row with this number, or in none.
fn table(rows: &str, marked: Option<usize>) -> String {
    let row = |(number, row): (usize, &str)| {
        let mark = if marked == Some(number) {
            "<b>Soon</b>"
        } else {
            ""
        };
        let cell = |cell: &str| {
            let cell = cell.trim().replace('W', mark);
            if cell.starts_with("<t") {
                cell
            } else {
                format!("<td>{cell}")
            }
        };
        format!("<tr>{}", row.split(',').map(cell).collect::<String>())
    };
    let rows = rows.split(';').enumerate().map(row);
    format!("<table>{}</table>", rows.collect::<String>())
}

/// The mark of each old row, at each of the new ones. At another task it is never the same. It names all that is wrong.
fn check(tables: &'static str, right: &[Said]) {
    let mut wrong = vec![];
    for [name, old, new] in rows(tables) {
        let all = 0..old.split(';').count();
        for (of, at) in all
            .clone()
            .flat_map(|of| all.clone().map(move |at| (of, at)))
        {
            let [a, a_plus] = [None, Some(of)].map(|marked| table(old, marked));
            let [b, b_plus] = [None, Some(at)].map(|marked| table(new, marked));
            let found = said(&mains(&a, &a_plus, &b, &b_plus));
            let verdicts = if of == at { right } else { &[DIFFERENT] };
            if !verdicts.contains(&found) {
                wrong.push(format!(
                    "{name}: the mark of row {of} at row {at} is {found:?}"
                ));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn the_column_belongs_to_the_place_of_a_word() {
    check(THE_SAME_COLUMNS, &[Same]);
}

#[test]
fn each_cell_around_a_word_says_its_column() {
    check(TABLES_INSIDE, &[Same]);
}

#[test]
fn a_column_is_known_by_its_words_and_not_by_its_number() {
    check(OTHER_COLUMNS, &[Same]);
}

#[test]
fn unclear_columns_never_take_a_mark_to_another_row() {
    check(UNCLEAR_COLUMNS, &[Same, DIFFERENT]);
}
