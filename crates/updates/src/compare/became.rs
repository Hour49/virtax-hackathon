//! Which of several changed items became which one? Neither its place nor its name says that: a release can sort a
//! list in another way and change each row too. If the wish has marked one of them, the mark could then stand at
//! another task, or a message could go to another person.

use super::columns::{self, Column};
use super::lists::{Item, Looks};
use std::cmp::Ordering;
use std::collections::HashMap;
use std::hash::Hash;
use std::iter::zip;
use std::ops::Range;

/// We look at each pair of changed items of one kind, and at each word that the two have in common. This is enough
/// for 200 rows with 98 words that are in all of them, or for 1,400 rows with one. Above that nobody knows which one
/// is which, so nothing that both changed there is ever the same.
const MAX_LOOKS: usize = 4_000_000;

/// A word of an item. The 7 of "Homework 7" is not the 7 of "7 January": two words are the same only if their ways are, too.
#[derive(Clone, Copy)]
pub(super) struct Word<'a> {
    pub way: Way<'a>,
    /// What it is without its way: a name and the word itself. The name is the one of a field in a save, or of an attribute
    /// if the attribute itself is meant.
    pub bare: [&'a str; 2],
}

/// Where in its item a word stands. In a save the name of the field says that, so all words of a save have one way.
#[derive(Clone, Copy, Default, PartialEq, Eq, Hash)]
pub(super) struct Way<'a> {
    pub place: Place<'a>,
    /// The names of all elements around it, as one number.
    pub around: usize,
    /// The number of its column. 0: it stands in no cell.
    pub column: Column,
}

#[derive(Clone, Copy, Default, PartialEq, Eq, Hash)]
pub(super) enum Place<'a> {
    #[default]
    Text,
    Comment,
    Attribute([&'a str; 2]),
}

/// An item that changed, with its number, and how many more of it are in its own list than in the other one.
type Changed<'i, T> = (usize, &'i T, usize);

/// The changed items of one kind by their words. An element has the words of all that is in it, so nobody reads them twice.
struct Rows {
    /// How often each old item has each word, and each new one, in the order of the numbers of the words.
    old: Vec<Vec<(usize, usize)>>,
    new: Vec<Vec<(usize, usize)>>,
    /// By their numbers. Those that differ only in their way stand together.
    words: Vec<Known>,
    /// For each word one after the other: which of the new ones have it, and how often.
    places: Vec<(usize, usize)>,
    /// How often all old ones have a word together, and all new ones, whatever its way is.
    bare: Vec<[usize; 2]>,
}

struct Known {
    /// The number that it has without its way.
    bare: usize,
    /// How often all old ones have it together, and all new ones.
    often: [usize; 2],
    places: Range<usize>,
}

/// A word on the first look: its number without its way, the one of its way, if a new item has it, and which one.
type Seen = (usize, usize, bool, usize);

/// So many words of an item say which one it is, counted from its start. Elements can stand inside each other 256 times,
/// and each one has all the words of those in it.
pub(super) const MAX_WORDS: usize = 200;

/// To read one more word takes as long as so many looks, however short it is. So does going on to the next node.
pub(super) const WORD: usize = 40;

/// Room for the words of two rows on each side. A map that has to grow makes the hashes of all that is in it again.
const ROOM: usize = 4 * MAX_WORDS;

/// What became of the items that changed, by their numbers. Equal items have equal numbers, and `items` has the item
/// of each number. What isn't in the result is gone, or new, or nobody knows.
pub(super) fn became<T: Item>(
    items: &[&T],
    [old, new]: [&[usize]; 2],
    looks: &Looks,
) -> HashMap<usize, usize> {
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
    let known = kinds.into_values();
    let known = known.filter_map(|[gone, come]| pairs(&gone, &come, looks));
    known.flatten().collect()
}

/// Two are the same one if they have more words in common than each of them has with any other one, and no word has moved
/// between them and the others. If there is only one of the kind on each side, it is taken for the same one. That can be
/// wrong, but only an ID could tell. `None`: nobody knows it of any of them.
fn pairs<T: Item>(
    gone: &[Changed<T>],
    come: &[Changed<T>],
    looks: &Looks,
) -> Option<Vec<(usize, usize)>> {
    if let ([(old, ..)], [(new, ..)]) = (gone, come) {
        return Some(vec![(*old, *new)]);
    }
    let rows = Rows::new([gone, come], looks)?;
    let [best_of_old, best_of_new] = rows.most_in_common(looks)?;
    let pairs = zip(gone, best_of_old).enumerate();
    let pairs = pairs.filter_map(|(at_old, ((old, ..), best))| {
        let at_new = best.at?;
        let (new, ..) = come.get(at_new)?;
        let is_both = best_of_new.get(at_new)?.at == Some(at_old);
        let words = [rows.old.get(at_old)?, rows.new.get(at_new)?];
        (is_both && !rows.has_moved(words)).then_some((*old, *new))
    });
    Some(pairs.collect())
}

impl Rows {
    /// `None`: nobody knows which column is which.
    fn new<T: Item>(lists: [&[Changed<T>]; 2], looks: &Looks) -> Option<Self> {
        let (mut all, bare) = read(lists, looks)?;
        // The word, then its way, then the item.
        all.sort_unstable();
        let [mut old, mut new] = lists.map(|items| vec![vec![]; items.len()]);
        let mut bare = vec![[0; 2]; bare];
        let (mut words, mut places) = (vec![], vec![]);
        for same in all.chunk_by(|(word, way, ..), other| (*word, *way) == (other.0, other.1)) {
            let (begin, mut often) = (places.len(), [0; 2]);
            for same in same.chunk_by(PartialEq::eq) {
                let Some((.., is_new, at)) = same.first().copied() else {
                    continue;
                };
                let [of_old, of_new] = &mut often;
                let [gone, come] = lists;
                let (rows, items, often) = if is_new {
                    places.push((at, same.len()));
                    (&mut new, come, of_new)
                } else {
                    (&mut old, gone, of_old)
                };
                if let (Some(row), Some((.., copies))) = (rows.get_mut(at), items.get(at)) {
                    row.push((words.len(), same.len()));
                    *often += same.len() * copies;
                }
            }
            let word = same.first().map_or(0, |(word, ..)| *word);
            if let Some(bare) = bare.get_mut(word) {
                *bare = sum([*bare, often]);
            }
            words.push(Known {
                bare: word,
                often,
                places: begin..places.len(),
            });
        }
        Some(Self {
            old,
            new,
            words,
            places,
            bare,
        })
    }

    /// Which new item has the most words in common with each old one, and which old item with each new one. `None`: nobody
    /// looks at so many.
    fn most_in_common(&self, looks: &Looks) -> Option<[Vec<Best>; 2]> {
        let places = |word: usize| self.places.get(self.words.get(word)?.places.clone());
        let shared = self.old.iter().flatten();
        let shared = shared.map(|(word, _)| places(*word).map_or(0, <[_]>::len));
        let here = shared.sum::<usize>() + self.old.len() * self.new.len();
        if here > MAX_LOOKS {
            return None;
        }
        looks.update(|looks| looks + here);
        let mut best_of_new = vec![Best::default(); self.new.len()];
        let mut best_of_old = Vec::new();
        for (at_old, old) in self.old.iter().enumerate() {
            let mut in_common = vec![0; self.new.len()];
            for (word, number) in old {
                for (at_new, other) in places(*word).into_iter().flatten() {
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
        Some([best_of_old, best_of_new])
    }

    /// These two have lost a word that all others together have more often now, or the other way round. Then the old one can
    /// have become one of the others: if a release moves every date by a day, a task can have more words in common with the
    /// new row of the task before it than with its own. A word that is gone everywhere, or new everywhere, says nothing.
    ///
    /// It is asked with the way of the word and without it. A title that has moved into another row can stand in another
    /// element there. And if its number is a day too, there can be as many of that number as before, only at other ways.
    fn has_moved(&self, [old, new]: [&Vec<(usize, usize)>; 2]) -> bool {
        let old = old.iter().map(|(word, number)| (*word, [*number, 0]));
        let new = new.iter().map(|(word, number)| (*word, [0, *number]));
        let mut here: Vec<_> = old.chain(new).collect();
        here.sort_by_key(|(word, _)| *word);
        let known = |(word, _): &(usize, _)| self.words.get(*word);
        let bare = |one: &(usize, _)| known(one).map(|word| word.bare);
        let mut with_way = here.chunk_by(|(one, _), (other, _)| one == other);
        let mut without = here.chunk_by(|one, other| bare(one) == bare(other));
        with_way.any(|same| moves(same, same.first().and_then(known).map(|word| word.often)))
            || without.any(|same| {
                let word = same.first().and_then(bare);
                moves(same, word.and_then(|word| self.bare.get(word)).copied())
            })
    }
}

/// How often these two have the word, and how often all have it: both first in the old rows and then in the new ones.
fn moves(here: &[(usize, [usize; 2])], all: Option<[usize; 2]>) -> bool {
    let here = here.iter().map(|(_, often)| *often);
    let [in_old, in_new] = here.fold([0; 2], |one, other| sum([one, other]));
    in_old != in_new
        && all.is_some_and(|[all_old, all_new]| {
            // The others had it `all_old - in_old` times and have it `all_new - in_new` times.
            (all_new + in_old).cmp(&(all_old + in_new)) == in_old.cmp(&in_new)
        })
}

fn sum([[one_old, one_new], [other_old, other_new]]: [[usize; 2]; 2]) -> [usize; 2] {
    [one_old + other_old, one_new + other_new]
}

/// All words of the old items and of the new ones, and how many different ones there are without their ways. `None`: nobody
/// knows which column is which.
fn read<T: Item>([gone, come]: [&[Changed<T>]; 2], looks: &Looks) -> Option<(Vec<Seen>, usize)> {
    let mut words = HashMap::with_capacity(ROOM);
    let mut ways = HashMap::with_capacity(ROOM);
    let mut all = Vec::with_capacity(ROOM);
    let (mut in_cells, mut is_whole) = (Vec::new(), true);
    for (is_new, items) in [(false, gone), (true, come)] {
        for (at, (_, item, _)) in items.iter().enumerate() {
            // Most words have the same way as the one before them.
            let mut last = None;
            let of_item = item.words(looks);
            looks.update(|looks| looks + WORD * of_item.len());
            is_whole &= of_item.len() < MAX_WORDS;
            for Word { way, bare } in of_item {
                let of_way = match last {
                    Some((last, number)) if last == way => number,
                    _ => number_of(way, &mut ways),
                };
                last = Some((way, of_way));
                let word = number_of(bare, &mut words);
                if way.column > 0 {
                    in_cells.push((word, is_new, way.column));
                }
                all.push((word, of_way, is_new, at));
            }
        }
    }
    let columns = columns::became(in_cells, looks)?;
    if !columns.is_empty() {
        with_old_columns(&mut all, &mut ways, &columns);
    }
    // Of a longer item nobody knows if a way is gone, or only stands too far down now.
    if is_whole {
        let replaced = replaced(&ways, &all);
        for (_, way, ..) in &mut all {
            *way = replaced.get(way).copied().unwrap_or(*way);
        }
    }
    Some((all, words.len()))
}

/// The new items call each column by its old number. So a way stays the same one if only its column has another number now.
fn with_old_columns<'a>(
    all: &mut [Seen],
    ways: &mut HashMap<Way<'a>, usize>,
    columns: &HashMap<Column, Column>,
) {
    let renamed = ways.iter().filter_map(|(way, number)| {
        let column = *columns.get(&way.column)?;
        Some((*number, Way { column, ..*way }))
    });
    let renamed = renamed.collect::<Vec<_>>().into_iter();
    let renamed: HashMap<_, _> = renamed
        .map(|(number, way)| (number, number_of(way, ways)))
        .collect();
    for (_, way, ..) in all.iter_mut().filter(|(.., is_new, _)| *is_new) {
        *way = renamed.get(way).copied().unwrap_or(*way);
    }
}

/// A release can put all titles into another element. So if exactly one way of the old rows is in no new one, and exactly one
/// way of the new rows was in no old one, the two count as one: the number of the new way, and the one of the old way for it.
/// Texts, comments and each attribute are asked on their own.
fn replaced(ways: &HashMap<Way, usize>, all: &[Seen]) -> HashMap<usize, usize> {
    // Does an old item have it, and a new one?
    let mut has = vec![[false; 2]; ways.len()];
    for (_, way, is_new, _) in all {
        if let Some([old, new]) = has.get_mut(*way) {
            *if *is_new { new } else { old } = true;
        }
    }
    let mut changed: HashMap<_, [Vec<usize>; 2]> = HashMap::new();
    for (way, number) in ways {
        let is_new = match has.get(*number) {
            Some([true, false]) => false,
            Some([false, true]) => true,
            // It stays. Or only the number of its column was another one.
            _ => continue,
        };
        let [gone, new] = changed.entry(way.place).or_default();
        if is_new { new } else { gone }.push(*number);
    }
    let replaced = changed.into_values();
    let replaced = replaced.filter_map(|[gone, new]| match (&gone[..], &new[..]) {
        ([gone], [new]) => Some((*new, *gone)),
        _ => None,
    });
    replaced.collect()
}

fn number_of<T: Eq + Hash>(one: T, numbers: &mut HashMap<T, usize>) -> usize {
    let next = numbers.len();
    *numbers.entry(one).or_insert(next)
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

        fn words(&self, _: &Looks) -> Vec<Word<'_>> {
            READ.set(READ.get() + 1);
            let way = Way::default();
            let words = self.split(' ').map(|word| ["", word]);
            words.map(|bare| Word { way, bare }).collect()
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
        let became = became(&rows.each_ref(), [&[0, 1], &[2, 3]], &Looks::default());
        assert_eq!(became, [(0, 2), (1, 3)].into());
        assert_eq!(READ.get(), rows.len());
    }
}
