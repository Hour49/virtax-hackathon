//! Which column of a table became which one? Its number doesn't say that: if a release puts a new column in front, each old
//! one gets another number, and the old days would be compared with the new titles. So the words of all changed rows
//! together say it.

use super::lists::Looks;
use std::cmp::Reverse;
use std::collections::HashMap;
use std::iter::zip;

/// The number of a column: which cell of its row it is, and the same for all cells around that one. Three tables inside each
/// other need 60 bits. In the browser (evidence/past-us) a `usize` has 32, and the comparison has to say the same there.
pub(super) type Column = u64;

/// We look at each old column with each new one, and at each word that the two have in common. This is enough for 200
/// columns with one word that is in all of them, or for 90 with 11. Above that nobody knows which one is which.
const MAX_LOOKS: usize = 100_000;

/// Each of these looks takes as long as so many others, because all pairs of columns are sorted.
const COLUMN: usize = 8;

/// A word in a cell: its number, if a new row has it, and the number of the column.
type Seen = (usize, bool, Column);

/// The old number of each new column. One that was no old one gets a number that none of them has. If all have stayed, there
/// is nothing in the result. `None`: nobody knows.
pub(super) fn became(mut words: Vec<Seen>, looks: &Looks) -> Option<HashMap<Column, Column>> {
    let [old, new] = [false, true].map(|side| {
        let of_side = words.iter().filter(|(_, is_new, _)| *is_new == side);
        let mut columns: Vec<_> = of_side.map(|(.., column)| *column).collect();
        columns.sort_unstable();
        columns.dedup();
        columns
    });
    words.sort_unstable();
    let in_common = in_common(&words, [&old, &new], looks)?;
    if old == new && all_fit_their_place(&in_common) {
        return Some(HashMap::new());
    }
    let became = zip(0.., zip(&new, most_in_common(&in_common, new.len())?));
    let became = became.map(|(at_new, (column, at_old))| {
        let same = at_old.and_then(|at| old.get(at));
        (*column, same.copied().unwrap_or(Column::MAX - at_new))
    });
    Some(became.collect())
}

/// For each old column: how many words it has in common with each new one.
fn in_common(words: &[Seen], [old, new]: [&[Column]; 2], looks: &Looks) -> Option<Vec<Vec<usize>>> {
    let mut here = 0;
    let mut look = |more: usize| {
        here += more;
        (here <= MAX_LOOKS).then(|| looks.update(|looks| looks + COLUMN * more))
    };
    look(old.len() * new.len())?;
    let mut in_common = vec![vec![0; new.len()]; old.len()];
    for same in words.chunk_by(|(one, ..), (other, ..)| one == other) {
        let [in_old, in_new] = [(false, old), (true, new)].map(|(side, columns)| {
            let often = same.chunk_by(PartialEq::eq).filter_map(|cells| {
                let (_, _, column) = cells.first().filter(|(_, is_new, _)| *is_new == side)?;
                Some((columns.binary_search(column).ok()?, cells.len()))
            });
            often.collect::<Vec<_>>()
        });
        look(in_old.len() * in_new.len())?;
        for (at_old, number) in in_old {
            let mut with_new = in_common.get_mut(at_old);
            for (at_new, other) in &in_new {
                let sum = with_new.as_mut().and_then(|all| all.get_mut(*at_new));
                if let Some(sum) = sum {
                    *sum += number.min(*other);
                }
            }
        }
    }
    Some(in_common)
}

/// Has each column as many words in common with the one at its own place as with any other? Two columns with days often have
/// only the name of the month in common, so without this nobody would know which one is which.
fn all_fit_their_place(in_common: &[Vec<usize>]) -> bool {
    let own = in_common.iter().enumerate();
    let own = own.map(|(at, with_new)| with_new.get(at).copied().unwrap_or(0));
    let own: Vec<_> = own.collect();
    zip(in_common, &own).all(|(with_new, old)| {
        let mut with_new = zip(with_new, &own);
        with_new.all(|(number, new)| number <= old && number <= new)
    })
}

/// The two with the most words in common are the same one, then the next two, and so on: for each new one the place of the
/// old one. `None`: two fit equally well.
fn most_in_common(in_common: &[Vec<usize>], new: usize) -> Option<Vec<Option<usize>>> {
    let pairs = in_common.iter().enumerate().flat_map(|(at_old, with_new)| {
        let with_new = with_new.iter().enumerate();
        with_new.map(move |(at_new, number)| (*number, at_old, at_new))
    });
    let mut pairs: Vec<_> = pairs.filter(|(number, ..)| *number > 0).collect();
    pairs.sort_unstable_by_key(|(number, ..)| Reverse(*number));
    let (mut is_taken, mut became) = (vec![false; in_common.len()], vec![None; new]);
    for alike in pairs.chunk_by(|(one, ..), (other, ..)| one == other) {
        let free = alike.iter().filter(|(_, old, new)| {
            is_taken.get(*old) == Some(&false) && became.get(*new) == Some(&None)
        });
        for (_, old, new) in free.collect::<Vec<_>>() {
            if let (Some(is_taken), Some(became)) = (is_taken.get_mut(*old), became.get_mut(*new)) {
                if *is_taken || became.is_some() {
                    return None;
                }
                (*is_taken, *became) = (true, Some(*old));
            }
        }
    }
    Some(became)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A page can have as many columns as cells, and one word in all of them. In both tables all columns have stayed.
    #[test]
    fn nobody_looks_at_too_many_columns() {
        let table = |columns: Column| {
            let row = |is_new| (1..=columns).map(move |column| (0, is_new, column));
            became(
                [false, true].into_iter().flat_map(row).collect(),
                &Looks::default(),
            )
        };
        assert_eq!(table(200), Some(HashMap::new()));
        assert_eq!(table(300), None);
    }
}
