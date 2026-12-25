//! Which letters nobody sees (`docs/specs/04-wish-builder.md`, "What the AI decided for you").

use yours_core::text::is_never_seen;

/// The first and the last of each range of `Default_Ignorable_Code_Point` in `DerivedCoreProperties.txt` of Unicode 18.0.0
/// (<https://www.unicode.org/Public/18.0.0/ucd/DerivedCoreProperties.txt>). Ranges that touch are one here.
const NEVER_SEEN: [(char, char); 17] = [
    ('\u{ad}', '\u{ad}'),
    ('\u{34f}', '\u{34f}'),
    ('\u{61c}', '\u{61c}'),
    ('\u{115f}', '\u{1160}'),
    ('\u{17b4}', '\u{17b5}'),
    ('\u{180b}', '\u{180f}'),
    ('\u{200b}', '\u{200f}'),
    ('\u{202a}', '\u{202e}'),
    ('\u{2060}', '\u{206f}'),
    ('\u{3164}', '\u{3164}'),
    ('\u{fe00}', '\u{fe0f}'),
    ('\u{feff}', '\u{feff}'),
    ('\u{ffa0}', '\u{ffa0}'),
    ('\u{fff0}', '\u{fff8}'),
    ('\u{1bca0}', '\u{1bca3}'),
    ('\u{1d173}', '\u{1d17a}'),
    ('\u{e0000}', '\u{e0fff}'),
];

/// Goes through every letter there is. So it also notices the one before a range, the one after it, and a gap inside.
#[test]
fn the_letters_that_nobody_sees_are_those_of_unicode() {
    let mut found: Vec<(char, char)> = vec![];
    let mut goes_on = false;
    for letter in '\0'..=char::MAX {
        let is_one = is_never_seen(letter);
        match found.last_mut() {
            Some((_, last)) if is_one && goes_on => *last = letter,
            _ if is_one => found.push((letter, letter)),
            _ => {}
        }
        goes_on = is_one;
    }
    assert_eq!(found, NEVER_SEEN);
}
