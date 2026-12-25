//! Does the version change a list in the same way as the wish did in the old app? The list is a part of a
//! page, a style file or the saves of a step.
//!
//! What is right is a three-way merge: the list of the old app, with all that the wish changed and all that
//! the release changed. Nobody merges anything here. We go through the list of the version and stop at the
//! first item that is wrong. What changed is read from the other three alone, so the version has no say in
//! what it is compared with.

use super::became::{Word, became};
use std::cell::Cell;
use std::collections::HashMap;
use std::hash::Hash;
use std::iter::zip;
use std::ops::Range;

/// The table of two lists has a byte for each pair of items, so this is 16 MB, or two lists of 4,000. If the
/// wish and the release both changed a longer one, we don't find out what is right there, and it is never
/// the same: about a page or a style file a person decides, and saves have failed.
const MAX_PAIRS: usize = 16_000_000;

/// How much all lists of a page were looked at so far: a pair of items in a table is one look, and so are a row that has a
/// word of another one, and a letter that is read.
pub(super) type Looks = Cell<usize>;

/// A page can have many lists, and they can stand inside each other 250 times. So all of them together have a limit too. One
/// list of 4,000 that both sides change needs 128 million, and a debug build does all of them in about five seconds. Above
/// that it is as with a list that is too long: nobody finds out what is right on this page.
const MAX_LOOKS: usize = 200_000_000;

/// A node of a page, a line of a style file, or a save.
///
/// An `Err` always says how many nodes, lines or saves of the version come before the first wrong one.
pub(super) trait Item: Eq + Hash {
    type Kind: Eq + Hash;

    /// An item can become another one of its kind. `None`: it can only come and go.
    fn kind(&self) -> Option<Self::Kind>;

    /// Its first words and values, at any depth, each with the place where it stands: about `MAX_WORDS`. If several items of
    /// one kind have changed, these say which one became which.
    fn words(&self, looks: &Looks) -> Vec<Word<'_>>;

    /// The wish and the release both changed this item. Does the version, the last of the four, have both
    /// changes?
    fn has_both(four: [&Self; 4], reading: Reading) -> Result<(), usize>;

    /// The wish and the release both added something at one place, and no recording says which one comes first.
    fn order(wish: &[Self], release: &[Self]) -> Order
    where
        Self: Sized;

    /// Could what stands beside this item belong to it, like a line below the name of a task? Not if it says nothing, as a
    /// space or an empty line.
    fn says_something(&self) -> bool;

    /// How many nodes, lines or saves it is.
    fn size(&self) -> usize {
        1
    }

    /// How much of the other one is as in this one, until the first difference.
    fn same_until(&self, _: &Self) -> usize {
        0
    }
}

/// Which one may come first, if the wish and the release both added something at one place?
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Order {
    /// Either of them, as with two links in a menu.
    Any,
    /// Only the release's, because the last one wins there.
    WishLast,
    /// Nobody knows. If the wish has put a mark there and the release a record, the mark could stand at that one now.
    Unknown,
}

/// If one of two equal items is gone, nobody can say which one. So a list can often be read in several ways. The
/// wish and the release are always read in the same one, so they never keep another one of two equal items for no
/// reason.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Reading<'a> {
    /// It goes from the end to the start. So of two equal items the last one stays, and not the first one.
    is_backwards: bool,
    /// If either the old item can be gone or the new one can have come, it has come.
    comes_first: bool,
    /// All readings count together.
    looks: &'a Looks,
}

/// The ends of all ways.
fn readings(looks: &Looks) -> [Reading<'_>; 4] {
    let [backwards, forwards] = [true, false];
    let reading = |is_backwards, comes_first| Reading {
        is_backwards,
        comes_first,
        looks,
    };
    [
        reading(forwards, false),
        reading(forwards, true),
        reading(backwards, false),
        reading(backwards, true),
    ]
}

/// The lists are those of A, A+, B and B+. All readings have to say that it is right. If only some do, it isn't
/// clear which item the wish or the release changed.
pub(super) fn same_difference<T: Item>(four: [&[T]; 4], looks: &Looks) -> Result<(), usize> {
    readings(looks)
        .into_iter()
        .try_for_each(|reading| fits(four, reading))
}

/// The version's list was cut off, so it only has to begin like a right one. Here one reading is enough,
/// because what can be right is no fault.
pub(super) fn begins_right<T: Item>(four: [&[T]; 4], looks: &Looks) -> Result<(), usize> {
    let mut found = Err(0);
    for reading in readings(looks) {
        found = walk(four, reading, true);
        if found.is_ok() {
            break;
        }
    }
    found
}

/// The same with one reading, for a list inside of an item.
pub(super) fn fits<T: Item>(four: [&[T]; 4], reading: Reading) -> Result<(), usize> {
    walk(four, reading, false)
}

/// For a list that the wish does not change.
pub(super) fn is_like<T: Item>(right: &[T], found: &[T]) -> Result<(), usize> {
    let mut version = Version::new(found, false);
    version.has(right)?;
    version.ends()
}

/// One value, such as an attribute or a field of a save, in A, A+, B and B+. If both the wish and the release
/// changed it, nobody knows what is right.
pub(super) fn value_fits<T: PartialEq>([a, a_plus, b, b_plus]: [T; 4]) -> bool {
    if a == a_plus {
        b_plus == b
    } else {
        a == b && b_plus == a_plus
    }
}

fn walk<T: Item>(four: [&[T]; 4], reading: Reading, is_cut_off: bool) -> Result<(), usize> {
    let [a, a_plus, b, b_plus] = four;
    let mut version = Version::new(b_plus, is_cut_off);
    if a == a_plus {
        version.has(b)?;
        return version.ends();
    }
    if a == b {
        version.has(a_plus)?;
        return version.ends();
    }
    let changes = |new| Changes::new(a, new, reading);
    let (Some(wish), Some(release)) = (changes(a_plus), changes(b)) else {
        // Too long. The number only says where the version is no longer like the new app.
        version.has(b)?;
        return Err(version.right);
    };
    // Of a list that was cut off, only what can't be right is a fault. So nobody asks there if a place is known.
    let is_sorted = !is_cut_off && (wish.is_sorted || release.is_sorted);
    let mut by_wish = wish.places.iter().peekable();
    let mut by_release = release.places.iter().peekable();
    let mut done = 0;
    while by_wish.peek().is_some() || by_release.peek().is_some() {
        let w = by_wish.next_if(|w| by_release.peek().is_none_or(|r| !r.is_before(w)));
        let r = by_release.next_if(|r| w.is_none_or(|w| !w.is_before(r)));
        let places = [w, r].into_iter().flatten().map(|change| &change.old);
        let begin = places.clone().map(|place| place.start).min();
        version.has(part(a, done..begin.unwrap_or(done)))?;
        done = places.map(|place| place.end).max().unwrap_or(done);
        let is_known =
            is_cut_off || w.is_none_or(|w| release.knows(w)) && r.is_none_or(|r| wish.knows(r));
        match (w, r) {
            _ if !is_known => version.stops()?,
            (Some(w), Some(r)) if w.old.is_empty() && r.old.is_empty() && !is_sorted => {
                version.has_new_of_both(part(a_plus, w.new.clone()), part(b, r.new.clone()))?;
            }
            (Some(w), Some(r)) => version.has_both([a, a_plus, b], [w, r], reading)?,
            (Some(w), None) => version.has(part(a_plus, w.new.clone()))?,
            (None, Some(r)) => version.has(part(b, r.new.clone()))?,
            (None, None) => {}
        }
    }
    version.has(part(a, done..a.len()))?;
    version.ends()?;
    is_as_often([a_plus, b, b_plus], is_cut_off)
}

/// How often is an element, a text or a save there? It has to be between the numbers of the other two.
/// - More often than in both: the wish and the release have both brought it. The new app does by itself what the
///   wish did, and a message could be sent twice.
/// - Less often than in both: of two equal ones, each has taken away another one. Both still save something that the
///   version would never save.
///
/// Nobody knows what is right then. What has no kind doesn't count here, such as a space or the line of a style file: a
/// `}` comes and goes with many changes.
fn is_as_often<T: Item>([a_plus, b, b_plus]: [&[T]; 3], is_cut_off: bool) -> Result<(), usize> {
    let [wish, release] =
        [a_plus, b].map(|list| how_often(list.iter().filter(|item| item.kind().is_some())));
    let mut found = HashMap::new();
    let mut before = 0;
    for item in b_plus {
        // What neither of them has is one item with the changes of both.
        if let Some(most) = wish.get(item).max(release.get(item)) {
            let number = found.entry(item).or_insert(0);
            *number += 1;
            if *number > *most {
                return Err(before);
            }
        }
        before += item.size();
    }
    let is_missing = |(item, number)| release.get(item).min(Some(number)) > found.get(item);
    if !is_cut_off && wish.iter().any(is_missing) {
        return Err(before);
    }
    Ok(())
}

/// How often each of them is there.
pub(super) fn how_often<T: Eq + Hash>(items: impl IntoIterator<Item = T>) -> HashMap<T, usize> {
    let mut numbers = HashMap::new();
    for item in items {
        *numbers.entry(item).or_insert(0) += 1;
    }
    numbers
}

/// The list of the version, on the way through it.
struct Version<'a, T> {
    left: &'a [T],
    /// How much was right until here.
    right: usize,
    /// What is missing at its end could still have come.
    is_cut_off: bool,
}

impl<'a, T: Item> Version<'a, T> {
    fn new(left: &'a [T], is_cut_off: bool) -> Self {
        Self {
            left,
            right: 0,
            is_cut_off,
        }
    }

    /// These come next.
    fn has(&mut self, items: &[T]) -> Result<(), usize> {
        for item in items {
            let Some((found, left)) = self.left.split_first() else {
                return self.stops();
            };
            if found != item {
                return Err(self.right + item.same_until(found));
            }
            self.left = left;
            self.right += found.size();
        }
        Ok(())
    }

    /// The wish and the release both changed something that was here.
    fn has_both(
        &mut self,
        [a, a_plus, b]: [&[T]; 3],
        [w, r]: [&Change; 2],
        reading: Reading,
    ) -> Result<(), usize> {
        let old = part(a, w.old.clone());
        let (wish, release) = (part(a_plus, w.new.clone()), part(b, r.new.clone()));
        match (old, wish, release) {
            ([a], [a_plus], [b]) if w.same_kind && r.same_kind => {
                let Some((found, left)) = self.left.split_first() else {
                    return self.stops();
                };
                T::has_both([a, a_plus, b, found], reading)
                    .map_err(|inside| self.right + inside)?;
                self.left = left;
                self.right += found.size();
                Ok(())
            }
            _ => self.stops(),
        }
    }

    /// Both added something here. If all of it is the same, nobody knows if it should be there twice, and here that is
    /// so for a space or a line too.
    fn has_new_of_both(&mut self, wish: &[T], release: &[T]) -> Result<(), usize> {
        let order = T::order(wish, release);
        if wish == release || order == Order::Unknown {
            return self.stops();
        }
        let is_enough = self.is_cut_off || self.left.len() >= wish.len() + release.len();
        let mut wish_first = zip(self.left, wish.iter().chain(release));
        if order == Order::Any && is_enough && wish_first.all(|(found, item)| found == item) {
            self.has(wish)?;
            self.has(release)
        } else {
            self.has(release)?;
            self.has(wish)
        }
    }

    /// Nothing right can come next.
    fn stops(&self) -> Result<(), usize> {
        if self.is_cut_off && self.left.is_empty() {
            Ok(())
        } else {
            Err(self.right)
        }
    }

    fn ends(&self) -> Result<(), usize> {
        if self.left.is_empty() {
            Ok(())
        } else {
            Err(self.right)
        }
    }
}

fn part<T>(list: &[T], place: Range<usize>) -> &[T] {
    list.get(place).unwrap_or_default()
}

/// One place where a list became another one.
#[derive(Debug, PartialEq, Eq)]
struct Change {
    /// What was there. Empty: something came in front of this item.
    old: Range<usize>,
    new: Range<usize>,
    /// One item became another one of its kind, and we know that it is this one.
    same_kind: bool,
}

impl Change {
    /// Neither is before the other one if they overlap, or if both only add something at the same place.
    fn is_before(&self, other: &Self) -> bool {
        self.old.end <= other.old.start && self.old != other.old
    }
}

/// What the wish or the release has done with a list.
struct Changes {
    places: Vec<Change>,
    /// Something is gone at one place, and something has come at another one. It can be the same thing.
    is_sorted: bool,
    /// Is this item of the old list surely there still? `None`: it says nothing.
    stays: Vec<Option<bool>>,
}

impl Changes {
    /// `None`: the lists are too long, or all that is on the page together.
    fn new<T: Item>(old: &[T], new: &[T], reading: Reading) -> Option<Self> {
        let pairs = stays(old, new, reading)?;
        let places = places(old, new, &pairs);
        let is_sorted = is_sorted(old, new, &places);
        // In a sorted list, one of several equal items could have been any of them.
        let numbers = is_sorted.then(|| [old, new].map(how_often));
        // Each item is asked only once, because the answer can take as long as reading all of an element.
        let answers = old
            .iter()
            .map(|item| item.says_something().then_some(false));
        let mut stays: Vec<_> = answers.collect();
        for (at_old, at_new) in pairs {
            let is_sure = numbers.as_ref().is_none_or(|[in_old, in_new]| {
                let is_once = |numbers: &HashMap<_, _>, item| numbers.get(item) == Some(&1);
                let (Some(old), Some(new)) = (old.get(at_old), new.get(at_new)) else {
                    return false;
                };
                is_once(in_old, old) && is_once(in_new, new)
            });
            if let Some(Some(stays)) = stays.get_mut(at_old) {
                *stays = is_sure;
            }
        }
        Some(Self {
            places,
            is_sorted,
            stays,
        })
    }

    /// The other side changes something at this place. Is it clear where that is after the changes of this side?
    ///
    /// What it changes or takes away has to be there still. What it adds can belong to what stands before it or to what
    /// stands after it, so both have to be there still. An item that says nothing is only known by these two as well.
    fn knows(&self, change: &Change) -> bool {
        let Range { start, end } = change.old;
        let places = [0..start, start..end, end..self.stays.len()];
        let [before, here, after] = places.map(|place| part(&self.stays, place));
        let mut items: Vec<_> = here.iter().flatten().collect();
        let adds = !change.same_kind && !change.new.is_empty();
        if adds || items.len() < here.len() {
            items.extend(before.iter().rev().find_map(Option::as_ref));
            items.extend(after.iter().find_map(Option::as_ref));
        }
        items.into_iter().all(|is_sure| *is_sure)
    }
}

/// Something is gone at one place, and something has come at another one.
fn is_sorted<T: Item>(old: &[T], new: &[T], places: &[Change]) -> bool {
    let has = |list, place: &Range<usize>| part(list, place.clone()).iter().any(T::says_something);
    let (mut has_gone, mut has_come) = (false, false);
    for change in places.iter().filter(|change| !change.same_kind) {
        let (goes, comes) = (has(old, &change.old), has(new, &change.new));
        if has_gone && comes || has_come && goes {
            return true;
        }
        has_gone |= goes;
        has_come |= comes;
    }
    false
}

/// All that lies between the items that stay, and those of them that are another one now.
fn places<T: Item>(old: &[T], new: &[T], stays: &[(usize, usize)]) -> Vec<Change> {
    let mut places = Vec::new();
    let (mut from_old, mut from_new) = (0, 0);
    let end = (old.len(), new.len());
    for (at_old, at_new) in stays.iter().copied().chain([end]) {
        if from_old < at_old || from_new < at_new {
            places.push(Change {
                old: from_old..at_old,
                new: from_new..at_new,
                same_kind: false,
            });
        }
        if old.get(at_old) != new.get(at_new) {
            places.push(Change {
                old: at_old..at_old + 1,
                new: at_new..at_new + 1,
                same_kind: true,
            });
        }
        (from_old, from_new) = (at_old + 1, at_new + 1);
    }
    places
}

/// Which item stays as which one, in this reading. `None` as in `Changes`.
fn stays<T: Item>(old: &[T], new: &[T], reading: Reading) -> Option<Vec<(usize, usize)>> {
    if !reading.is_backwards {
        let [old, new] = [old, new].map(|list| list.iter().collect::<Vec<_>>());
        return pairs(&old, &new, reading);
    }
    let [last_old, last_new] = [old, new].map(|list| list.len().saturating_sub(1));
    let [old, new] = [old, new].map(|list| list.iter().rev().collect::<Vec<_>>());
    let pairs = pairs(&old, &new, reading)?.into_iter().rev();
    Some(
        pairs
            .map(|(at_old, at_new)| (last_old - at_old, last_new - at_new))
            .collect(),
    )
}

/// Which item stays as which one: as many equal ones as possible, and then as many as possible of those that became
/// another one. If there are several ways, the earliest. `None` as in `Changes`.
fn pairs<T: Item>(old: &[&T], new: &[&T], reading: Reading) -> Option<Vec<(usize, usize)>> {
    let same = zip(old, new).take_while(|(old, new)| old == new).count();
    let (old, new) = (part(old, same..old.len()), part(new, same..new.len()));
    let size = old.len().saturating_mul(new.len());
    if size > MAX_PAIRS {
        return None;
    }
    let ([old, new], items) = numbers([old, new]);
    let became = became(&items, [&old, &new], reading.looks);
    reading.looks.update(|looks| looks + size);
    // Nobody asks before all kinds are done: they come in another order each time, and equal pages need an equal answer.
    if reading.looks.get() > MAX_LOOKS {
        return None;
    }
    let moves = table(&old, &new, &became, reading);
    let mut pairs: Vec<_> = (0..same).map(|at| (at, at)).collect();
    let (mut at_old, mut at_new) = (0, 0);
    while at_old < old.len() && at_new < new.len() {
        match moves.get(at_old * new.len() + at_new) {
            Some(Move::Stays) => {
                pairs.push((same + at_old, same + at_new));
                at_old += 1;
                at_new += 1;
            }
            Some(Move::Goes) => at_old += 1,
            Some(Move::Comes) | None => at_new += 1,
        }
    }
    Some(pairs)
}

/// Equal items have equal numbers, so the table only compares numbers. With them comes the item of each number.
fn numbers<'a, T: Item>(lists: [&[&'a T]; 2]) -> ([Vec<usize>; 2], Vec<&'a T>) {
    let (mut numbers, mut items) = (HashMap::new(), Vec::new());
    let lists = lists.map(|list| {
        let number = |item: &&'a T| {
            *numbers.entry(*item).or_insert_with(|| {
                items.push(*item);
                items.len() - 1
            })
        };
        list.iter().map(number).collect()
    });
    (lists, items)
}

/// What happens next, seen from one item of each list.
#[derive(Clone, Copy)]
enum Move {
    /// The one stays as the other one.
    Stays,
    /// The one of the old list is gone.
    Goes,
    /// The one of the new list is new.
    Comes,
}

/// The best move for each pair of items, row by row. It is filled from its end, so that the way through it
/// begins at the start.
fn table(
    old: &[usize],
    new: &[usize],
    became: &HashMap<usize, usize>,
    reading: Reading,
) -> Vec<Move> {
    let mut moves = vec![Move::Goes; old.len() * new.len()];
    if moves.is_empty() {
        return moves;
    }
    // One equal item counts more than all that became another one.
    let equal = old.len().min(new.len()) + 1;
    // What the rest of both lists is worth, from each item of `new` on.
    let mut worths = vec![0; new.len()];
    for (row, old) in zip(moves.chunks_exact_mut(new.len()), old).rev() {
        let (mut after_new, mut after_both) = (0, 0);
        let now = became.get(old);
        for ((best, worth), new) in zip(zip(row, &mut worths), new).rev() {
            let after_old = *worth;
            let pair = if old == new {
                equal
            } else {
                usize::from(now == Some(new))
            };
            (*best, *worth) = if pair > 0 && pair + after_both >= after_old.max(after_new) {
                (Move::Stays, pair + after_both)
            } else if after_old > after_new || (after_old == after_new && !reading.comes_first) {
                (Move::Goes, after_old)
            } else {
                (Move::Comes, after_new)
            };
            (after_both, after_new) = (after_old, *worth);
        }
    }
    moves
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    thread_local! {
        /// How often an item was asked if it says something. Each test has a thread of its own.
        static QUESTIONS: Cell<usize> = const { Cell::new(0) };
    }

    impl Item for usize {
        type Kind = ();

        fn kind(&self) -> Option<()> {
            None
        }

        fn words(&self, _: &Looks) -> Vec<Word<'_>> {
            vec![]
        }

        fn has_both(_: [&Self; 4], _: Reading) -> Result<(), usize> {
            Err(0)
        }

        fn order(_: &[Self], _: &[Self]) -> Order {
            Order::Any
        }

        fn says_something(&self) -> bool {
            QUESTIONS.set(QUESTIONS.get() + 1);
            false
        }
    }

    /// The wish changes the first item and the release the last one. So each needs a table of the whole list once,
    /// and 4,000 items are the most that fit. Above that nothing is the same, whatever the version has.
    #[test]
    fn a_list_that_is_too_long_is_never_the_same() {
        for (length, is_same) in [(4_000, true), (4_001, false)] {
            let old: Vec<_> = (0..length).collect();
            let new_start = [&[length], &old[1..]].concat();
            let new_end = [&old[..length - 1], &[length + 1]].concat();
            let both = [&[length], &old[1..length - 1], &[length + 1]].concat();
            let is_right = |version: &[usize]| {
                let four = [&old[..], &new_start, &new_end, version];
                same_difference(four, &Looks::default()).is_ok()
            };
            assert_eq!(is_right(&both), is_same, "{length}");
            for wrong in [&old, &new_start, &new_end] {
                assert!(!is_right(wrong), "{length}");
            }
        }
    }

    /// An answer can take as long as reading all of an element. So nobody asks all items again for each change.
    #[test]
    fn ten_times_as_many_items_are_asked_ten_times_as_often() {
        let questions = |times: usize| {
            let four = [&[0, 0][..], &[0, 1, 0], &[0, 0, 2], &[0, 1, 0, 2]];
            let four = four.map(|list| list.repeat(times));
            QUESTIONS.set(0);
            assert_eq!(
                same_difference(four.each_ref().map(|list| &list[..]), &Looks::default()),
                Ok(())
            );
            QUESTIONS.get()
        };
        assert_eq!(questions(100), 10 * questions(10));
    }
}
