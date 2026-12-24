//! The style files of a page, line by line.

use super::Found;
use super::lists::{Item, Reading, is_like, same_difference, value_fits};
use super::types::{Fault, Look};
use std::collections::{BTreeMap, BTreeSet};

/// Its bytes, because nobody says that a style file is text.
#[derive(PartialEq, Eq, Hash)]
struct Line<'a>(&'a [u8]);

impl Item for Line<'_> {
    type Kind = ();

    fn kind(&self) -> Option<()> {
        None
    }

    fn has_both(_: [&Self; 4], _: Reading) -> Result<(), usize> {
        Err(0)
    }

    fn last_wins(&self) -> bool {
        true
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
    judged.flatten().collect()
}

/// What is wrong with one file, and in which line of it. `None` among the five: the page has no such file.
fn file([a, a2, a_plus, b, b_plus]: [Option<&[u8]>; 5]) -> Option<(Found, usize)> {
    let line = |fits: Result<(), usize>| fits.err().unwrap_or(0) + 1;
    let differs = |right, found| line(is_like(&lines(right), &lines(found)));
    if a != a2 {
        return Some((Found::Look(Look::Noise), differs(a, a2)));
    }
    if a == a_plus {
        // A wish that was built again can bring its file under another name.
        let found = if a.is_none() && b.is_none() {
            Found::Look(Look::LooksDifferent)
        } else {
            Found::Fault(Fault::Styles)
        };
        return (b != b_plus).then(|| (found, differs(b, b_plus)));
    }
    let four = [a, a_plus, b, b_plus];
    let [a, a_plus, b, b_plus] = &four.map(lines);
    let fits = same_difference([a, a_plus, b, b_plus]);
    let is_same = fits.is_ok() && value_fits(four.map(|file| file.is_some()));
    (!is_same).then(|| (Found::Look(Look::LooksDifferent), line(fits)))
}

fn lines(file: Option<&[u8]>) -> Vec<Line<'_>> {
    let lines = file
        .into_iter()
        .flat_map(|css| css.split(|byte| *byte == b'\n'));
    lines.map(Line).collect()
}
