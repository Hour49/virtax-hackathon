//! The layer test: fails when a crate depends on something that the table under "Layers" in
//! docs/ARCHITECTURE.md does not allow. A change to that table is made here too.

use serde::Deserialize;

/// The part of `cargo metadata` that we read.
#[derive(Debug, Deserialize)]
pub struct Metadata {
    pub packages: Vec<Package>,
}

#[derive(Debug, Deserialize)]
pub struct Package {
    pub name: String,
    pub dependencies: Vec<Dependency>,
}

#[derive(Debug, Deserialize)]
pub struct Dependency {
    /// The real package name, also when the manifest renames it.
    pub name: String,
    pub kind: Option<Kind>,
    /// Only our own crates have a path.
    pub path: Option<String>,
}

/// `cargo metadata` leaves the kind out for a normal dependency.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Dev,
    Build,
}

/// Which of our own crates a crate may use.
#[derive(Debug, Clone, Copy)]
enum Ours {
    Nothing,
    Core,
    /// Core, and these that several features share.
    CoreAnd(&'static [&'static str]),
    Everything,
}

/// Which outside libraries a crate may use.
#[derive(Debug, Clone, Copy)]
enum Outside {
    Only(&'static [&'static str]),
    /// Only these, and only `tests` more in its tests.
    OnlyAlsoInTests {
        names: &'static [&'static str],
        tests: &'static [&'static str],
    },
    /// One library that talks to the outside, next to those in `BESIDE_THE_ONE`.
    One,
    Any,
}

const CORE: &str = "yours-core";
const TESTKIT: &str = "yours-testkit";
const PAGES: &str = "yours-pages";
const STEPS: &str = "yours-steps";

/// Every crate may use these: they do no input or output of their own.
const EVERYWHERE: [&str; 4] = ["serde", "serde_json", "thiserror", "tracing"];
/// An adapter may use these next to its one library that talks to the outside.
/// `tokio-stream` is the trait that the virtax SDK takes its input as. `postgres-protocol` is a part of
/// `tokio-postgres`, and hashes a password as the server does. `rustix` ends a program that we have started,
/// with all of its children: tokio can end only the first process.
const BESIDE_THE_ONE: [&str; 5] = [
    "postgres-protocol",
    "rustix",
    "sha2",
    "tokio",
    "tokio-stream",
];

/// The doorman gets a list of its own, because it runs on the worker and must stay small.
const DOORMAN: [&str; 11] = [
    "anyhow",
    "http-body-util",
    "hyper",
    "hyper-util",
    "prost",
    "prost-build",
    "tokio",
    "tonic",
    "tonic-build",
    "tonic-prost",
    "tonic-prost-build",
];

/// The table in docs/ARCHITECTURE.md. A crate that is not in it has no rule, and that is an error.
fn rule(package: &str) -> Option<(Ours, Outside)> {
    Some(match package {
        // Its tests may use the fakes, but only from its tests/ folder: a unit test would see two
        // copies of core's types.
        CORE => (
            Ours::Nothing,
            Outside::OnlyAlsoInTests {
                names: &["sha2"],
                tests: &["proptest"],
            },
        ),
        "yours-fleet" => (Ours::Core, Outside::Only(&["tokio"])),
        "yours-access" => (Ours::Core, Outside::Only(&["base64", "hmac", "sha2"])),
        "yours-wishes" => (Ours::Core, Outside::Only(&["similar"])),
        "yours-checks" => (Ours::CoreAnd(&[PAGES, STEPS]), Outside::Only(&[])),
        "yours-updates" => (
            Ours::CoreAnd(&[PAGES, STEPS]),
            // `futures-util` joins futures, so that a few things can wait at the same time. It does no input or
            // output.
            Outside::Only(&["diffy", "futures-util", "scraper"]),
        ),
        STEPS => (Ours::CoreAnd(&[PAGES]), Outside::Only(&[])),
        PAGES => (Ours::Nothing, Outside::Only(&["scraper", "html5ever"])),
        "yours-sharing" | TESTKIT => (Ours::Core, Outside::Only(&[])),
        "yours-adapter-llm"
        | "yours-adapter-postgres"
        | "yours-adapter-sqlite"
        | "yours-adapter-virtax" => (Ours::Core, Outside::One),
        "control" | "bench" | "demo" => (Ours::Everything, Outside::Any),
        "doorman" => (Ours::Core, Outside::Only(&DOORMAN)),
        // This crate is a test, not a layer.
        "yours-layers" => (Ours::Nothing, Outside::Only(&[])),
        _ => return None,
    })
}

/// Every dependency that breaks the table, as one readable line each.
pub fn violations(metadata: &Metadata) -> Vec<String> {
    metadata.packages.iter().flat_map(check_package).collect()
}

fn check_package(package: &Package) -> Vec<String> {
    let name = &package.name;
    let Some((ours, outside)) = rule(name) else {
        return vec![format!("{name} is not in the layer table")];
    };
    let mut found: Vec<String> = package
        .dependencies
        .iter()
        .filter(|dependency| !allowed(dependency, ours, outside))
        .map(|dependency| format!("{name} may not depend on {}", dependency.name))
        .collect();

    let mut libraries: Vec<&str> = package
        .dependencies
        .iter()
        .filter(|dependency| dependency.path.is_none() && dependency.kind != Some(Kind::Dev))
        .map(|dependency| dependency.name.as_str())
        .filter(|library| !EVERYWHERE.contains(library) && !BESIDE_THE_ONE.contains(library))
        .collect();
    libraries.sort_unstable();
    libraries.dedup();
    if matches!(outside, Outside::One) && libraries.len() > 1 {
        found.push(format!(
            "{name} may use one library that talks to the outside, not {}",
            libraries.join(", ")
        ));
    }
    found
}

fn allowed(dependency: &Dependency, ours: Ours, outside: Outside) -> bool {
    let name = dependency.name.as_str();
    let dev = dependency.kind == Some(Kind::Dev);
    if dependency.path.is_some() {
        let fakes_in_tests = dev && name == TESTKIT;
        return fakes_in_tests
            || match ours {
                Ours::Everything => true,
                Ours::Core => name == CORE,
                Ours::CoreAnd(more) => name == CORE || more.contains(&name),
                Ours::Nothing => false,
            };
    }
    // Errors are typed everywhere but in apps/, also in tests.
    let free_in_tests = dev && name != "anyhow";
    match outside {
        Outside::Any => true,
        Outside::Only(names) => {
            free_in_tests || EVERYWHERE.contains(&name) || names.contains(&name)
        }
        Outside::OnlyAlsoInTests { names, tests } => {
            EVERYWHERE.contains(&name) || names.contains(&name) || (dev && tests.contains(&name))
        }
        // How many there are is counted for the whole crate.
        Outside::One => name != "anyhow",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::{Path, PathBuf};
    use std::process::Command;

    /// A made-up workspace with one crate. Each dependency is (name, kind, is it our own crate).
    fn graph(package: &str, dependencies: &[(&str, Option<&str>, bool)]) -> Metadata {
        let dependencies: Vec<_> = dependencies
            .iter()
            .map(|(name, kind, own)| {
                serde_json::json!({
                    "name": name,
                    "kind": kind,
                    "path": own.then(|| format!("/made-up/{name}")),
                })
            })
            .collect();
        serde_json::from_value(serde_json::json!({
            "packages": [{ "name": package, "dependencies": dependencies }]
        }))
        .unwrap()
    }

    #[test]
    fn this_workspace_follows_the_table() {
        let output = Command::new(env!("CARGO"))
            .args(["metadata", "--no-deps", "--format-version=1", "--locked"])
            .current_dir(env!("CARGO_MANIFEST_DIR"))
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let metadata: Metadata = serde_json::from_slice(&output.stdout).unwrap();

        // Without this, an empty answer from cargo would pass.
        assert!(metadata.packages.iter().any(|package| package.name == CORE));
        assert_eq!(violations(&metadata), Vec::<String>::new());
    }

    /// Without the feature, cargo leaves such a target out of `cargo test` and says nothing. So a test turns on
    /// what it needs in the dev-dependencies of its crate.
    #[test]
    fn cargo_leaves_out_no_test_quietly() {
        let output = Command::new(env!("CARGO"))
            .args(["metadata", "--no-deps", "--format-version=1", "--locked"])
            .current_dir(env!("CARGO_MANIFEST_DIR"))
            .output()
            .unwrap();
        let metadata: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        let packages = metadata["packages"].as_array().unwrap().iter();
        let targets: Vec<_> = packages
            .flat_map(|package| package["targets"].as_array().unwrap())
            .collect();
        let is_test = |target: &&&serde_json::Value| target["test"] == true;
        assert!(targets.iter().filter(is_test).count() > 20);
        let names = |target: &&serde_json::Value| target["name"].to_string();
        let needs = targets
            .iter()
            .filter(|target| target.get("required-features").is_some());
        assert_eq!(needs.map(names).collect::<Vec<_>>(), Vec::<String>::new());
    }

    /// `cargo metadata` would show the fakes of `control` also when they are behind a feature. The tree shows what is
    /// in the program that `cargo build` makes, through all crates. It is only about `control`: another program may be
    /// made of fakes on purpose.
    #[test]
    fn control_has_no_fakes_in_it() {
        let output = Command::new(env!("CARGO"))
            .args(["tree", "--locked", "--package", "control"])
            .args(["--edges", "normal,build", "--prefix", "none"])
            .current_dir(env!("CARGO_MANIFEST_DIR"))
            .output()
            .unwrap();
        let errors = String::from_utf8_lossy(&output.stderr);
        assert!(output.status.success(), "{errors}");
        let tree = String::from_utf8(output.stdout).unwrap();
        let names: Vec<_> = tree
            .lines()
            .filter_map(|line| line.split(' ').next())
            .collect();
        assert!(names.contains(&CORE), "cargo shows no tree");
        assert!(!names.contains(&TESTKIT), "control has the test kit in it");
    }

    /// A plain `cargo build` builds all crates together, and a feature that one of them turns on in `control` is on in
    /// the program too.
    #[test]
    fn no_other_crate_turns_the_fakes_of_control_on() {
        let output = Command::new(env!("CARGO"))
            .args(["tree", "--locked", "--workspace", "--format", "{p}|{f}"])
            .args(["--edges", "normal,build", "--prefix", "none"])
            .current_dir(env!("CARGO_MANIFEST_DIR"))
            .output()
            .unwrap();
        let errors = String::from_utf8_lossy(&output.stderr);
        assert!(output.status.success(), "{errors}");
        let tree = String::from_utf8(output.stdout).unwrap();
        let of_control: Vec<_> = tree
            .lines()
            .filter(|line| line.starts_with("control v"))
            .collect();
        assert!(!of_control.is_empty(), "cargo shows no control");
        for line in of_control {
            // The folder is in the line too, and it can have any name.
            let (_, features) = line.rsplit_once('|').unwrap();
            assert!(!features.contains("offline"), "{line}");
        }
    }

    /// Expects exactly one complaint about each (package, dependency, kind).
    fn assert_forbidden(own: bool, cases: &[(&str, &str, Option<&str>)]) {
        for (package, dependency, kind) in cases {
            assert_eq!(
                violations(&graph(package, &[(dependency, *kind, own)])),
                [format!("{package} may not depend on {dependency}")]
            );
        }
    }

    #[test]
    fn forbidden_crates_of_ours_are_reported() {
        assert_forbidden(
            true,
            &[
                (CORE, "yours-fleet", None),
                ("yours-updates", "yours-wishes", None),
                ("yours-updates", "yours-wishes", Some("dev")),
                ("yours-fleet", "yours-adapter-virtax", None),
                ("yours-adapter-sqlite", "yours-adapter-llm", None),
                ("doorman", "yours-access", None),
                // The fakes are for tests only.
                ("yours-access", TESTKIT, None),
                ("yours-access", TESTKIT, Some("build")),
            ],
        );
    }

    #[test]
    fn forbidden_libraries_are_reported() {
        assert_forbidden(
            false,
            &[
                (CORE, "tokio", None),
                (CORE, "rusqlite", None),
                (CORE, "hyper", None),
                // Core does no input or output in its tests either.
                (CORE, "tokio", Some("dev")),
                (CORE, "rusqlite", Some("dev")),
                (CORE, "hyper", Some("dev")),
                (CORE, "anyhow", Some("dev")),
                (CORE, "proptest", None),
                ("doorman", "tokio-postgres", None),
                ("doorman", "rusqlite", Some("build")),
                ("yours-checks", "tokio", None),
                ("yours-fleet", "virtax", None),
                ("yours-adapter-llm", "anyhow", None),
                ("yours-wishes", "anyhow", Some("dev")),
            ],
        );
    }

    /// The parser of hostile pages stays in one crate, with the limits around it.
    #[test]
    fn only_the_page_reader_uses_the_parser() {
        let parser = [("html5ever", None, false), ("scraper", None, false)];
        assert_eq!(violations(&graph(PAGES, &parser)), Vec::<String>::new());
        assert_forbidden(
            false,
            &[
                ("yours-checks", "html5ever", None),
                ("yours-checks", "scraper", None),
                ("yours-updates", "html5ever", None),
                ("yours-wishes", "html5ever", None),
            ],
        );
    }

    #[test]
    fn two_features_share_the_page_reader() {
        for feature in ["yours-checks", "yours-updates"] {
            let both = [(CORE, None, true), (PAGES, None, true)];
            assert_eq!(violations(&graph(feature, &both)), Vec::<String>::new());
        }
        assert_forbidden(
            true,
            &[
                ("yours-wishes", PAGES, None),
                (CORE, PAGES, None),
                // It knows nothing of ours, so whoever reads pages can use it.
                (PAGES, CORE, None),
                (PAGES, "yours-checks", None),
            ],
        );
    }

    #[test]
    fn two_features_share_the_steps_on_a_page() {
        let both = [(CORE, None, true), (PAGES, None, true)];
        assert_eq!(violations(&graph(STEPS, &both)), Vec::<String>::new());
        for feature in ["yours-checks", "yours-updates"] {
            let steps = graph(feature, &[(STEPS, None, true)]);
            assert_eq!(violations(&steps), Vec::<String>::new());
        }
        assert_forbidden(
            true,
            &[
                ("yours-wishes", STEPS, None),
                (CORE, STEPS, None),
                (PAGES, STEPS, None),
                (STEPS, "yours-checks", None),
                (STEPS, "yours-updates", None),
            ],
        );
        assert_forbidden(false, &[(STEPS, "tokio", None), (STEPS, "scraper", None)]);
    }

    /// Also not the two that share a crate.
    #[test]
    fn no_feature_uses_another_one() {
        let features = ["fleet", "access", "wishes", "checks", "updates", "sharing"]
            .map(|name| format!("yours-{name}"));
        for feature in &features {
            for other in features.iter().filter(|other| *other != feature) {
                for kind in [None, Some("dev"), Some("build")] {
                    assert_forbidden(true, &[(feature, other, kind)]);
                }
            }
        }
    }

    #[test]
    fn an_adapter_with_two_libraries_for_the_outside_is_reported() {
        let two = graph(
            "yours-adapter-postgres",
            &[
                ("first", None, false),
                ("second", None, false),
                ("tokio", None, false),
                ("serde", None, false),
            ],
        );
        assert_eq!(
            violations(&two),
            [
                "yours-adapter-postgres may use one library that talks to the outside, not first, second"
            ]
        );
    }

    #[test]
    fn a_crate_without_a_rule_is_reported() {
        assert_eq!(
            violations(&graph("newcomer", &[])),
            ["newcomer is not in the layer table"]
        );
    }

    #[test]
    fn every_crate_may_use_the_shared_libraries() {
        let shared = EVERYWHERE.map(|library| (library, None, false));
        for package in [
            CORE,
            "yours-sharing",
            TESTKIT,
            "yours-adapter-llm",
            "doorman",
        ] {
            assert_eq!(violations(&graph(package, &shared)), Vec::<String>::new());
        }
    }

    #[test]
    fn allowed_dependencies_pass() {
        let cases = [
            graph(
                CORE,
                &[
                    ("sha2", None, false),
                    ("proptest", Some("dev"), false),
                    (TESTKIT, Some("dev"), true),
                ],
            ),
            graph(
                "doorman",
                &[
                    (CORE, None, true),
                    ("anyhow", None, false),
                    ("hyper", None, false),
                    ("tonic", None, false),
                    ("tonic-prost-build", Some("build"), false),
                ],
            ),
            graph("yours-fleet", &[(CORE, None, true), ("tokio", None, false)]),
            graph("yours-wishes", &[(TESTKIT, Some("dev"), true)]),
            graph(PAGES, &[(TESTKIT, Some("dev"), true)]),
            graph(
                "yours-updates",
                &[
                    ("scraper", None, false),
                    ("diffy", None, false),
                    ("futures-util", None, false),
                ],
            ),
            graph(
                "yours-adapter-llm",
                &[
                    ("an-http-client", None, false),
                    ("tokio", None, false),
                    ("tokio-stream", None, false),
                    ("rustix", None, false),
                    ("sha2", None, false),
                    ("serde_json", None, false),
                ],
            ),
            graph(
                "yours-adapter-sqlite",
                &[("rusqlite", None, false), ("tokio", Some("dev"), false)],
            ),
            graph("control", &[(TESTKIT, None, true), ("anyhow", None, false)]),
        ];
        for metadata in cases {
            assert_eq!(violations(&metadata), Vec::<String>::new());
        }
    }

    /// Every Rust file below this folder.
    fn sources(folder: &Path, found: &mut Vec<PathBuf>) {
        for entry in std::fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                sources(&path, found);
            } else if path.extension().is_some_and(|end| end == "rs") {
                found.push(path);
            }
        }
    }

    /// The lines that name one of the two methods that are only for tests, without comments, without the
    /// methods themselves and without the test module at the end of a file.
    fn blind_saves(text: &str) -> Vec<&str> {
        let product = text.split("#[cfg(test)]\nmod tests {").next().unwrap();
        let lines = product.lines().map(str::trim);
        let lines = lines.filter(|line| !line.starts_with("//"));
        let names = ["save_version", "save_update"];
        lines
            .filter(|line| {
                let line = line
                    .replace("fn save_version<", "")
                    .replace("fn save_update<", "");
                names.iter().any(|name| line.contains(name))
            })
            .collect()
    }

    /// `save_version` and `save_update` replace a row without a look at what is there, so an answer that was
    /// written meanwhile is lost. The program uses `replace_version`, `change_version` and `replace_update`.
    #[test]
    fn the_program_never_replaces_a_row_that_it_has_not_read() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut files = Vec::new();
        for folder in ["crates", "apps"] {
            sources(&root.join(folder), &mut files);
        }
        let is_product = |path: &PathBuf| {
            let path = path.strip_prefix(&root).unwrap();
            let is_test = path.iter().any(|part| {
                let part = part.to_str().unwrap();
                part.trim_end_matches(".rs").ends_with("tests")
            });
            let is_src = path.iter().any(|part| part == "src");
            is_src
                && !is_test
                && !path.starts_with("crates/testkit")
                && !path.starts_with("crates/layers")
        };
        files.retain(is_product);
        assert!(files.len() > 100, "only {} files were found", files.len());
        let mut wrong = Vec::new();
        for file in &files {
            let text = std::fs::read_to_string(file).unwrap();
            let lines = blind_saves(&text).into_iter();
            wrong.extend(lines.map(|line| format!("{}: {line}", file.display())));
        }
        let why = "use replace_version, change_version or replace_update: see crates/core/src/ports/ledger.rs";
        assert!(wrong.is_empty(), "{why}\n{}", wrong.join("\n"));
    }

    #[test]
    fn a_blind_save_is_found() {
        let text = "// save_version\nfn save_version<'a>() {}\nledger.save_version(&row);\n\
            .save_update(&next)\n#[cfg(test)]\nmod tests {\nledger.save_version(&row);\n}";
        let found = ["ledger.save_version(&row);", ".save_update(&next)"];
        assert_eq!(blind_saves(text), found);
    }
}
