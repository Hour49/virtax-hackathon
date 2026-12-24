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

/// Every crate may use these: they do no input or output of their own.
const EVERYWHERE: [&str; 4] = ["serde", "serde_json", "thiserror", "tracing"];
/// An adapter may use these next to its one library that talks to the outside.
/// `tokio-stream` is the trait that the virtax SDK takes its input as. `postgres-protocol` is a part of
/// `tokio-postgres`, and hashes a password as the server does.
const BESIDE_THE_ONE: [&str; 4] = ["postgres-protocol", "sha2", "tokio", "tokio-stream"];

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
        "yours-checks" => (Ours::Core, Outside::Only(&["scraper", "html5ever"])),
        "yours-updates" => (
            Ours::Core,
            Outside::Only(&["diffy", "scraper", "html5ever"]),
        ),
        "yours-sharing" | TESTKIT => (Ours::Core, Outside::Only(&[])),
        "yours-adapter-llm"
        | "yours-adapter-postgres"
        | "yours-adapter-sqlite"
        | "yours-adapter-virtax" => (Ours::Core, Outside::One),
        "control" | "bench" => (Ours::Everything, Outside::Any),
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
        return match ours {
            Ours::Everything => true,
            Ours::Core => name == CORE || (dev && name == TESTKIT),
            Ours::Nothing => dev && name == TESTKIT,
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

    #[test]
    fn checks_may_use_html5ever() {
        assert_eq!(
            violations(&graph("yours-checks", &[("html5ever", None, false)])),
            Vec::<String>::new()
        );
    }

    #[test]
    fn updates_may_use_html5ever() {
        assert_eq!(
            violations(&graph("yours-updates", &[("html5ever", None, false)])),
            Vec::<String>::new()
        );
    }

    #[test]
    fn wishes_still_may_not_use_html5ever() {
        assert_forbidden(false, &[("yours-wishes", "html5ever", None)]);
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
            graph(
                "yours-adapter-llm",
                &[
                    ("an-http-client", None, false),
                    ("tokio", None, false),
                    ("tokio-stream", None, false),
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
}
