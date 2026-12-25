//! What a fresh machine of the main app has to get to run a version with a change on top.

use super::{HOME, MORE, NOTES, chain, main_app};
use std::collections::BTreeMap;
use yours_core::files::{MadeOf, files_of, on_the_main_app};
use yours_core::formats::change::SourceFile;
use yours_testkit::build::{file, point};

/// A machine with the files of `there`, after these were written into it.
fn written(there: &[SourceFile], files: &[SourceFile]) -> Vec<SourceFile> {
    let all = there.iter().chain(files);
    let all: BTreeMap<_, _> = all.map(|file| (&file.path, file)).collect();
    all.into_values().cloned().collect()
}

/// The first and the third wish of `chain` change the same page, and the second one makes a page.
#[test]
fn each_file_of_the_builds_and_of_the_change_comes_once_and_as_it_is_at_the_end() {
    let (more, mine) = (file(MORE, "more\n"), file(NOTES, "My notes\n"));
    let change = [mine.clone(), more.clone()];
    let first = file(HOME, "Home\nTasks\nMy notes\nBye\n");
    let third = file(HOME, "Home\nTasks\nMy own notes\nBye\n");
    let notes = file(NOTES, "The notes\n");
    for (many, changed, expected) in [
        (0, &[][..], vec![]),
        (0, &change, vec![more.clone(), mine.clone()]),
        (1, &[], vec![first.clone()]),
        (2, &[], vec![first.clone(), notes.clone()]),
        (3, &[], vec![third.clone(), notes]),
        (2, &change, vec![first, more.clone(), mine.clone()]),
        (3, &change, vec![third, more, mine]),
    ] {
        let what = format!("{many} builds, {} files changed", changed.len());
        let made_of = MadeOf {
            main: point("base"),
            builds: chain()[..many].to_vec(),
        };
        let app = files_of(main_app(), &made_of.builds).unwrap();
        let files = on_the_main_app(&app, &made_of.named(), changed);
        assert_eq!(files, expected, "{what}");
        // Together with the main app, that is the whole app with the change.
        let whole = written(&app, changed);
        assert_eq!(written(&main_app(), &files), whole, "{what}");
    }
}
