//! The program itself, as far as it needs no Docker.
#![allow(clippy::unwrap_used)]

use std::process::{Command, Output};

/// No test here reaches a real Docker, also when one runs on this computer.
fn demo(words: &[&str]) -> Output {
    let mut demo = Command::new(env!("CARGO_BIN_EXE_demo"));
    let demo = demo.args(words);
    let demo = demo.env("DOCKER_HOST", "unix:///nowhere/docker.sock");
    demo.env_remove("DOCKER_CONTEXT").output().unwrap()
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8(bytes.to_vec()).unwrap()
}

#[test]
fn virtax_is_not_built_and_it_says_so() {
    let ended = demo(&["--virtax"]);
    assert_eq!(ended.status.code(), Some(2));
    let error = text(&ended.stderr);
    assert!(error.contains("--virtax is not built yet"), "{error}");
    assert_eq!(text(&ended.stdout), "");
}

#[test]
fn a_word_that_it_does_not_know_starts_nothing() {
    for words in [
        &["--chekc"][..],
        &["--port"],
        &["--port", "eighty"],
        &["--port", "70000"],
        &["--port", "0"],
        &["--check", "--check"],
    ] {
        let ended = demo(words);
        assert_eq!(ended.status.code(), Some(2), "{words:?}");
        let error = text(&ended.stderr);
        assert!(
            error.contains("demo/start [--check] [--port <number>]"),
            "{error}"
        );
        assert_eq!(text(&ended.stdout), "", "{words:?}");
    }
}

/// The real command of this computer, with an address where nobody is.
#[test]
fn without_docker_it_says_what_is_wrong_and_what_to_do() {
    let ended = demo(&["--check", "--port", "18089"]);
    assert_eq!(ended.status.code(), Some(1));
    let error = text(&ended.stderr);
    assert!(error.contains("Docker does not answer"), "{error}");
    assert!(error.contains("Install or start Docker"), "{error}");
    assert!(!text(&ended.stdout).contains("  ok  "));
}
