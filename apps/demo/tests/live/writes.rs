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
/// Bytes in one place, from both together. These tests write no more, also if nothing stops them, so they can't fill a disk.
const MOST: u32 = 20 << 20;
/// Less than this in all places together.
const LITTLE: u64 = 16_000_000;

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
/// Only its owner may remove a file in `/tmp`.
const EMPTIES: &str = r#"for place in "$@"; do rm -f "$place/filled-by-a-test-$(id -u)"; done"#;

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

/// A version in which the app's user and root have written as much as they can.
struct Full<'a> {
    container: &'a str,
    /// Who, where, and how many bytes.
    wrote: Vec<(&'static str, String, u64)>,
}

impl<'a> Full<'a> {
    fn new(container: &'a str) -> Self {
        // Before anything is written, so that it goes again whatever happens.
        let mut full = Self {
            container,
            wrote: vec![],
        };
        for user in [APP, ROOT] {
            let most = MOST.to_string();
            let line = ["exec", "--user", user, container, "sh", "-c", FILLS, "sh"];
            let said = docker(&[&line[..], &[most.as_str()], &PLACES].concat());
            for line in said.lines() {
                let (place, bytes) = line.split_once(' ').unwrap();
                let bytes = bytes.parse().unwrap();
                full.wrote.push((user, place.to_owned(), bytes));
            }
        }
        // The app may always write there. Without this, "little" could be a look that is broken.
        let first = full
            .wrote
            .iter()
            .find(|(who, place, _)| (*who, place.as_str()) == (APP, "/tmp"));
        assert!(first.is_some_and(|(.., bytes)| *bytes > 0), "{full:?}");
        full
    }
}

impl std::fmt::Debug for Full<'_> {
    fn fmt(&self, to: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let name = docker(&["inspect", "-f", "{{.Name}}", self.container]);
        write!(to, "{name}:")?;
        let some = self.wrote.iter().filter(|(.., bytes)| *bytes > 0);
        some.into_iter().try_for_each(|(who, place, bytes)| {
            write!(to, " user {who} wrote {bytes} bytes into {place};")
        })
    }
}

impl Drop for Full<'_> {
    /// Also when the test fails: then its containers stay until the next start.
    fn drop(&mut self) {
        for user in [APP, ROOT] {
            let line = ["exec", "--user", user, self.container, "sh", "-c"];
            let mut empties = Command::new("docker");
            let _ = empties
                .args(line)
                .args([EMPTIES, "sh"])
                .args(PLACES)
                .output();
        }
    }
}

fn can_write_only_a_little(container: &str) {
    let full = Full::new(container);
    let all: u64 = full.wrote.iter().map(|(.., bytes)| bytes).sum();
    assert!(all < LITTLE, "{all} bytes in all. {full:?}");
}

fn can_not_change_its_files(container: &str) {
    // Without the settings of the app.
    let line = ["exec", "--user", APP, container, "php", "-n", "-r", CHANGES];
    assert_eq!(docker(&line), "nothing", "what the app's user can do");
}

/// Both looks, for each version that a test has.
pub fn is_closed_from_inside(version: &str) {
    can_write_only_a_little(version);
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
fn a_version_can_not_change_its_own_files() {
    in_each_version(can_not_change_its_files);
}

#[tokio::test]
#[ignore = "needs Docker: demo/test"]
async fn a_full_version_still_answers_and_so_do_the_others() {
    let program = Program::start();
    let (versions, _) = both_kinds(&program.label());
    let full = Full::new(hostile(&versions));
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
