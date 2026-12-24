//! Which of several changed items became which one? Neither its place nor its name says that: a release can sort a
//! list in another way and change each row too. If the wish has marked one of them, the mark could then stand at
//! another task, or a message could go to another person.

use super::lists::{Item, how_often};
use std::cmp::Ordering;
use std::collections::HashMap;
use std::iter::zip;

/// We look at each pair of changed items of one kind, and at each word that the two have in common. This is enough
/// for 200 rows with 98 words that are in all of them, or for 1,400 rows with one. Above that nobody knows which one
/// is which, so nothing that both changed there is ever the same.
const MAX_LOOKS: usize = 4_000_000;

/// An item that changed, with its number, and how many more of it are in its own list than in the other one.
type Changed<'i, T> = (usize, &'i T, usize);

/// The same without the item. An element has the words of all that is in it, so nobody reads them twice.
struct Row {
    number: usize,
    /// How often it has each word. Equal words have equal numbers.
    words: HashMap<usize, usize>,
}

/// A word of the items that changed.
#[derive(Clone, Default)]
struct Word {
    /// Which of the new ones have it, and how often.
    places: Vec<(usize, usize)>,
    /// How often all old ones have it together, and all new ones.
    in_old: usize,
    in_new: usize,
}

/// So many words of an item say which one it is, counted from its start. Elements can stand inside each other 256 times,
/// and each one has all the words of those in it.
pub(super) const MAX_WORDS: usize = 200;

/// What became of the items that changed, by their numbers. Equal items have equal numbers, and `items` has the item
/// of each number. What isn't in the result is gone, or new, or nobody knows.
pub(super) fn became<T: Item>(items: &[&T], [old, new]: [&[usize]; 2]) -> HashMap<usize, usize> {
    // How many more of them are in the old list than in the new one.
    let mut more = vec![0_isize; items.len()];
    for (list, one) in [(old, 1), (new, -1)] {
        for number in list {
            if let Some(more) = more.get_mut(*number) {
                *more += one;
            }
        }
    }
    let mut kinds: HashMap<T::Kind, [Vec<Changed<T>>; 2]> = HashMap::new();
    for (number, (item, more)) in zip(items, more).enumerate() {
        let Some(kind) = item.kind().filter(|_| more != 0) else {
            continue;
        };
        let [gone, come] = kinds.entry(kind).or_default();
        let list = if more > 0 { gone } else { come };
        list.push((number, *item, more.unsigned_abs()));
    }
    let pairs = kinds.into_values().map(|[gone, come]| pairs(&gone, &come));
    pairs.flatten().collect()
}

/// Two are the same one if they have more words in common than each of them has with any other one, and no word has moved
/// between them and the others. If there is only one of the kind on each side, it is taken for the same one. That can be
/// wrong, but only an ID could tell.
fn pairs<T: Item>(gone: &[Changed<T>], come: &[Changed<T>]) -> Vec<(usize, usize)> {
    if let ([(old, ..)], [(new, ..)]) = (gone, come) {
        return vec![(*old, *new)];
    }
    let ([gone, come], words) = count(gone, come);
    let shared = gone.iter().flat_map(|old| old.words.keys());
    let shared = shared.filter_map(|word| words.get(*word));
    let shared = shared.map(|word| word.places.len());
    if shared.sum::<usize>() + gone.len() * come.len() > MAX_LOOKS {
        return vec![];
    }
    let mut best_of_new = vec![Best::default(); come.len()];
    let mut best_of_old = Vec::new();
    for (at_old, old) in gone.iter().enumerate() {
        let mut in_common = vec![0; come.len()];
        for (word, number) in &old.words {
            let places = words.get(*word).map(|word| &word.places);
            for (at_new, other) in places.into_iter().flatten() {
                if let Some(sum) = in_common.get_mut(*at_new) {
                    *sum += number.min(other);
                }
            }
        }
        let mut best = Best::default();
        for (at_new, (number, best_of_new)) in zip(in_common, &mut best_of_new).enumerate() {
            best.add(at_new, number);
            best_of_new.add(at_old, number);
        }
        best_of_old.push(best);
    }
    let mut pairs = Vec::new();
    for (at_old, (old, best)) in zip(&gone, best_of_old).enumerate() {
        let new = best
            .at
            .and_then(|at| Some((come.get(at)?, best_of_new.get(at)?)));
        if let Some((new, best)) = new
            && best.at == Some(at_old)
            && !has_moved(old, new, &words)
        {
            pairs.push((old.number, new.number));
        }
    }
    pairs
}

/// The old rows and the new ones, and all of their words by number.
fn count<T: Item>(gone: &[Changed<T>], come: &[Changed<T>]) -> ([Vec<Row>; 2], Vec<Word>) {
    let mut numbers = HashMap::new();
    let rows = [gone, come].map(|items| {
        let rows = items.iter().map(|(number, item, _)| {
            let words = item.words().into_iter().map(|word| {
                let next = numbers.len();
                *numbers.entry(word).or_insert(next)
            });
            Row {
                number: *number,
                words: how_often(words),
            }
        });
        rows.collect::<Vec<_>>()
    });
    let [old, new] = &rows;
    let mut words = vec![Word::default(); numbers.len()];
    for ((.., copies), row) in zip(gone, old) {
        for (word, number) in &row.words {
            if let Some(word) = words.get_mut(*word) {
                word.in_old += number * copies;
            }
        }
    }
    for (at, ((.., copies), row)) in zip(come, new).enumerate() {
        for (word, number) in &row.words {
            if let Some(word) = words.get_mut(*word) {
                word.in_new += number * copies;
                word.places.push((at, *number));
            }
        }
    }
    (rows, words)
}

/// These two have lost a word that all others together have more often now, or the other way round. Then the old one can
/// have become one of the others: if a release moves every date by a day, a task can have more words in common with the new
/// row of the task before it than with its own. A word that is gone everywhere, or new everywhere, says nothing.
fn has_moved(old: &Row, new: &Row, words: &[Word]) -> bool {
    let often = |row: &Row, word| row.words.get(word).copied().unwrap_or_default();
    let mut of_both = old.words.keys().chain(new.words.keys());
    of_both.any(|word| {
        let (in_old, in_new) = (often(old, word), often(new, word));
        in_old != in_new
            && words.get(*word).is_some_and(|all| {
                // The others had it `all.in_old - in_old` times and have it `all.in_new - in_new` times.
                (all.in_new + in_old).cmp(&(all.in_old + in_new)) == in_old.cmp(&in_new)
            })
    })
}

/// Which one has the most words in common with an item?
#[derive(Clone, Copy, Default)]
struct Best {
    /// `None`: no other one has any, or several have as many.
    at: Option<usize>,
    in_common: usize,
}

impl Best {
    fn add(&mut self, at: usize, in_common: usize) {
        match in_common.cmp(&self.in_common) {
            Ordering::Greater => {
                *self = Self {
                    at: Some(at),
                    in_common,
                }
            }
            Ordering::Equal => self.at = None,
            Ordering::Less => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::lists::{Order, Reading};
    use super::*;
    use std::cell::Cell;

    thread_local! {
        /// How often somebody has read the words of a row. Each test has a thread of its own.
        static READ: Cell<usize> = const { Cell::new(0) };
    }

    impl Item for &str {
        type Kind = ();

        fn kind(&self) -> Option<()> {
            Some(())
        }

        fn words(&self) -> Vec<(&str, &str)> {
            READ.set(READ.get() + 1);
            self.split(' ').map(|word| ("", word)).collect()
        }

        fn has_both(_: [&Self; 4], _: Reading) -> Result<(), usize> {
            Err(0)
        }

        fn order(_: &[Self], _: &[Self]) -> Order {
            Order::Any
        }

        fn says_something(&self) -> bool {
            true
        }
    }

    /// An element has the words of all that is in it, so reading them can take as long as reading all of a page.
    #[test]
    fn the_words_of_each_row_are_read_once() {
        let rows = ["Map 1", "Poem 2", "Map 1 late", "Poem 2 late"];
        READ.set(0);
        let became = became(&rows.each_ref(), [&[0, 1], &[2, 3]]);
        assert_eq!(became, [(0, 2), (1, 3)].into());
        assert_eq!(READ.get(), rows.len());
    }
}
