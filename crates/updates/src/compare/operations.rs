//! Saves and reads, as our own data service wrote them down. They are compared under the names of the new
//! release.

use super::Found;
use super::became::{MAX_WORDS, Way, Word};
use super::lists::{Item, Looks, Order, Reading, begins_right, same_difference, value_fits};
use super::types::{Fault, Gap, Look};
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use yours_core::formats::release::{
    ContractName, FieldName, OperationKind, OperationName, RenamedOperation,
};
use yours_core::ids::{ClassId, Hash, PersonId};
use yours_core::ports::versions::DataOperation;

/// The reviewed list of a release.
pub(super) struct Renames<'a> {
    /// By the contract and the name from before.
    old: BTreeMap<(&'a ContractName, &'a OperationName), &'a RenamedOperation>,
    /// The same lines, by the new contract and name.
    new: BTreeMap<(&'a ContractName, &'a OperationName), &'a RenamedOperation>,
}

impl<'a> Renames<'a> {
    /// `None`: the list gives two things one name, or one thing two. Some of that shows only in an operation
    /// that has both fields, so it needs all of them before anything is compared.
    pub fn new(
        list: &'a [RenamedOperation],
        operations: impl IntoIterator<Item = &'a DataOperation>,
    ) -> Option<Self> {
        let old = list
            .iter()
            .map(|line| ((&line.from_contract, &line.from), line));
        let new = list
            .iter()
            .map(|line| ((&line.to_contract, &line.to), line));
        let renames = Self {
            old: old.collect(),
            new: new.collect(),
        };
        // All lines lead from other contracts into the same one. So there is no chain and no circle.
        let from: BTreeSet<_> = list.iter().map(|line| &line.from_contract).collect();
        let to: BTreeSet<_> = list.iter().map(|line| &line.to_contract).collect();
        let is_clear = to.len() <= 1
            && from.is_disjoint(&to)
            && [renames.old.len(), renames.new.len()] == [list.len(); 2]
            && list.iter().all(has_clear_fields);
        let mut operations = operations.into_iter();
        (is_clear && operations.all(|operation| renames.read(operation).is_some()))
            .then_some(renames)
    }

    /// `None`: two of its fields would get one name.
    fn read(&self, operation: &'a DataOperation) -> Option<Operation<'a>> {
        let line_in = |lines: &BTreeMap<_, &'a RenamedOperation>| {
            let line = lines.get(&(&operation.contract, &operation.operation));
            line.copied().filter(|line| line.kind == operation.kind)
        };
        let (old, new) = (line_in(&self.old), line_in(&self.new));
        let mut content = BTreeMap::new();
        for (name, value) in &operation.content {
            let name = old
                .and_then(|line| line.renamed_fields.get(name))
                .unwrap_or(name);
            if content.insert(name, Cow::Borrowed(value)).is_some() {
                return None;
            }
        }
        for (name, as_before) in old.iter().flat_map(|line| &line.new_fields) {
            let value = Hash::of(as_before.to_string().as_bytes());
            if content.insert(name, Cow::Owned(value)).is_some() {
                return None;
            }
        }
        // The list doesn't say what the new app does without a new field.
        for name in new.iter().flat_map(|line| line.new_fields.keys()) {
            let null = || Cow::Owned(Hash::of(b"null"));
            content.entry(name).or_insert_with(null);
        }
        let name = match old.or(new) {
            Some(line) => Name::Listed(&line.to),
            None => Name::Unlisted(&operation.operation),
        };
        Some(Operation {
            kind: operation.kind,
            name,
            about: &operation.about,
            classes: &operation.classes,
            content,
            is_allowed: operation.allowed,
        })
    }
}

fn has_clear_fields(line: &RenamedOperation) -> bool {
    let names = || line.renamed_fields.values().chain(line.new_fields.keys());
    names().collect::<BTreeSet<_>>().len() == names().count()
}

/// The new name of an operation. If it is not on the list, an operation of another contract with the same
/// name is the same one. If it is, one that only has the same name is another one.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
enum Name<'a> {
    Listed(&'a OperationName),
    Unlisted(&'a OperationName),
}

#[derive(PartialEq, Eq, Hash)]
struct Operation<'a> {
    kind: OperationKind,
    name: Name<'a>,
    about: &'a [PersonId],
    classes: &'a [ClassId],
    content: BTreeMap<&'a FieldName, Cow<'a, Hash>>,
    is_allowed: bool,
}

impl<'a> Item for Operation<'a> {
    type Kind = Name<'a>;

    fn kind(&self) -> Option<Self::Kind> {
        Some(self.name)
    }

    /// Each value with its name, so a save needs no ways. No field has a space in its name.
    fn words(&self, _: &Looks) -> Vec<Word<'_>> {
        let fields = self.content.iter();
        let fields = fields.map(|(name, value)| [name.as_str(), value.as_str()]);
        let people = self
            .about
            .iter()
            .map(|person| ["a person", person.as_str()]);
        let classes = self.classes.iter().map(|class| ["a class", class.as_str()]);
        let words = people.chain(classes).chain(fields).take(MAX_WORDS);
        let way = Way::default();
        words.map(|bare| Word { way, bare }).collect()
    }

    /// Each change in its own field. Whom it is about and in which class are two more of them.
    fn has_both(four: [&Self; 4], _: Reading) -> Result<(), usize> {
        let [_, _, b, b_plus] = four;
        let fields: BTreeSet<_> = four.iter().flat_map(|save| save.content.keys()).collect();
        let fits = b.name == b_plus.name
            && value_fits(four.map(|save| save.about))
            && value_fits(four.map(|save| save.classes))
            && value_fits(four.map(|save| save.is_allowed))
            && fields
                .into_iter()
                .all(|name| value_fits(four.map(|save| save.content.get(name))));
        if fits { Ok(()) } else { Err(0) }
    }

    /// A save says itself what it is about.
    fn order(_: &[Self], _: &[Self]) -> Order {
        Order::Any
    }

    /// The one beside it can be about the same thing, as a message about a new task.
    fn says_something(&self) -> bool {
        true
    }
}

/// What kind of data was read, if that was allowed, and whose it was: of a person, of a class, or without a
/// name. A list without a name can have more in it than the one of a class.
type Read<'a> = (Name<'a>, bool, Option<&'a PersonId>, Option<&'a ClassId>);

fn reads_of<'a>(read: &Operation<'a>) -> Vec<Read<'a>> {
    let of = |person| {
        let classes = each_or_none(read.classes);
        classes.map(move |class| (read.name, read.is_allowed, person, class))
    };
    each_or_none(read.about).flat_map(of).collect()
}

/// The reads that this one is a part of, and itself: of the same person or without a name, and the same for the class.
/// What was refused is a part of nothing.
fn wholes_of<'a>((name, is_allowed, person, class): Read<'a>) -> impl Iterator<Item = Read<'a>> {
    let wholes = [(person, class), (person, None), (None, class), (None, None)];
    let wholes = wholes.map(|(person, class)| (name, true, person, class));
    wholes.into_iter().filter(move |_| is_allowed)
}

fn each_or_none<T>(list: &[T]) -> impl Iterator<Item = Option<&T>> {
    list.iter().map(Some).chain(list.is_empty().then_some(None))
}

/// What is wrong with the operations of the version. Without a page, they are only the first ones.
pub(super) fn judge<'a>(
    five: [&'a [DataOperation]; 5],
    is_cut_off: bool,
    renames: &Renames<'a>,
) -> Vec<(Found, Option<String>)> {
    let halves = five.map(|all| halves(all, renames));
    let [Some(a), Some(a2), Some(a_plus), Some(b), Some(b_plus)] = halves else {
        return vec![(Found::Gap(Gap::BadRenames), None)];
    };
    let five = [a, a2, a_plus, b, b_plus];
    let saves = judge_saves(five.each_ref().map(|(saves, _)| &saves[..]), is_cut_off);
    let reads = judge_reads(five.each_ref().map(|(_, reads)| &reads[..]), is_cut_off);
    saves.into_iter().chain(reads).collect()
}

/// The saves and the reads of a step, each in their order.
type Halves<'a> = (Vec<Operation<'a>>, Vec<Operation<'a>>);

fn halves<'a>(all: &'a [DataOperation], renames: &Renames<'a>) -> Option<Halves<'a>> {
    let all = all.iter().map(|operation| renames.read(operation));
    let all: Vec<_> = all.collect::<Option<_>>()?;
    Some(
        all.into_iter()
            .partition(|one| one.kind == OperationKind::Write),
    )
}

fn judge_saves(
    [a, a2, a_plus, b, b_plus]: [&[Operation]; 5],
    is_cut_off: bool,
) -> Option<(Found, Option<String>)> {
    if a != a2 {
        return Some((Found::Gap(Gap::ControlsDiffer), None));
    }
    let four = [a, a_plus, b, b_plus];
    let fits = if is_cut_off {
        begins_right(four, &Looks::default())
    } else {
        same_difference(four, &Looks::default())
    };
    let place = |before| Some(format!("save {}", before + 1));
    fits.err()
        .map(|before| (Found::Fault(Fault::Saves), place(before)))
}

/// How often, in which order and with which question does not matter. A part of a right read is no other data. If it is
/// there in place of the whole one, nobody knows if the parts are all of it.
fn judge_reads(five: [&[Operation]; 5], is_cut_off: bool) -> Option<(Found, Option<String>)> {
    let sets = five.map(|reads| reads.iter().flat_map(reads_of).collect::<BTreeSet<_>>());
    let [a, a2, a_plus, b, b_plus] = &sets;
    if a != a2 {
        return Some((Found::Gap(Gap::ControlsDiffer), None));
    }
    let is_right = |read: &Read| {
        let [a, a_plus, b] = [a, a_plus, b].map(|reads| reads.contains(read));
        if a == a_plus { b } else { a_plus }
    };
    let is_in_one = |read: &Read| is_right(read) || wholes_of(*read).any(|whole| is_right(&whole));
    let [.., version] = five;
    let wrong = version
        .iter()
        .position(|read| !reads_of(read).iter().all(is_in_one));
    if let Some(before) = wrong {
        let place = format!("read {}", before + 1);
        return Some((Found::Fault(Fault::Reads), Some(place)));
    }
    if is_cut_off {
        return None;
    }
    // What is right by itself is in nobody's place. A wish that is gone for one person looks like that.
    let new = b_plus.iter().filter(|read| !is_right(read));
    let in_pieces: BTreeSet<_> = new.copied().flat_map(wholes_of).collect();
    let expected = a.iter().chain(a_plus).chain(b);
    let missing = expected.filter(|read| is_right(read) && !b_plus.contains(read));
    let found = missing.map(|read| {
        if in_pieces.contains(read) {
            let look = Found::Look(Look::ReadInPieces);
            (look, "one that is read in pieces")
        } else {
            (Found::Fault(Fault::Reads), "one that is missing")
        }
    });
    let (found, place) = found.max()?;
    Some((found, Some(place.to_owned())))
}
