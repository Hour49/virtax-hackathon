//! One test for each acceptance criterion of #34.

use super::{ApplyError, Misfit, ParseError, apply, diff, parse};
use serde_json::Value;
use std::fs;
use std::path::Path;
use yours_core::formats::change::{Block, FilePath, SourceFile};
use yours_core::text::Text;

const HOME: &str = "pages/home.php";
const WEEK: &str = "pages/week.php";

/// One block, with one line to find and one new line.
const EDIT: &str = "FILE pages/home.php\nSEARCH\na\nREPLACE\nb\nEND\n";

fn reply(blocks: &str) -> String {
    format!("CHANGE 1\n{blocks}DONE\n")
}

fn lines(lines: &[&str]) -> String {
    lines.iter().map(|line| format!("{line}\n")).collect()
}

fn path(name: &str) -> FilePath {
    FilePath::new(name).unwrap()
}

fn file(name: &str, content: &str) -> SourceFile {
    SourceFile {
        path: path(name),
        content: content.into(),
    }
}

fn edit(name: &str, find: &str, replace: &str) -> Block {
    Block::Edit {
        file: path(name),
        find: Text::new(find).unwrap(),
        replace: replace.to_owned(),
    }
}

fn new(name: &str, content: &str) -> Block {
    Block::New {
        file: path(name),
        content: content.to_owned(),
    }
}

/// What `apply` returns, with the contents as text, so that a failed test can be read.
fn applied(files: &[SourceFile], blocks: &[Block]) -> Result<Vec<(String, String)>, ApplyError> {
    let as_text = |file: SourceFile| (file.path.into(), String::from_utf8(file.content).unwrap());
    Ok(apply(files, blocks)?.into_iter().map(as_text).collect())
}

/// One edit of one file: how the file looks afterwards if it differs, or why the block does not fit.
fn edited(before: &str, find: &str, replace: &str) -> Result<Option<String>, Misfit> {
    match applied(&[file(HOME, before)], &[edit(HOME, find, replace)]) {
        Ok(mut files) => Ok(files.pop().map(|(_, content)| content)),
        Err(error) => Err(error.why),
    }
}

/// The contract's name for an error.
fn code(error: &ParseError) -> &'static str {
    match error {
        ParseError::Size => "change.size",
        ParseError::Syntax { .. } | ParseError::CutOff { .. } => "change.syntax",
        ParseError::Path { .. } => "change.path",
        ParseError::EmptySearch { .. } => "change.empty_search",
        ParseError::Blocks(_) => "change.blocks",
        ParseError::Files(_) => "change.files",
        ParseError::Lines(_) => "change.lines",
    }
}

#[test]
fn contract_examples() {
    let contracts = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../contracts");
    let list = fs::read_to_string(contracts.join("examples.json")).unwrap();
    let list: Vec<Value> = serde_json::from_str(&list).unwrap();
    let mut counts = [0, 0];
    for example in list.iter().filter(|example| example["format"] == "change") {
        let name = example["file"].as_str().unwrap();
        let result = parse(&fs::read_to_string(contracts.join(name)).unwrap());
        let error = example["error"].as_str();
        assert_eq!(result.as_ref().err().map(code), error, "{name}: {result:?}");
        counts[usize::from(error.is_some())] += 1;
    }
    // Without this, a list without changes would pass.
    let [read, refused] = counts;
    assert!(read >= 2 && refused >= 3, "{read} read, {refused} refused");
}

#[test]
fn a_reply_becomes_its_blocks() {
    let text = lines(&[
        "CHANGE 1",
        "FILE pages/home.php",
        "SEARCH",
        "<h1>Tasks</h1>",
        "",
        "  <p>ă</p>\t",
        "REPLACE",
        r"\END",
        r"\\END",
        r"\App\run();",
        r"\",
        r"\FILE a",
        "FILE",
        " END",
        "END ",
        "END",
        "FILE lib/html.php",
        "SEARCH",
        "old();",
        "REPLACE",
        "END",
        "NEW public/week.css",
        "CONTENT",
        "",
        "END",
        "NEW pages/empty.php",
        "CONTENT",
        "END",
        "DONE",
    ]);
    let find = lines(&["<h1>Tasks</h1>", "", "  <p>ă</p>\t"]);
    let replace = lines(&[
        "END",
        r"\END",
        r"\App\run();",
        r"\",
        "FILE a",
        "FILE",
        " END",
        "END ",
    ]);
    let blocks = vec![
        edit(HOME, &find, &replace),
        edit("lib/html.php", "old();\n", ""),
        new("public/week.css", "\n"),
        new("pages/empty.php", ""),
    ];
    assert_eq!(parse(&text).map(Vec::from), Ok(blocks));
}

/// Models stop after the last word.
#[test]
fn the_last_line_break_may_be_missing() {
    let text = reply(EDIT);
    let blocks = vec![edit(HOME, "a\n", "b\n")];
    assert_eq!(parse(text.trim_end()).map(Vec::from), Ok(blocks));
}

/// What is wrong. Which part of `reply(EDIT)` changes, and into what. Which line is then refused, or
/// `None` if the reply ends too early. What belongs there.
type Broken = (
    &'static str,
    &'static str,
    &'static str,
    Option<(usize, &'static str)>,
    &'static str,
);
const NO_CR: &str = "a line without CR and NUL";
const NEXT: &str = "FILE, NEW or DONE";
#[rustfmt::skip]
const BROKEN: [Broken; 14] = [
    ("a code fence", "CHANGE 1", "```\nCHANGE 1", Some((1, "```")), "CHANGE 1"),
    ("a BOM", "CHANGE 1", "\u{feff}CHANGE 1", Some((1, "\u{feff}CHANGE 1")), "CHANGE 1"),
    ("a CR", "\na\n", "\na\r\n", Some((4, "a\r")), NO_CR),
    ("a NUL", "\nb\n", "\nb\0\n", Some((6, "b\0")), NO_CR),
    ("no path", "FILE pages/home.php", "FILE", Some((2, "FILE")), NEXT),
    ("a keyword in lower case", "SEARCH", "search", Some((3, "search")), "SEARCH"),
    ("NEW with SEARCH", "FILE", "NEW", Some((3, "SEARCH")), "CONTENT"),
    ("no REPLACE", "REPLACE\nb\n", "", Some((5, "END")), "REPLACE"),
    ("a space after REPLACE", "REPLACE", "REPLACE ", Some((7, "END")), "REPLACE"),
    ("a keyword in the code", "\nb\n", "\nCONTENT\n", Some((6, "CONTENT")), "END"),
    ("a blank line after a block", "DONE", "\nDONE", Some((8, "")), NEXT),
    ("words at the end", "DONE\n", "DONE\nBye.\n", Some((9, "Bye.")), "the end of the reply"),
    ("cut off in the code", "END\nDONE\n", "", None, "END"),
    ("cut off after a block", "DONE\n", "", None, NEXT),
];

#[test]
fn a_broken_form_is_refused() {
    for (what, part, instead, refused, expected) in BROKEN {
        let good = reply(EDIT);
        assert!(good.contains(part), "{what}");
        let error = match refused {
            Some((line, found)) => ParseError::Syntax {
                line,
                found: found.to_owned(),
                expected,
            },
            None => ParseError::CutOff { expected },
        };
        let broken = good.replacen(part, instead, 1);
        assert_eq!(parse(&broken), Err(error), "{what}");
    }
    let expected = "CHANGE 1";
    assert_eq!(parse(""), Err(ParseError::CutOff { expected }), "no text");
}

#[test]
fn paths_outside_the_app_are_refused() {
    let long = |letters: usize| format!("pages/{}.php", "a".repeat(letters));
    let block = |name: &str| {
        [
            format!("NEW {name}\nCONTENT\nx\nEND\n"),
            format!("FILE {name}\nSEARCH\na\nREPLACE\nb\nEND\n"),
        ]
    };
    for name in [
        "../control.php",
        "pages/../../control.php",
        "/etc/passwd",
        "/pages/home.php",
        "C:/pages/home.php",
        r"pages\home.php",
        "home.php",
        "app/home.php",
        "pages/run.sh",
        "pages/home.PHP",
        "pages/.htaccess",
        "pages/.php",
        "pages//home.php",
        "pages/home.php ",
        "pages/ă.php",
        "",
        &long(231),
    ] {
        for block in block(name) {
            let text = reply(&format!("{EDIT}{block}"));
            let path = name.chars().take(80).collect();
            let error = ParseError::Path { block: 2, path };
            assert_eq!(parse(&text), Err(error), "{name}");
        }
    }
    for name in [HOME, "lib/parts/week_1-B.html", "public/a.css", &long(230)] {
        for block in block(name) {
            assert_eq!(parse(&reply(&block)).err(), None, "{name}");
        }
    }
}

#[test]
fn limits_hold_at_their_edge() {
    let page = |name: usize, lines: usize| {
        format!(
            "NEW pages/{name}.php\nCONTENT\n{}END\n",
            "x\n".repeat(lines)
        )
    };
    let pages = |count: usize| (1..=count).map(|name| page(name, 0)).collect::<String>();
    // Almost only letters of two bytes, because the limit counts bytes.
    let sized = |bytes: usize| {
        let fill = bytes - reply("NEW pages/home.php\nCONTENT\n\nEND\n").len();
        let line = "a".repeat(fill % 2) + &"ă".repeat(fill / 2);
        reply(&format!("NEW pages/home.php\nCONTENT\n{line}\nEND\n"))
    };
    let blank = EDIT.replacen("\na\n", "\n \t\n\n", 1);
    let empty_search = ParseError::EmptySearch {
        block: 1,
        file: path(HOME),
    };
    for (what, text, error) in [
        ("256 KiB", sized(256 * 1024), None),
        ("a byte more", sized(256 * 1024 + 1), Some(ParseError::Size)),
        ("a blank SEARCH", reply(&blank), Some(empty_search)),
        ("no block", reply(""), Some(ParseError::Blocks(0))),
        ("32 blocks", reply(&EDIT.repeat(32)), None),
        (
            "33 blocks",
            reply(&EDIT.repeat(33)),
            Some(ParseError::Blocks(33)),
        ),
        (
            "16 files, 17 blocks",
            reply(&(pages(15) + EDIT + EDIT)),
            None,
        ),
        ("17 files", reply(&pages(17)), Some(ParseError::Files(17))),
        // `EDIT` has two lines of code.
        ("2,000 lines", reply(&(page(1, 1998) + EDIT)), None),
        (
            "2,001 lines",
            reply(&(page(1, 1999) + EDIT)),
            Some(ParseError::Lines(2001)),
        ),
    ] {
        assert_eq!(parse(&text).err(), error, "{what}");
    }
}

#[test]
fn only_the_place_that_fits_changes() {
    // Tabs, spaces at line ends, blank lines and letters outside ASCII have to survive.
    let before = "<?php\n\t$a = 1;  \n\necho 'ă';\n?>\n";
    for (what, find, replace, after) in [
        (
            "a line in the middle, and signs that some replacing functions read",
            "echo 'ă';\n",
            "echo '$0 $a \\1';\n",
            "<?php\n\t$a = 1;  \n\necho '$0 $a \\1';\n?>\n",
        ),
        (
            "the first line",
            "<?php\n",
            "<?php\n// new\n",
            "<?php\n// new\n\t$a = 1;  \n\necho 'ă';\n?>\n",
        ),
        (
            "the last line, with nothing instead",
            "?>\n",
            "",
            "<?php\n\t$a = 1;  \n\necho 'ă';\n",
        ),
        (
            "several lines, one of them blank",
            "\t$a = 1;  \n\necho 'ă';\n",
            "x\n",
            "<?php\nx\n?>\n",
        ),
        ("everything", before, "", ""),
    ] {
        let after = Ok(Some(after.to_owned()));
        assert_eq!(edited(before, find, replace), after, "{what}");
    }
}

#[test]
fn spaces_then_indentation_are_ignored() {
    for (before, find, after) in [
        ("old(); \t\n", "old();\n", "  new();\n"),
        ("old();\n", "old(); \n", "  new();\n"),
        ("\t\told();\n", "old();\n", "  new();\n"),
        ("old();\n", "    old();\n", "  new();\n"),
        (
            "\tif (a)  \n\t\told();\n}\n",
            "if (a)\n    old();\n",
            "  new();\n}\n",
        ),
        // Without spaces at line ends only the second line fits, so its indentation counts.
        ("  old();\nold(); \n", "old();\n", "  old();\n  new();\n"),
    ] {
        let after = Ok(Some(after.to_owned()));
        assert_eq!(edited(before, find, "  new();\n"), after, "{before:?}");
    }
}

#[test]
fn two_places_are_refused() {
    for (what, before, find) in [
        ("the same line twice", "a\nb\na\n", "a\n"),
        ("places that overlap", "a\na\na\n", "a\na\n"),
        ("twice without spaces at line ends", "a \na\t\n", "a\n"),
        ("twice without indentation", " a\n\ta\n", "a\n"),
    ] {
        let start = "a".to_owned();
        let refused = Err(Misfit::Ambiguous { start });
        assert_eq!(edited(before, find, "x\n"), refused, "{what}");
    }
    let after = Ok(Some("  a\nx\n".to_owned()));
    assert_eq!(edited("  a\na\n", "a\n", "x\n"), after, "one exact place");
}

#[test]
fn nothing_is_guessed() {
    for (what, before, find) in [
        ("half a line", "<h1>Tasks</h1>\n", "Tasks\n"),
        ("halves of two lines", "ab\ncd\n", "b\nc\n"),
        ("another case", "Tasks\n", "tasks\n"),
        ("another order", "a\nb\n", "b\na\n"),
        ("a line left out", "a\nx\nb\n", "a\nb\n"),
        ("a blank line left out", "a\n\nb\n", "a\nb\n"),
        ("a blank line too many", "a\nb\n", "a\n\nb\n"),
        ("fewer spaces inside a line", "a  b\n", "a b\n"),
        ("a space outside ASCII", "\u{a0}a\n", "a\n"),
        ("a line separator other than LF", "a\u{2028}b\n", "b\n"),
        ("more lines than the file has", "a\n", "a\nb\n"),
        ("an empty file", "", "a\n"),
    ] {
        let result = edited(before, find, "x\n");
        let refused = matches!(result, Err(Misfit::NoMatch { .. }));
        assert!(refused, "{what}: {result:?}");
    }

    let files = [file("lib/html.php", "a\n"), file(HOME, "b\n")];
    let start = "a".to_owned();
    let error = ApplyError {
        block: 1,
        file: path(HOME),
        why: Misfit::NoMatch { start },
    };
    let result = applied(&files, &[edit(HOME, "a\n", "x\n")]);
    assert_eq!(result, Err(error), "the text is in another file");
}

#[test]
fn later_blocks_see_earlier_ones() {
    let files = [file(HOME, "a\nb\n")];
    let blocks = [
        edit(HOME, "a\n", "c\n"),
        new(WEEK, "one\n"),
        edit(WEEK, "one\n", "two\n"),
        edit(HOME, "c\nb\n", "d\n"),
    ];
    let result = |home: &str| {
        let home = (HOME.to_owned(), home.to_owned());
        Ok(vec![home, (WEEK.to_owned(), "two\n".to_owned())])
    };
    assert_eq!(applied(&files, &blocks), result("d\n"));

    // The wish builder leaves out one block at a time, to find those that the check does not notice.
    let without = |number: usize| {
        let mut rest = blocks.to_vec();
        rest.remove(number - 1);
        applied(&files, &rest)
    };
    assert_eq!(without(4), result("c\nb\n"));
    let error = ApplyError {
        block: 2,
        file: path(WEEK),
        why: Misfit::Missing,
    };
    assert_eq!(without(2), Err(error), "the third block needs the second");
}

#[test]
fn one_misfit_refuses_all() {
    let files = [file("lib/html.php", "a\n"), file(HOME, "a\n")];
    let mut blocks = vec![
        edit(HOME, "a\n", "b\n"),
        new(WEEK, "x\n"),
        edit("lib/html.php", "not there\n", "x\n"),
        edit(HOME, "b\n", "c\n"),
    ];
    let start = "not there".to_owned();
    let error = ApplyError {
        block: 3,
        file: path("lib/html.php"),
        why: Misfit::NoMatch { start },
    };
    assert_eq!(applied(&files, &blocks), Err(error));

    blocks.remove(2);
    let others = applied(&files, &blocks).map(|files| files.len());
    assert_eq!(others, Ok(2), "the other blocks fit");
}

#[test]
fn file_and_new_need_the_right_file() {
    let files = [file(HOME, "a\n")];
    let misfit = |blocks: &[Block]| {
        let error = applied(&files, blocks).err();
        error.map(|error| (error.block, error.why))
    };
    let edit_missing = [edit(WEEK, "a\n", "b\n")];
    assert_eq!(misfit(&edit_missing), Some((1, Misfit::Missing)));
    assert_eq!(misfit(&[new(HOME, "a\n")]), Some((1, Misfit::Exists)));
    let new_twice = [new(WEEK, "a\n"), new(WEEK, "b\n")];
    assert_eq!(misfit(&new_twice), Some((2, Misfit::Exists)));
}

#[test]
fn only_plain_text_is_changed() {
    // The block would fit each of them.
    let contents: [(&str, &[u8]); 4] = [
        ("a CR", b"a\r\nb\n"),
        ("a NUL", b"a\0\nb\n"),
        ("no last LF", b"b\na"),
        ("not UTF-8", b"\xff\nb\n"),
    ];
    for (what, content) in contents {
        let odd = SourceFile {
            path: path(HOME),
            content: content.to_vec(),
        };
        let files = [odd, file(WEEK, "b\n")];
        let result = |name: &str| applied(&files, &[edit(name, "b\n", "x\n")]);
        let why = result(HOME).map_err(|error| error.why);
        assert_eq!(why, Err(Misfit::Source), "{what}");
        let changed = vec![(WEEK.to_owned(), "x\n".to_owned())];
        assert_eq!(
            result(WEEK),
            Ok(changed),
            "{what}, in a file that no block edits"
        );
    }
}

#[test]
fn the_result_is_every_file_that_differs() {
    let files = [
        file(HOME, "a\nb\n"),
        file("pages/same.php", "a\n"),
        file("lib/html.php", "a\n"),
        file("lib/api.php", "a\n"),
    ];
    let nothing_new = edit("pages/same.php", "a\n", "a\n");
    let blocks = [
        new("pages/empty.php", ""),
        edit(HOME, "a\n", "c\n"),
        nothing_new.clone(),
        edit("lib/html.php", "a\n", ""),
        edit(HOME, "b\n", "d\n"),
    ];
    let changed = [
        ("lib/html.php", ""),
        ("pages/empty.php", ""),
        (HOME, "c\nd\n"),
    ];
    let changed = changed.map(|(name, content)| (name.to_owned(), content.to_owned()));
    assert_eq!(applied(&files, &blocks), Ok(changed.to_vec()));
    assert_eq!(applied(&files, &[nothing_new]), Ok(vec![]));
}

#[test]
fn errors_say_what_to_repair() {
    let long = "ă".repeat(100);
    let start = "ă".repeat(80);
    let find = format!("\n  {long}\nb\n");
    let blocks = [edit(HOME, "a\n", "b\n"), edit(HOME, &find, "x\n")];
    let error = apply(&[file(HOME, "a\n")], &blocks).unwrap_err();
    let text = error.to_string();
    assert!(text.starts_with("Block 2 (pages/home.php): "), "{text}");
    assert!(text.contains(&format!("\"{start}\"")), "{text}");

    // This would clear the screen of whoever reads the log.
    let text = parse(&format!("\u{1b}[2J{long}\n"))
        .unwrap_err()
        .to_string();
    assert!(text.starts_with("Line 1 of the reply is "), "{text:?}");
    assert!(!text.contains('\u{1b}'), "{text:?}");
    assert_eq!(
        text.matches('ă').count(),
        76,
        "80 with the four before them"
    );
}

#[test]
fn the_diff_is_made_again() {
    let home = lines(&[
        "one", "two", "three", "four", "five", "six", "seven", "eight", "nine",
    ]);
    let base = [file(HOME, &home)];
    let reply = lines(&[
        "CHANGE 1",
        "NEW pages/week.php",
        "CONTENT",
        "<?php",
        "echo 1;",
        "END",
        "FILE pages/home.php",
        "SEARCH",
        "five",
        "REPLACE",
        "FIVE",
        "and more",
        "END",
        "NEW pages/empty.php",
        "CONTENT",
        "END",
        "DONE",
    ]);
    let change = parse(&reply).unwrap();
    let after = apply(&base, change.as_slice()).unwrap();
    let expected = lines(&[
        "--- /dev/null",
        "+++ b/pages/empty.php",
        "--- a/pages/home.php",
        "+++ b/pages/home.php",
        "@@ -2,7 +2,8 @@",
        " two",
        " three",
        " four",
        "-five",
        "+FIVE",
        "+and more",
        " six",
        " seven",
        " eight",
        "--- /dev/null",
        "+++ b/pages/week.php",
        "@@ -0,0 +1,2 @@",
        "+<?php",
        "+echo 1;",
    ]);
    assert_eq!(diff(&base, &after), expected);
}
