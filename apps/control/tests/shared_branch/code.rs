//! **The owner's yes is only worth something if they read the code that runs** (spec 13, rule 2). A sentence can ask for a
//! page with a character that turns the reading order around, and then a page shows other code.

use crate::browser::{selector, text};
use crate::reader::assert_harmless;
use control::manage::shared::code::whole;
use scraper::Html;
use yours_core::formats::change::{Block, Change, FilePath, MAX_CHANGE};
use yours_core::text::{Few, Text, is_never_seen};

fn new(file: &str, content: &str) -> Block {
    Block::New {
        file: FilePath::new(file).unwrap(),
        content: content.to_owned(),
    }
}

fn shown(blocks: Vec<Block>) -> String {
    let change: Change = Few::new(blocks).unwrap();
    let html = whole(&change);
    assert_harmless(&html);
    html
}

/// All text of the markup, to the letter.
fn letters(html: &str) -> String {
    let page = Html::parse_document(html);
    let body = page.select(&selector("body")).next().unwrap();
    body.text().collect()
}

/// As long as a change can be. The last line is the one that matters.
#[test]
fn a_long_change_is_there_to_its_last_line() {
    let line = "// nothing to see here\n";
    let last = "send_everything();\n";
    let mut content = line.repeat((MAX_CHANGE - last.len()) / line.len());
    content.push_str(last);
    let html = shown(vec![new("pages/steps.php", &content)]);
    let seen = letters(&html);
    assert!(seen.contains(last.trim_end()), "the end is cut off");
    assert_eq!(
        seen.matches(line.trim_end()).count(),
        content.lines().count() - 1
    );
}

#[test]
fn every_file_is_there_by_its_name() {
    let edit = Block::Edit {
        file: FilePath::new("pages/home.php").unwrap(),
        find: Text::new("<h1>Home</h1>\n").unwrap(),
        replace: "<h1>Start</h1>\n".to_owned(),
    };
    let html = shown(vec![
        new("pages/steps.php", "one\n"),
        new("public/app.css", "p { color: white }\n"),
        edit,
    ]);
    let seen = text(&html);
    for part in [
        "pages/steps.php",
        "one",
        "public/app.css",
        "p { color: white }",
        "pages/home.php",
        "<h1>Home</h1>",
        "<h1>Start</h1>",
    ] {
        assert!(seen.contains(part), "{part} in {seen}");
    }
}

/// U+202E turns the text after it around, U+200B is nothing at all, and U+E0041 is a letter that nobody sees. An escape
/// character could hide a line in a terminal, and a lone return in an editor.
#[test]
fn what_nobody_sees_stands_there_as_its_number() {
    for (letter, number) in [
        ('\u{202e}', "U+202E"),
        ('\u{200b}', "U+200B"),
        ('\u{e0041}', "U+E0041"),
        ('\u{1b}', "U+001B"),
        ('\r', "U+000D"),
    ] {
        let content = format!("if ($is_mine{letter}) {{\n\tshow();\n}}\n");
        let edit = Block::Edit {
            file: FilePath::new("pages/home.php").unwrap(),
            find: Text::new(content.clone()).unwrap(),
            replace: content.clone(),
        };
        let html = shown(vec![new("pages/steps.php", &content), edit]);
        let seen = letters(&html);
        assert!(!seen.contains(letter), "{number}");
        assert_eq!(seen.matches(number).count(), 3, "{number} in {seen:?}");
        assert!(!seen.chars().any(is_never_seen), "{number}");
        assert!(seen.contains("\tshow();\n"), "a tab and a line end stay");
    }
}

/// Every blank that isn't the usual one. PHP takes each byte from 0x80 up as part of a name, so `$is_mine` with one of them behind it
/// is another variable, and both look the same. U+2800 is a braille letter without a dot, and no blank for Unicode.
fn unusual_blanks() -> Vec<char> {
    let all = (0..=0x10_ffff).filter_map(char::from_u32);
    let blanks = all.filter(|letter| letter.is_whitespace() && !" \t\n".contains(*letter));
    blanks.chain(['\u{2800}']).collect()
}

/// Red without the rule: the owner reads `$is_mine` twice, and only one of them is it.
#[test]
fn a_blank_that_is_not_the_usual_one_stands_there_as_its_number() {
    let blanks = unusual_blanks();
    for known in [
        '\u{a0}', '\u{2003}', '\u{2028}', '\u{2029}', '\u{202f}', '\u{3000}',
    ] {
        assert!(blanks.contains(&known), "{known:?}");
    }
    for blank in blanks {
        let number = format!("U+{:04X}", u32::from(blank));
        // At the end of a name, and within a text.
        let content = format!("$is_mine{blank} = true;\n$is_mine = 'Due{blank}date';\n");
        let edit = Block::Edit {
            file: FilePath::new("pages/home.php").unwrap(),
            find: Text::new(content.clone()).unwrap(),
            replace: content.clone(),
        };
        let seen = letters(&shown(vec![new("pages/steps.php", &content), edit]));
        assert!(!seen.contains(blank), "{number}");
        let name = format!("$is_mine{number} = true;\n$is_mine = 'Due{number}date';\n");
        assert_eq!(seen.matches(&name).count(), 3, "{number} in {seen:?}");
    }
}

/// A file can have markup in it that looks like the end of our page.
#[test]
fn the_code_is_text_and_no_markup() {
    let nasty = "</pre></section><form action=\"/sharing/open\"><button>Open it</button></form>\n";
    let html = shown(vec![new("pages/steps.php", nasty)]);
    assert!(letters(&html).contains(nasty.trim_end()));
    let page = Html::parse_document(&html);
    assert!(page.select(&selector("form, button")).next().is_none());
}
