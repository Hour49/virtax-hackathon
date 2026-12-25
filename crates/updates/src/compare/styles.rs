//! The style files of a page, line by line.

use super::Found;
use super::became::Word;
use super::lists::{Item, Looks, Order, Reading, same_difference, value_fits};
use super::types::{Fault, Look};
use super::unrecorded;
use std::collections::{BTreeMap, BTreeSet};
use std::iter::zip;

/// Far more than an app has in one file. A version can send five million empty lines, and as a list they would
/// take 80 MB. If the wish and the release both changed a longer file, a person decides.
const MAX_LINES: usize = 100_000;

/// Its bytes, because nobody says that a style file is text.
#[derive(PartialEq, Eq, Hash)]
struct Line<'a>(&'a [u8]);

impl Item for Line<'_> {
    type Kind = ();

    fn kind(&self) -> Option<()> {
        None
    }

    /// A line can only come and go, so nobody asks.
    fn words(&self, _: &Looks) -> Vec<Word<'_>> {
        vec![]
    }

    fn has_both(_: [&Self; 4], _: Reading) -> Result<(), usize> {
        Err(0)
    }

    fn order(_: &[Self], _: &[Self]) -> Order {
        Order::WishLast
    }

    fn says_something(&self) -> bool {
        false
    }
}

/// The page chose the addresses, so a file only gets its number among all of them.
pub(super) fn judge(five: [&BTreeMap<String, Vec<u8>>; 5]) -> Vec<(Found, String)> {
    let addresses: BTreeSet<_> = five.iter().flat_map(|files| files.keys()).collect();
    let judged = addresses.into_iter().enumerate().map(|(before, address)| {
        let files = five.map(|files| files.get(address).map(|css| &css[..]));
        let (found, line) = file(files)?;
        let number = before + 1;
        Some((found, format!("style file {number}, line {line}")))
    });
    let [.., in_app, in_version] = five;
    let loads = unrecorded::judge_styles([in_app, in_version]);
    judged.flatten().chain(loads).collect()
}

/// What is wrong with one file, and in which line of it. `None` among the five: the page has no such file.
fn file([a, a2, a_plus, b, b_plus]: [Option<&[u8]>; 5]) -> Option<(Found, usize)> {
    let has = |right, fault| (b_plus != right).then(|| (fault, first_difference(right, b_plus)));
    let different = Found::Look(Look::LooksDifferent);
    if a != a2 {
        return Some((Found::Look(Look::Noise), first_difference(a, a2)));
    }
    if a == a_plus {
        // A wish that was built again can bring its file under another name.
        let is_new = a.is_none() && b.is_none();
        let fault = Found::Fault(Fault::Styles);
        return has(b, if is_new { different } else { fault });
    }
    if a == b {
        return has(a_plus, different);
    }
    let four = [a, a_plus, b, b_plus];
    let [Some(a), Some(a_plus), Some(b_lines), Some(version)] = &four.map(lines) else {
        return Some((different, first_difference(b, b_plus)));
    };
    let fits = same_difference([a, a_plus, b_lines, version], &Looks::default());
    let is_same = fits.is_ok() && value_fits(four.map(|file| file.is_some()));
    (!is_same).then(|| (different, fits.err().unwrap_or(0) + 1))
}

fn split(file: Option<&[u8]>) -> impl Iterator<Item = &[u8]> {
    let file = file.into_iter();
    file.flat_map(|css| css.split(|byte| *byte == b'\n'))
}

/// `None`: these are too many.
fn lines(file: Option<&[u8]>) -> Option<Vec<Line<'_>>> {
    let lines: Vec<_> = split(file).take(MAX_LINES + 1).map(Line).collect();
    (lines.len() <= MAX_LINES).then_some(lines)
}

/// The number of the first line that is another one. It makes no lists, because the files can be of any length.
fn first_difference(right: Option<&[u8]>, found: Option<&[u8]>) -> usize {
    let both = zip(split(right), split(found));
    both.take_while(|(right, found)| right == found).count() + 1
}
