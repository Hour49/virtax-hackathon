//! Names of people that only the version shows (spec 05, "Names of people"). On a page that the wish changes
//! anyway a person would be asked, and nobody sees a name that is only in the source.

use super::Found;
use super::step::Finding;
use super::types::{CompareInput, Fault, StepKey};

/// The pages are those of A+, B and B+, as they were sent.
pub(super) fn judge(key: &StepKey, input: &CompareInput, pages: [&[u8]; 3]) -> Option<Finding> {
    // The app writes O'Vale like this. A parser leaves such a code in a comment as it is.
    let text = |page| String::from_utf8_lossy(page).replace("&#039;", "'");
    let [a_plus, b, b_plus] = pages.map(|page| text(page).replace("&#39;", "'"));
    let mut expected = input.typed.get(&key.journey).cloned().unwrap_or_default();
    expected.extend([a_plus, b]);
    let is_new = |name| has(&b_plus, name) && !expected.iter().any(|text| has(text, name));
    let mut people = input.people.iter();
    let is_wrong = people.any(|(id, name)| *id != key.person && is_new(name));
    is_wrong.then_some((Found::Fault(Fault::Names), None))
}

/// As a whole: a letter or a digit right beside it makes it a part of another word.
fn has(text: &str, name: &str) -> bool {
    let is_part = char::is_alphanumeric;
    let (before, after) = (text.split(name), text.split(name).skip(1));
    let mut places = before.zip(after);
    places.any(|(before, after)| !before.ends_with(is_part) && !after.starts_with(is_part))
}
