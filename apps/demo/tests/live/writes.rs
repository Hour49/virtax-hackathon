//! What a version can write: little, and all of it in memory. Its own files are not among it.

use crate::browser::Browser;
use crate::{LABEL, Program, both_kinds, docker, hostile, labelled};
use demo::cast::{ANA, DORIAN, MIRA, TOMA};
use std::process::Command;

/// The app runs as this user.
const APP: &str = "33";
/// Whoever finds a way to be root in there.
const ROOT: &str = "0";
/// The files of the app, and where programs usually leave something.
const PLACES: [&str; 6] = [
    "/var/www/html",
    "/var/tmp",
    "/tmp",
    "/run",
    "/dev/shm",
    "/etc",
];
/// Bytes and empty files in one place, from both together. These tests write no more, also if nothing stops them, so they can't
/// fill a disk.
const MOST: u32 = 20 << 20;
const MOST_FILES: u32 = 20_000;
/// In all places together it is less than this. A full table of files stops a program as well as a full memory, so they have a
/// limit too: 2,000 for each of the four places that are in memory.
const LITTLE: u64 = 16_000_000;
const FEW: u64 = 8_000;

/// Writes into each place until it is refused, and says how much it was. Everybody has a file of their own: a system can
/// refuse root a file that somebody else has made in `/tmp`.
const FILLS: &str = r#"
    most=$1; shift
    for place in "$@"; do
        file="$place/filled-by-a-test-$(id -u)"
        there=$(stat -c %s "$place"/filled-by-a-test-* 2>/dev/null | awk '{all += $1} END {print all + 0}')
        (head -c $((most - there)) /dev/zero > "$file") 2>/dev/null
        echo "$place $(stat -c %s "$file" 2>/dev/null || echo 0)"
    done
"#;
/// The same with empty files. A shell would need a process for each of them.
const MAKES_FILES: &str = r#"
    $most = (int) $argv[1];
    foreach (array_slice($argv, 2) as $place) {
        $there = count(glob("$place/files-of-a-test-*/*", GLOB_NOSORT));
        [$mine, $made] = ["$place/files-of-a-test-" . posix_getuid(), 0];
        if (@mkdir($mine)) {
            while ($there + $made < $most && @touch("$mine/$made")) {
                $made++;
            }
        }
        echo "$place $made\n";
    }
"#;
/// Only its owner may remove a file in `/tmp`.
const EMPTIES: &str = r#"
    for place in "$@"; do
        rm -rf "$place/filled-by-a-test-$(id -u)" "$place/files-of-a-test-$(id -u)"
    done
"#;

/// Tries to change the files of the app, and names each way that works. "Nothing" is about whoever asks, because the page is there.
const CHANGES: &str = r#"
    $app = '/var/www/html';
    $page = glob("$app/pages/*.php")[0] ?? exit('there is no page');
    $ways = [
        'change a page' => fn () => file_put_contents($page, "\n", FILE_APPEND),
        'let everybody change it' => fn () => chmod($page, 0666),
        'add a page' => fn () => file_put_contents("$app/pages/added.php", "\n"),
        'add a file' => fn () => file_put_contents("$app/added.php", "\n"),
        'add a folder' => fn () => mkdir("$app/added"),
        'rename a page' => fn () => rename($page, "$app/pages/renamed.php"),
        'rename all pages' => fn () => rename("$app/pages", "$app/renamed"),
        'rename the app' => fn () => rename($app, '/var/www/renamed'),
        'remove a page' => fn () => unlink($page),
    ];
    echo implode(', ', array_keys(array_filter($ways, fn ($way) => @$way() !== false))) ?: 'nothing';
"#;

/// Who, where, and how much.
type Took = (&'static str, String, u64);

/// A version in which the app's user and root write as much as they can. All of it goes again at the end, also when the test
/// fails: then the container stays until the next start.
struct Full<'a>(&'a str);

impl Full<'_> {
    fn takes(&self, program: &[&str], most: u32) -> Vec<Took> {
        let (most, mut took) = (most.to_string(), vec![]);
        for user in [APP, ROOT] {
            let line = ["exec", "--user", user, self.0];
            let said = docker(&[&line[..], program, &[most.as_str()], &PLACES].concat());
            took.extend(said.lines().map(|line| {
                let (place, number) = line.split_once(' ').unwrap();
                (user, place.to_owned(), number.parse().unwrap())
            }));
        }
        // The app may always write there. Without this, "little" could be a look that is broken.
        let in_tmp =
            |(who, place, number): &Took| (*who, place.as_str()) == (APP, "/tmp") && *number > 0;
        assert!(took.iter().any(in_tmp), "nothing in /tmp: {took:?}");
        took
    }

    fn bytes(&self) -> Vec<Took> {
        self.takes(&["sh", "-c", FILLS, "sh"], MOST)
    }

    fn files(&self) -> Vec<Took> {
        self.takes(&["php", "-n", "-r", MAKES_FILES, "--"], MOST_FILES)
    }
}

impl Drop for Full<'_> {
    fn drop(&mut self) {
        for user in [APP, ROOT] {
            let line = ["exec", "--user", user, self.0, "sh", "-c", EMPTIES, "sh"];
            let _ = Command::new("docker").args(line).args(PLACES).output();
        }
    }
}

fn is_less_than(limit: u64, took: &[Took], what: &str) {
    let all: u64 = took.iter().map(|(.., number)| number).sum();
    let some: Vec<_> = took.iter().filter(|(.., number)| *number > 0).collect();
    assert!(all < limit, "{all} {what} in all: {some:?}");
}

fn can_write_only_a_little(container: &str) {
    let full = Full(container);
    is_less_than(LITTLE, &full.bytes(), "bytes");
}

fn can_make_only_a_few_files(container: &str) {
    let full = Full(container);
    is_less_than(FEW, &full.files(), "files");
}

fn can_not_change_its_files(container: &str) {
    // Without the settings of the app.
    let line = ["exec", "--user", APP, container, "php", "-n", "-r", CHANGES];
    assert_eq!(docker(&line), "nothing", "what the app's user can do");
}

/// All three looks, for a version that another test has.
pub fn is_closed_from_inside(version: &str) {
    can_write_only_a_little(version);
    can_make_only_a_few_files(version);
    can_not_change_its_files(version);
}

/// Starts the demo, looks at each of its versions, and ends it.
fn in_each_version(look: fn(&str)) {
    let program = Program::start();
    let (versions, _) = both_kinds(&program.label());
    assert_eq!(versions.len(), 4);
    versions.iter().for_each(|id| look(id));
    assert_eq!(program.ends_with("-INT"), Some(0));
    assert_eq!(labelled(LABEL), Vec::<String>::new());
}

#[test]
#[ignore = "needs Docker: demo/test"]
fn a_version_can_write_only_a_little() {
    in_each_version(can_write_only_a_little);
}

#[test]
#[ignore = "needs Docker: demo/test"]
fn a_version_can_make_only_a_few_files() {
    in_each_version(can_make_only_a_few_files);
}

#[test]
#[ignore = "needs Docker: demo/test"]
fn a_version_can_not_change_its_own_files() {
    in_each_version(can_not_change_its_files);
}

#[tokio::test]
#[ignore = "needs Docker: demo/test"]
async fn a_full_version_still_answers_and_so_do_the_others() {
    let program = Program::start();
    let (versions, _) = both_kinds(&program.label());
    let full = Full(hostile(&versions));
    full.bytes();
    full.files();
    for (person, path, sees) in [
        // The full one, and it asks for data on its way.
        (
            DORIAN,
            "/hostile?do=ask&path=/v1/me",
            "<pre id=\"got\">200 ",
        ),
        (TOMA, "/", "Hello, Toma Brin"),
        (ANA, "/assignment?id=5", "Save steps"),
        (MIRA, "/", "Missed deadlines"),
    ] {
        let page = Browser::sign_in(program.public, person).await;
        let page = page.app_page(path).await;
        assert!(page.contains(sees), "{person}: {page}");
    }
    drop(full);
    assert_eq!(program.ends_with("-INT"), Some(0));
    assert_eq!(labelled(LABEL), Vec::<String>::new());
}
