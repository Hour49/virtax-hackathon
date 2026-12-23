//! What the tests of #34 don't reach.

use super::{ParseError, apply, parse};
use yours_core::formats::change::{Block, FilePath, MAX_CHANGE, SourceFile};
use yours_core::text::Text;

fn page() -> FilePath {
    FilePath::new("pages/a.php").unwrap()
}

#[test]
fn a_keyword_in_the_code_needs_a_backslash() {
    let reply = |line: &str| format!("CHANGE 1\nNEW pages/a.php\nCONTENT\n{line}\nEND\nDONE\n");
    for keyword in [
        "CHANGE 1", "SEARCH", "REPLACE", "CONTENT", "DONE", "FILE x", "NEW x",
    ] {
        let error = ParseError::Syntax {
            line: 4,
            found: keyword.to_owned(),
            expected: "END",
        };
        assert_eq!(parse(&reply(keyword)), Err(error));
        let block = Block::New {
            file: page(),
            content: format!("{keyword}\n"),
        };
        let escaped = reply(&format!("\\{keyword}"));
        assert_eq!(parse(&escaped).map(Vec::from), Ok(vec![block]));
    }
}

#[test]
fn a_keyword_is_the_whole_line() {
    let good = "CHANGE 1\nFILE pages/a.php\nSEARCH\n-\nREPLACE\n-\nEND\nNEW pages/b.php\nCONTENT\nEND\nDONE\n";
    assert_eq!(parse(good).err(), None);
    let lines: Vec<&str> = good.lines().collect();
    for (at, keyword) in lines.iter().enumerate().filter(|(_, line)| **line != "-") {
        for more in [
            format!("{keyword} "),
            format!(" {keyword}"),
            format!("{keyword}."),
        ] {
            let mut lines = lines.clone();
            lines[at] = &more;
            assert!(
                parse(&lines.join("\n")).is_err(),
                "line {}: {more:?}",
                at + 1
            );
        }
    }
}

/// Without the first of the three levels, these two lines look the same.
#[test]
fn an_exact_place_wins_over_one_with_spaces_behind_it() {
    let file = |content: &str| SourceFile {
        path: page(),
        content: content.into(),
    };
    let block = Block::Edit {
        file: page(),
        find: Text::new("a\n").unwrap(),
        replace: "b\n".to_owned(),
    };
    let after = apply(&[file("a \na\n")], &[block]);
    assert_eq!(after, Ok(vec![file("a \nb\n")]));
}

/// The AI reads one error for each try.
#[test]
fn the_first_mistake_is_named() {
    let path = || ParseError::Path {
        block: 1,
        path: "x.php".to_owned(),
    };
    let syntax = |line, found: &str, expected| ParseError::Syntax {
        line,
        found: found.to_owned(),
        expected,
    };
    let empty_search = ParseError::EmptySearch {
        block: 1,
        file: page(),
    };
    for (what, reply, first) in [
        (
            "a bad path, then a CR",
            "NEW x.php\nCONTENT\n\r\nEND\n",
            path(),
        ),
        ("a bad path, then cut off", "NEW x.php", path()),
        (
            "a CR, then a bad path",
            "NEW pages/a.php\nCONTENT\n\r\nEND\nNEW x.php\n",
            syntax(4, "\r", "a line without CR and NUL"),
        ),
        (
            "an empty SEARCH, then a NUL",
            "FILE pages/a.php\nSEARCH\nREPLACE\n\0\nEND\n",
            empty_search,
        ),
        (
            "words at the end, and no block in the whole reply",
            "DONE\nBye.\n",
            syntax(3, "Bye.", "the end of the reply"),
        ),
    ] {
        assert_eq!(parse(&format!("CHANGE 1\n{reply}")), Err(first), "{what}");
    }
    let huge = "x".repeat(MAX_CHANGE + 1);
    assert_eq!(parse(&huge), Err(ParseError::Size), "too large to be read");
}
