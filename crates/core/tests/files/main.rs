//! The files of a version are made again from what the ledger keeps: those of the main app, and then the change of
//! each build on the way. The tests of `apply` itself are in `crates/wishes`.

// Clippy lets test functions do this, but not the helper functions around them.
#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

mod calls;
mod on_the_main_app;

use calls::Calls;
use yours_core::files::{
    ApplyError, Differs, MadeOf, Misfit, NoWay, NotAsBuilt, changed_by, files_of, made_of,
};
use yours_core::formats::change::{Block, FilePath, SourceFile};
use yours_core::formats::release::{AppSource, ImageRef};
use yours_core::ids::Hash;
use yours_core::ports::ledger::{Ledger, LedgerError};
use yours_core::serves::AppVersion;
use yours_core::text::{Few, Text};
use yours_core::version::{Base, Build, VersionRecord};
use yours_testkit::build::{built, file, person, point, release, version, wish};
use yours_testkit::ledger::FakeLedger;
use yours_testkit::run;

const HOME: &str = "pages/home.php";
const NOTES: &str = "pages/notes.php";
const MORE: &str = "pages/more.php";
const IDS: [&str; 3] = ["first", "second", "third"];
/// A line of somebody's code. No log and no reason may repeat it.
const SECRET: &str = "$secret = 'a line of the change';";

fn path(name: &str) -> FilePath {
    FilePath::new(name).unwrap()
}

fn new(name: &str, content: &str) -> Block {
    Block::New {
        file: path(name),
        content: content.to_owned(),
    }
}

fn edit(name: &str, find: &str, replace: &str) -> Block {
    Block::Edit {
        file: path(name),
        find: Text::new(find).unwrap(),
        replace: replace.to_owned(),
    }
}

/// Two files that no wish changes. One of them is no text, so no block could change it.
fn left_alone() -> [SourceFile; 2] {
    let odd = SourceFile {
        path: path("pages/odd.php"),
        content: b"one\r\ntwo\xff".to_vec(),
    };
    [odd, file("public/style.css", "h1 { color: black }\n")]
}

/// Not in the order of the paths: nobody has promised that a machine sorts them.
fn main_app() -> Vec<SourceFile> {
    let [odd, style] = left_alone();
    vec![style, file(HOME, "Home\nTasks\nBye\n"), odd]
}

/// A build with this change, that names these files.
fn build(id: &str, change: Vec<Block>, makes: &SourceFile) -> Build {
    Build {
        change: Few::new(change).unwrap(),
        files: [(makes.path.clone(), Hash::of(&makes.content))].into(),
        ..built(id).build.unwrap()
    }
}

/// Three wishes on each other. The first and the third change the same page, and the third one finds its place only
/// after the first. The second one makes a page.
fn chain() -> [Build; 3] {
    let first = edit(HOME, "Tasks\n", "Tasks\nMy notes\n");
    let third = edit(HOME, "My notes\n", "My own notes\n");
    [
        build(
            "first",
            vec![first],
            &file(HOME, "Home\nTasks\nMy notes\nBye\n"),
        ),
        build(
            "second",
            vec![new(NOTES, "The notes\n")],
            &file(NOTES, "The notes\n"),
        ),
        build(
            "third",
            vec![third],
            &file(HOME, "Home\nTasks\nMy own notes\nBye\n"),
        ),
    ]
}

#[test]
fn an_app_is_the_main_app_with_each_change_on_it() {
    let notes = || Some(file(NOTES, "The notes\n"));
    for (many, home, notes) in [
        (0, "Home\nTasks\nBye\n", None),
        (1, "Home\nTasks\nMy notes\nBye\n", None),
        (2, "Home\nTasks\nMy notes\nBye\n", notes()),
        (3, "Home\nTasks\nMy own notes\nBye\n", notes()),
    ] {
        let mut expected = vec![file(HOME, home)];
        expected.extend(notes);
        expected.extend(left_alone());
        let files = files_of(main_app(), &chain()[..many]);
        assert_eq!(files, Ok(expected), "{many} builds");
    }
}

fn also(build: &mut Build, block: Block) {
    let mut blocks = build.change.as_slice().to_vec();
    blocks.push(block);
    build.change = Few::new(blocks).unwrap();
}

/// Breaks a build, and says what the error has to be.
type Breaks = fn(&mut Build) -> Differs;

/// What can be wrong with a build.
const WRONG: [(&str, Breaks); 4] = [
    ("a block does not fit", |build| {
        build.change = Few::new(vec![edit(HOME, &format!("{SECRET}\n"), "x\n")]).unwrap();
        Differs::Misfit(ApplyError {
            block: 1,
            file: path(HOME),
            why: Misfit::NoMatch {
                start: SECRET.to_owned(),
            },
        })
    }),
    ("a file has other bytes", |build| {
        let (name, hash) = build.files.iter_mut().next().unwrap();
        *hash = Hash::of(b"other bytes");
        Differs::OtherFile(name.clone())
    }),
    ("the change makes a file too many", |build| {
        also(build, new(MORE, "more\n"));
        Differs::OtherFile(path(MORE))
    }),
    ("the change makes a file too few", |build| {
        build.files.insert(path(MORE), Hash::of(b"more\n"));
        Differs::OtherFile(path(MORE))
    }),
];

/// Wherever it stands: the files of the last one say nothing about those below it.
#[test]
fn a_build_that_does_not_make_its_files_is_named() {
    for (what, breaks) in WRONG {
        for place in 0..3 {
            let mut chain = chain();
            let why = breaks(&mut chain[place]);
            let build = chain[place].hash.clone();
            let answer = files_of(main_app(), &chain);
            assert_eq!(answer, Err(NotAsBuilt { build, why }), "{what}, {place}");
        }
    }
}

/// For the log, which is read by people who may not see the code of everybody.
#[test]
fn the_error_names_the_build_and_the_file_and_no_line_of_code() {
    for (what, breaks) in WRONG {
        let mut build = chain()[0].clone();
        let why = breaks(&mut build);
        let name = match &why {
            Differs::Misfit(error) => error.file.to_string(),
            Differs::OtherFile(name) => name.to_string(),
        };
        let hash = build.hash.0.to_string();
        let build = build.hash;
        let text = NotAsBuilt { build, why }.to_string();
        assert!(
            text.contains(&hash) && text.contains(&name),
            "{what}: {text}"
        );
        assert!(!text.contains("secret"), "{what}: {text}");
    }
}

#[test]
fn a_change_has_to_make_exactly_what_was_built() {
    let made = |build: &Build| changed_by(&main_app(), &build.change, &build.files);
    let home = file(HOME, "Home\nTasks\nMy notes\nBye\n");
    assert_eq!(made(&chain()[0]), Ok(vec![home.clone()]));
    for (what, breaks) in WRONG {
        let mut build = chain()[0].clone();
        let why = breaks(&mut build);
        assert_eq!(made(&build), Err(why), "{what}");
    }
    // A build does not name a file that ends up as it was.
    let mut build = chain()[0].clone();
    let line = "h1 { color: black }\n";
    also(&mut build, edit("public/style.css", line, line));
    assert_eq!(made(&build), Ok(vec![home]));
}

/// The rows of `chain`, each on the one before it and by these people.
fn rows(authors: [&str; 3]) -> Vec<VersionRecord> {
    let parents = [AppVersion::Main, wish(IDS[0]), wish(IDS[1])];
    let rows = IDS.iter().zip(chain()).zip(parents).zip(authors);
    let row =
        |(((id, build), parent), author): (((&&str, Build), AppVersion), &str)| VersionRecord {
            parent,
            author: person(author),
            build: Some(build),
            ..built(id)
        };
    rows.map(row).collect()
}

/// These rows, and the clean points of these releases.
fn ledger(rows: &[VersionRecord], bases: &[&str]) -> FakeLedger {
    let ledger = FakeLedger::default();
    for id in bases {
        let image = format!("class-app@sha256:{}", Hash::of(id.as_bytes()));
        let reference = ImageRef::new(image).unwrap();
        let base = Base {
            release: release(id),
            app: AppSource::Image { reference },
            point: point(&format!("base-of-{id}")),
            school: point(&format!("school-of-{id}")),
        };
        run(ledger.save_base(&base)).unwrap();
    }
    for row in rows {
        run(ledger.save_version(row)).unwrap();
    }
    ledger
}

const BOTH: [&str; 2] = ["release-1", "release-2"];

fn way(ledger: &dyn Ledger, app: &AppVersion, id: &str) -> Result<MadeOf, NoWay> {
    run(made_of(ledger, app, &release(id)))
}

#[test]
fn the_way_leads_from_the_main_app_of_the_release_up_to_the_version() {
    // By one person, the first one by somebody else, and by three. Nobody asks.
    for authors in [
        ["ana", "ana", "ana"],
        ["ben", "ana", "ana"],
        ["ben", "cleo", "ana"],
    ] {
        let ledger = ledger(&rows(authors), &BOTH);
        let apps = [
            AppVersion::Main,
            wish("first"),
            wish("second"),
            wish("third"),
        ];
        for (many, app) in apps.iter().enumerate() {
            let expected = MadeOf {
                main: point("base-of-release-1"),
                builds: chain()[..many].to_vec(),
            };
            assert_eq!(way(&ledger, app, "release-1"), Ok(expected), "{app}");
        }
        let expected = MadeOf {
            main: point("base-of-release-2"),
            builds: vec![],
        };
        assert_eq!(way(&ledger, &AppVersion::Main, "release-2"), Ok(expected));
    }
}

/// Takes the version at this place away, or what is needed of it.
type Goes = fn(&mut Vec<VersionRecord>, usize);

/// A shorter chain would give an app that nobody has built.
#[test]
fn a_version_that_is_missing_on_the_way_is_named() {
    let is_missing: [(&str, Goes); 3] = [
        ("no row", |rows, place| {
            rows.remove(place);
        }),
        ("no build", |rows, place| rows[place].build = None),
        ("a build for another release", |rows, place| {
            rows[place].build.as_mut().unwrap().release = release("release-2");
        }),
    ];
    for (what, goes) in is_missing {
        for (place, id) in IDS.iter().enumerate() {
            let mut rows = rows(["ana"; 3]);
            goes(&mut rows, place);
            let answer = way(&ledger(&rows, &BOTH), &wish("third"), "release-1");
            assert_eq!(answer, Err(NoWay::NotBuilt(version(id))), "{what}: {id}");
        }
    }
}

/// The last step of a switch removes the clean point of the release before.
#[test]
fn a_release_without_a_clean_point_is_named() {
    let ledger = ledger(&rows(["ana"; 3]), &["release-2"]);
    for app in [AppVersion::Main, wish("first"), wish("third")] {
        let answer = way(&ledger, &app, "release-1");
        assert_eq!(answer, Err(NoWay::NoBase(release("release-1"))), "{app}");
    }
}

/// Whoever takes a failure for a missing version pays for a question that nobody needs.
#[test]
fn a_ledger_that_fails_is_no_missing_version() {
    for fails in 1..100 {
        let ledger = Calls::new(ledger(&rows(["ana"; 3]), &BOTH), fails);
        let answer = way(&ledger, &wish("third"), "release-1");
        if !ledger.has_failed() {
            assert_eq!(answer.map(|made_of| made_of.builds.len()), Ok(3));
            assert!(fails > 1, "nobody has asked the ledger");
            return;
        }
        let failed = matches!(answer, Err(NoWay::Ledger(LedgerError::Failed { .. })));
        assert!(failed, "call {fails}: {answer:?}");
    }
}

#[test]
fn versions_that_are_built_on_each_other_in_a_circle_are_damaged() {
    for (first_on, app) in [
        ("third", "third"),
        ("third", "first"),
        ("first", "first"),
        ("first", "third"),
    ] {
        let mut rows = rows(["ana"; 3]);
        rows[0].parent = wish(first_on);
        let ledger = Calls::new(ledger(&rows, &BOTH), 0);
        let answer = way(&ledger, &wish(app), "release-1");
        let is_damaged = matches!(answer, Err(NoWay::Ledger(LedgerError::Damaged { .. })));
        assert!(is_damaged, "the first one is on the {first_on}: {answer:?}");
    }
}
