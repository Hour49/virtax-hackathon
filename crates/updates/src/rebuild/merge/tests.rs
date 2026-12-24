//! What comes along, and what is left to the AI. `diffy` 0.5.2 merges some texts without a conflict and loses
//! a line on the way, or brings a deleted one back. The cases that say so were run with it.

mod more;

use super::{Apps, DoesNotFit, Files, Why, merge};
use std::collections::BTreeMap;
use yours_core::formats::change::FilePath;
use yours_core::ids::Hash;

const PAGE: &str = "pages/home.php";

fn files(all: &[(&str, &[u8])]) -> Files {
    let all = all.iter();
    all.map(|(path, content)| (FilePath::new(*path).unwrap(), content.to_vec()))
        .collect()
}

/// What a build says about these files.
fn hashes(files: &Files) -> BTreeMap<FilePath, Hash> {
    let all = files.iter();
    all.map(|(path, content)| (path.clone(), Hash::of(content)))
        .collect()
}

/// One file that the wish made or changed. `None`: this app doesn't have it.
fn one(old: Option<&[u8]>, with_wish: &[u8], new: Option<&[u8]>) -> Result<Vec<u8>, Why> {
    let app = |content: Option<&[u8]>| content.map_or_else(Files::new, |it| files(&[(PAGE, it)]));
    let apps = Apps {
        old: app(old),
        with_wish: app(Some(with_wish)),
        new: app(new),
    };
    let page = FilePath::new(PAGE).unwrap();
    match merge(&hashes(&apps.with_wish), &apps) {
        Ok(mut all) => {
            let content = all.remove(&page);
            assert_eq!(all, Files::new(), "nobody asked for these");
            Ok(content.expect("the file of the wish is missing"))
        }
        Err(DoesNotFit { file, why }) => {
            assert_eq!(file, page);
            Err(why)
        }
    }
}

/// The same for a text that all three have.
fn text(old: &str, with_wish: &str, new: &str) -> Result<String, Why> {
    let [old, with_wish, new] = [old, with_wish, new].map(str::as_bytes);
    one(Some(old), with_wish, Some(new)).map(|content| String::from_utf8(content).unwrap())
}

/// The lines from the first number up to the second one become this text. They count from 0.
type Edit = (usize, usize, &'static str);

/// So many lines, each with its number, and then these edits. No two of them touch.
fn numbers(lines: usize, edits: &[Edit]) -> String {
    let mut all: Vec<_> = (0..lines).map(|number| format!("{number}\n")).collect();
    let mut edits = edits.to_vec();
    edits.sort_unstable();
    for (from, to, line) in edits.into_iter().rev() {
        all.splice(from..to, [line.to_owned()]);
    }
    all.concat()
}

/// All that can happen to one of six lines: another one comes before it, it changes, or it goes.
fn edits(line: &'static str) -> Vec<Edit> {
    let all = (0..=6).flat_map(|at| [(at, at, line), (at, at + 1, line), (at, at + 1, "")]);
    all.filter(|(_, to, _)| *to <= 6).collect()
}

#[test]
fn both_changes_are_there_if_a_line_between_them_stayed() {
    for wish in edits("wish\n") {
        for release in edits("release\n") {
            let are_apart = wish.1 < release.0 || release.1 < wish.0;
            let expected = if are_apart {
                Ok(numbers(6, &[wish, release]))
            } else {
                Err(Why::SamePlace)
            };
            let [old, with_wish, new] = [&[][..], &[wish], &[release]].map(|one| numbers(6, one));
            let merged = text(&old, &with_wish, &new);
            assert_eq!(merged, expected, "wish {wish:?}, release {release:?}");
        }
    }
}

/// Every text of up to three lines, out of three kinds of lines.
fn short_texts() -> Vec<String> {
    let mut all = vec![String::new()];
    let mut last = all.clone();
    for _ in 0..3 {
        let longer = last.iter();
        let longer = longer.flat_map(|text| ["a", "b", "c"].map(|line| format!("{text}{line}\n")));
        last = longer.collect();
        all.extend_from_slice(&last);
    }
    all
}

/// In equal lines a merge can take the wrong ones for the same. So each line has to be there as often as
/// with the wish, and as often more or less as the release has it more or less than the old app.
#[test]
fn no_line_gets_lost() {
    let count = |text: &str, line: &str| text.lines().filter(|one| *one == line).count();
    let is_ours = |line: &str| matches!(line, "a" | "b" | "c");
    let texts = short_texts();
    for old in &texts {
        for with_wish in texts.iter().filter(|text| *text != old) {
            for new in &texts {
                let case = format!("{old:?} -> {with_wish:?}, {new:?}");
                let merged = match text(old, with_wish, new) {
                    Ok(merged) => merged,
                    Err(why) => {
                        assert_eq!(why, Why::SamePlace, "{case}");
                        assert_ne!(old, new, "the release did nothing: {case}");
                        continue;
                    }
                };
                for line in ["a", "b", "c"] {
                    let has = count(&merged, line) + count(old, line);
                    let should_have = count(with_wish, line) + count(new, line);
                    assert_eq!(has, should_have, "{line} in {merged:?}: {case}");
                }
                assert!(merged.lines().all(is_ours), "{merged:?}: {case}");
                assert!(old != new || merged == *with_wish, "{merged:?}: {case}");
            }
        }
    }
}

/// A diff sees the smaller one of two parts that change places as moved.
#[test]
fn a_release_can_move_a_block() {
    let old = "top\nm1\nm2\n1\n2\n3\n4\n5\n6\nend\n";
    let new = "top\n1\n2\n3\n4\n5\n6\nm1\nm2\nend\n";
    for (what, with_wish, expected) in [
        (
            "a change elsewhere",
            "top\nm1\nm2\n1\n2\nwish\n4\n5\n6\nend\n",
            Ok("top\n1\n2\nwish\n4\n5\n6\nm1\nm2\nend\n"),
        ),
        (
            "a new line elsewhere",
            "top\nm1\nm2\n1\n2\n3\nwish\n4\n5\n6\nend\n",
            Ok("top\n1\n2\n3\nwish\n4\n5\n6\nm1\nm2\nend\n"),
        ),
        (
            "a change in the block",
            "top\nm1\nwish\n1\n2\n3\n4\n5\n6\nend\n",
            Err(Why::SamePlace),
        ),
        (
            "a new line right before it",
            "top\nwish\nm1\nm2\n1\n2\n3\n4\n5\n6\nend\n",
            Err(Why::SamePlace),
        ),
        (
            "a new line right after it",
            "top\nm1\nm2\nwish\n1\n2\n3\n4\n5\n6\nend\n",
            Err(Why::SamePlace),
        ),
        (
            "a new line where it lands",
            "top\nm1\nm2\n1\n2\n3\n4\n5\n6\nwish\nend\n",
            Err(Why::SamePlace),
        ),
        // `diffy` brings it back without a word.
        (
            "the wish deleted the block",
            "top\n1\n2\n3\n4\n5\n6\nend\n",
            Err(Why::SamePlace),
        ),
    ] {
        let merged = text(old, with_wish, new);
        assert_eq!(merged, expected.map(str::to_owned), "{what}");
    }

    let (old, new) = ("a\nb\nc\nd\ne\nf\nx\ny\n", "x\ny\na\nb\nc\nd\ne\nf\n");
    let in_the_big_part = text(old, "a\nb\nwish\nd\ne\nf\nx\ny\n", new);
    assert_eq!(in_the_big_part, Ok("x\ny\na\nb\nwish\nd\ne\nf\n".into()));
    let in_the_small_part = text(old, "a\nb\nc\nd\ne\nf\nx\nwish\n", new);
    assert_eq!(in_the_small_part, Err(Why::SamePlace));
}

/// `diffy` takes what both did only once. Nobody knows if that is right, so the AI is asked.
#[test]
fn what_both_did_alike_does_not_fit() {
    for (what, old, with_wish, new) in [
        ("a new line", "1\n2\n", "1\nx\n2\n", "1\nx\n2\n"),
        ("a change", "1\n2\n3\n", "1\nx\n3\n", "1\nx\n3\n"),
        // Wish + release - old app is -1 here.
        ("a deletion", "1\n2\n3\n", "1\n3\n", "1\n3\n"),
        (
            "a deletion, and each changed another line",
            "0\n1\n2\n3\n4\n5\n",
            "wish\n1\n3\n4\n5\n",
            "0\n1\n3\n4\nrelease\n",
        ),
        (
            "equal lines that were taken for the same",
            "a\na\n",
            "a\nb\na\nb\n",
            "b\na\na\nb\n",
        ),
    ] {
        assert_eq!(text(old, with_wish, new), Err(Why::SamePlace), "{what}");
    }
}

/// The most common case: the release changes other files.
#[test]
fn a_file_that_the_release_left_alone_is_the_one_of_the_wish() {
    let old = "\tone \n\n\nă\n\n\n\tone \n";
    for with_wish in [
        "\tone \n\n\n\nă\n\n\n\tone \n",
        "\tone\n\n\nă\n\n\n\tone \n",
        "\tone \n\n\na\u{306}\n\n\n\tone \n",
        "\n",
        "",
    ] {
        assert_eq!(text(old, with_wish, old), Ok(with_wish.to_owned()));
    }
    // It made the file, and the release has none with that name.
    for content in ["the notes\n", ""] {
        let made = one(None, content.as_bytes(), None);
        assert_eq!(made, Ok(content.into()));
    }
}

#[test]
fn a_file_that_is_not_there_as_expected_does_not_fit() {
    let (old, with_wish) = (&b"1\n2\n3\n"[..], &b"wish\n2\n3\n"[..]);
    assert_eq!(one(Some(old), with_wish, None), Err(Why::Gone));
    for new in [&b"another page\n"[..], with_wish] {
        assert_eq!(one(None, with_wish, Some(new)), Err(Why::MadeByBoth));
    }

    // The build says what the wish made. The machine is not to be trusted.
    for in_the_machine in [files(&[]), files(&[(PAGE, b"hostile\n2\n3\n")])] {
        let apps = Apps {
            old: files(&[(PAGE, old)]),
            with_wish: in_the_machine,
            new: files(&[(PAGE, old)]),
        };
        let does_not_fit = DoesNotFit {
            file: FilePath::new(PAGE).unwrap(),
            why: Why::NotAsBuilt,
        };
        let built = hashes(&files(&[(PAGE, with_wish)]));
        assert_eq!(merge(&built, &apps), Err(does_not_fit));
    }
}

#[test]
fn only_text_with_lf_line_ends_is_merged() {
    let (wish, release) = ((0, 1, "wish\n"), (4, 5, "release\n"));
    let good = [&[][..], &[wish], &[release]].map(|edits| numbers(5, edits).into_bytes());
    let merged = |[old, with_wish, new]: &[Vec<u8>; 3]| one(Some(old), with_wish, Some(new));
    let both = numbers(5, &[wish, release]).into_bytes();
    assert_eq!(merged(&good), Ok(both));

    type Spoils = fn(&mut Vec<u8>);
    let all: [(&str, Spoils); 4] = [
        ("a CR", |text| text.insert(text.len() - 1, b'\r')),
        ("a NUL", |text| text.insert(0, 0)),
        ("not UTF-8", |text| text.insert(0, 0xff)),
        ("no line break at the end", |text| {
            text.truncate(text.len() - 1);
        }),
    ];
    for (what, spoils) in all {
        for at in 0..3 {
            let mut three = good.clone();
            spoils(&mut three[at]);
            assert_eq!(merged(&three), Err(Why::NotText), "{what}, text {at}");
        }
    }
}

/// 2,000 lines are fine, in all three.
#[test]
fn a_file_with_very_many_lines_is_not_merged() {
    let (changes, adds, deletes) = ((9, 10, "wish\n"), (9, 9, "wish\n"), (9, 10, ""));
    let (release, release_adds) = ((999, 1_000, "release\n"), (999, 999, "release\n"));
    let release_deletes = (999, 1_000, "");
    for (lines, wish, release, fits) in [
        (2_000, changes, release, true),
        (2_001, deletes, release_deletes, false),
        (2_000, adds, release, false),
        (2_000, changes, release_adds, false),
    ] {
        let [old, with_wish, new] = [&[][..], &[wish], &[release]].map(|one| numbers(lines, one));
        let expected = if fits {
            Ok(numbers(lines, &[wish, release]))
        } else {
            Err(Why::TooLong)
        };
        let merged = text(&old, &with_wish, &new);
        assert!(merged == expected, "{lines} lines, {wish:?}, {release:?}");
    }
}

#[test]
fn all_files_of_the_wish_come_along_or_none() {
    let old = files(&[("lib/menu.php", b"1\n2\n3\n"), ("public/a.css", b"old\n")]);
    let wish = files(&[
        ("lib/menu.php", b"wish\n2\n3\n"),
        ("pages/notes.php", b"notes\n"),
    ]);
    // Two that the build doesn't name.
    let mut with_wish = files(&[
        ("public/a.css", b"hostile\n"),
        ("pages/extra.php", b"hostile\n"),
    ]);
    with_wish.extend(wish.clone());
    let mut apps = Apps {
        old,
        with_wish,
        new: files(&[("lib/menu.php", b"1\n2\nnew\n"), ("public/a.css", b"new\n")]),
    };
    let both = files(&[
        ("lib/menu.php", b"wish\n2\nnew\n"),
        ("pages/notes.php", b"notes\n"),
    ]);
    assert_eq!(merge(&hashes(&wish), &apps), Ok(both));

    apps.new = files(&[("lib/menu.php", b"new\n2\n3\n")]);
    let does_not_fit = DoesNotFit {
        file: FilePath::new("lib/menu.php").unwrap(),
        why: Why::SamePlace,
    };
    assert_eq!(merge(&hashes(&wish), &apps), Err(does_not_fit));
}
