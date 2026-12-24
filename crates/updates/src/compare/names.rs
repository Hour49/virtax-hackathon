//! Names of people that only the version shows (spec 05, "Names of people"). On a page that the wish changes
//! anyway a person would be asked, and nobody sees a name that is only in the source.

use super::Found;
use super::types::{CompareInput, Fault, StepKey};
use std::iter::once;

/// The pages are those of A+, B and B+, as they were sent.
pub(super) fn judge(key: &StepKey, input: &CompareInput, pages: [&[u8]; 3]) -> Option<Found> {
    let [a_plus, b, b_plus] = pages.map(|page| letters(&String::from_utf8_lossy(page)));
    let typed = input.typed.get(&key.journey).into_iter().flatten();
    let expected: Vec<_> = typed.chain(once(&a_plus)).chain(once(&b)).collect();
    let others = input.people.iter().filter(|(id, _)| **id != key.person);
    let is_new = |name: &str| has(&b_plus, name) && !expected.iter().any(|text| has(text, name));
    let mut names = others.map(|(_, name)| name);
    names
        .any(|name| is_new(name))
        .then_some(Found::Fault(Fault::Names))
}

/// With each letter in place of its code, such as `&#039;`. A parser leaves the codes in a comment as they are.
fn letters(page: &str) -> String {
    let mut parts = page.split("&#");
    let mut all = parts.next().unwrap_or_default().to_owned();
    for part in parts {
        let code = part.split_once(';');
        let letter = code.and_then(|(code, _)| char::from_u32(code.parse().ok()?));
        match (letter, code) {
            (Some(letter), Some((_, rest))) => all.extend([&*letter.to_string(), rest]),
            _ => all.extend(["&#", part]),
        }
    }
    all
}

/// As a whole: a letter or a digit right beside it makes it a part of another word.
fn has(text: &str, name: &str) -> bool {
    text.match_indices(name).any(|(at, _)| {
        let before = text[..at].chars().next_back();
        let after = text[at + name.len()..].chars().next();
        !before.into_iter().chain(after).any(char::is_alphanumeric)
    })
}
