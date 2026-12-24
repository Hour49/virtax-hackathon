//! Names of people that only the version shows (spec 05, "Names of people"). On a page that the wish changes
//! anyway a person would be asked, and nobody sees a name that is only in the source.

use super::Found;
use super::step::Finding;
use super::types::{CompareInput, Fault, StepKey};

/// The pages are those of A+, B and B+, as they were sent.
pub(super) fn judge(key: &StepKey, input: &CompareInput, pages: [&[u8]; 3]) -> Option<Finding> {
    let [a_plus, b, b_plus] = pages.map(as_text);
    let mut expected = input.typed.get(&key.journey).cloned().unwrap_or_default();
    expected.extend([a_plus, b]);
    let is_new = |name| has(&b_plus, name) && !expected.iter().any(|text| has(text, name));
    // Somebody else can have the same name as whoever looks, or a part of it.
    let own = input.people.get(&key.person);
    let is_own = |name| own.is_some_and(|own| has(own, name));
    let mut names = input.people.values();
    let is_wrong = names.any(|name| !is_own(name) && is_new(name));
    is_wrong.then_some((Found::Fault(Fault::Names), None))
}

/// The app writes these letters as codes, and the AI can write the apostrophe in another way. A parser leaves a code
/// in a comment as it is. `&amp;` comes last, so that nothing is read twice.
fn as_text(page: &[u8]) -> String {
    let codes = [
        ("&#039;", "'"),
        ("&#39;", "'"),
        ("&quot;", "\""),
        ("&lt;", "<"),
        ("&gt;", ">"),
        ("&amp;", "&"),
    ];
    let page = String::from_utf8_lossy(page).into_owned();
    let read = |text: String, (code, letter)| text.replace(code, letter);
    codes.into_iter().fold(page, read)
}

/// As a whole: a letter or a digit right beside it makes it a part of another word.
fn has(text: &str, name: &str) -> bool {
    let is_part = char::is_alphanumeric;
    let (before, after) = (text.split(name), text.split(name).skip(1));
    let mut places = before.zip(after);
    places.any(|(before, after)| !before.ends_with(is_part) && !after.starts_with(is_part))
}
