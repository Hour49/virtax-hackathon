//! What the first tests leave open: long texts with many equal lines, very large ones, and no texts.

use super::{PAGE, blocks, change, files};
use crate::rebuild::merge::Files;
use yours_core::formats::change::{FilePath, MAX_CHANGE};

/// Always the same numbers, so that a failure comes again.
struct Numbers(u64);

impl Numbers {
    fn below(&mut self, most: usize) -> usize {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005);
        self.0 = self.0.wrapping_add(1_442_695_040_888_963_407);
        usize::try_from(self.0 >> 33).unwrap() % most
    }

    fn line(&mut self) -> String {
        ["", "a", "b", "\tc", "}"][self.below(5)].to_owned() + "\n"
    }
}

/// Code has the same few lines again and again, so three or ten lines around a place are often there twice.
#[test]
fn long_texts_with_equal_lines_come_out_as_they_should() {
    let mut numbers = Numbers(41);
    for case in 0..1_500 {
        let mut lines = vec!["begin\n".to_owned()];
        for _ in 0..numbers.below(90) {
            lines.push(numbers.line());
        }
        let new = lines.concat();
        for _ in 0..=numbers.below(6) {
            let from = numbers.below(lines.len());
            let to = lines.len().min(from + numbers.below(4));
            let put: Vec<_> = (0..numbers.below(4)).map(|_| numbers.line()).collect();
            lines.splice(from..to, put);
            lines.push("end\n".to_owned());
        }
        eprintln!("case {case}");
        change(&files(&[(PAGE, &new)]), &files(&[(PAGE, &lines.concat())]));
    }
}

/// A hostile parent can put very long lines around the change of a wish. The next question to the AI shows
/// the change, so it is never larger than an answer of the AI can be.
#[test]
fn a_change_is_not_larger_than_an_answer_can_be() {
    let long = |bytes: usize| "x".repeat(bytes - 1) + "\n";
    let made = |all: &[(&str, &str)]| blocks(&files(&[]), &files(all)).is_ok();
    assert!(made(&[(PAGE, &long(MAX_CHANGE))]));
    assert!(!made(&[(PAGE, &long(MAX_CHANGE + 1))]));
    let half = long(MAX_CHANGE / 2);
    assert!(made(&[(PAGE, &half), ("pages/b.php", &half)]));
    assert!(!made(&[
        (PAGE, &half),
        ("pages/b.php", &half),
        ("pages/c.php", "\n")
    ]));

    // Both of its texts count: this line is in the one to find and in the one to put there.
    let changed = |bytes: usize| {
        let line = long(bytes);
        let (new, merged) = (format!("old\n{line}"), format!("new\n{line}"));
        blocks(&files(&[(PAGE, &new)]), &files(&[(PAGE, &merged)])).is_ok()
    };
    assert!(changed(MAX_CHANGE / 2 - 4));
    assert!(!changed(MAX_CHANGE / 2 - 3));
}

#[test]
fn only_a_text_with_lf_line_ends_has_blocks() {
    let file = |content: &[u8]| Files::from([(FilePath::new(PAGE).unwrap(), content.to_vec())]);
    let good = file(b"b\n");
    assert!(blocks(&file(b"a\n"), &good).is_ok());
    for content in [&b"a\r\n"[..], b"a\0\n", b"\xff\n", b"a"] {
        assert!(blocks(&file(content), &good).is_err(), "there: {content:?}");
        assert!(
            blocks(&good, &file(content)).is_err(),
            "wanted: {content:?}"
        );
        assert!(
            blocks(&Files::new(), &file(content)).is_err(),
            "made: {content:?}"
        );
    }
}
