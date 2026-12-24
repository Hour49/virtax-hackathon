//! What the first tests leave open: a file with few and very long lines, and one that only the wish has.

use super::{Why, one};
use yours_core::formats::change::MAX_CHANGE;

/// Three lines with so many bytes together.
fn three_lines(first: &str, bytes: usize, last: &str) -> Vec<u8> {
    let long = "x".repeat(bytes - first.len() - last.len() - 1);
    format!("{first}{long}\n{last}").into_bytes()
}

/// The limit of lines alone would let a hostile machine keep us busy.
#[test]
fn a_file_with_very_many_bytes_is_not_merged() {
    let three = |bytes: [usize; 3]| {
        let [old, with_wish, new] = bytes;
        let old = three_lines("first\n", old, "last\n");
        let with_wish = three_lines("wish!\n", with_wish, "last\n");
        one(
            Some(&old),
            &with_wish,
            Some(&three_lines("first\n", new, "new!\n")),
        )
    };
    let both = three_lines("wish!\n", MAX_CHANGE, "new!\n");
    assert!(three([MAX_CHANGE; 3]) == Ok(both));
    for at in 0..3 {
        let mut bytes = [MAX_CHANGE; 3];
        bytes[at] += 1;
        assert!(three(bytes) == Err(Why::TooLong), "text {at}");
    }
}

/// A block could not make it.
#[test]
fn a_file_that_only_the_wish_has_is_text_too() {
    for content in [&b"a\r\n"[..], b"a\0\n", b"\xff\n", b"a"] {
        assert_eq!(one(None, content, None), Err(Why::NotText), "{content:?}");
    }
}
