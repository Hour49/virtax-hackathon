//! Which of several changed items became which one? Neither its place nor its name says that: a release can sort a
//! list in another way and change each row too. If the wish has marked one of them, the mark could then stand at
//! another task, or a message could go to another person.

use super::lists::Item;
use std::cmp::Ordering;
use std::collections::HashMap;
use std::iter::zip;

/// We look at each pair of changed items of one kind, and at each word that the two have in common. This is enough
/// for 200 rows with 98 words that are in all of them, or for 1,400 rows with one. Above that nobody knows which one
/// is which, so nothing that both changed there is ever the same.
const MAX_LOOKS: usize = 4_000_000;

/// An item that changed, with its number.
type Changed<'i, T> = (usize, &'i T);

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
        list.push((number, *item));
    }
    let pairs = kinds.into_values().map(|[gone, come]| pairs(&gone, &come));
    pairs.flatten().collect()
}

/// Two are the same one if they have more words in common than each of them has with any other one. If there is only
/// one of the kind on each side, it is taken for the same one. That can be wrong, but only an ID could tell.
fn pairs<T: Item>(gone: &[Changed<T>], come: &[Changed<T>]) -> Vec<(usize, usize)> {
    if let ([(old, _)], [(new, _)]) = (gone, come) {
        return vec![(*old, *new)];
    }
    let [gone_words, come_words] = [gone, come].map(|items| {
        let words = items.iter().map(|(_, item)| numbers(item.words()));
        words.collect::<Vec<_>>()
    });
    // Which of the new ones have this word, and how often.
    let mut places: HashMap<_, Vec<(usize, usize)>> = HashMap::new();
    for (at, words) in come_words.iter().enumerate() {
        for (word, number) in words {
            places.entry(word).or_default().push((at, *number));
        }
    }
    let shared = gone_words.iter().flat_map(HashMap::keys);
    let shared = shared.filter_map(|word| places.get(word)).map(Vec::len);
    if shared.sum::<usize>() + gone.len() * come.len() > MAX_LOOKS {
        return vec![];
    }
    let mut best_of_new = vec![Best::default(); come.len()];
    let mut best_of_old = Vec::new();
    for (at_old, words) in gone_words.iter().enumerate() {
        let mut in_common = vec![0; come.len()];
        for (word, number) in words {
            for (at_new, other) in places.get(word).into_iter().flatten() {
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
    for (at_old, ((old, _), best)) in zip(gone, best_of_old).enumerate() {
        let new = best
            .at
            .and_then(|at| Some((come.get(at)?, best_of_new.get(at)?)));
        if let Some(((new, _), best)) = new
            && best.at == Some(at_old)
        {
            pairs.push((*old, *new));
        }
    }
    pairs
}

/// How often each word is there.
fn numbers<'a>(words: Vec<(&'a str, &'a str)>) -> HashMap<(&'a str, &'a str), usize> {
    let mut numbers = HashMap::new();
    for word in words {
        *numbers.entry(word).or_insert(0) += 1;
    }
    numbers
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
