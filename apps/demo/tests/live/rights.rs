//! What a version can take of this computer: its own memory and not the disk behind that, and two of the many rights of root. A
//! program in it finds that out, because Docker only repeats what it was told.

use crate::{LABEL, Program, both_kinds, docker, hostile, labelled};
use std::process::Command;

/// Takes one MiB after the other and says each time how many it has. It stops at 600, also if nobody stops it, and that is more than a
/// version may have.
const TAKES_MEMORY: &str = r#"
    for ($all = []; count($all) < 600;) {
        $all[] = str_repeat('x', 1 << 20);
        echo count($all), "\n";
    }
"#;

/// In bytes.
fn takes_memory(container: &str) -> u64 {
    let php = ["php", "-n", "-d", "memory_limit=-1", "-r", TAKES_MEMORY];
    let mut takes = Command::new("docker");
    // Linux ends it when it wants too much.
    let said = takes.args(["exec", container]).args(php).output().unwrap();
    let said = String::from_utf8(said.stdout).unwrap();
    let most: u64 = said.lines().last().unwrap().parse().unwrap();
    most << 20
}

/// Its limits, as Docker knows them: memory, and memory with what may lie on the disk.
fn limits(container: &str) -> (u64, i64) {
    let both = "{{.HostConfig.Memory}} {{.HostConfig.MemorySwap}}";
    let both = docker(&["inspect", "-f", both, container]);
    let (memory, with_disk) = both.split_once(' ').unwrap();
    (memory.parse().unwrap(), with_disk.parse().unwrap())
}

/// A computer lays memory that doesn't fit on its disk (swap), and then everybody waits. So a version that wants more than it may
/// have gets nothing, and its program is ended.
#[test]
#[ignore = "needs Docker: demo/test"]
fn a_version_that_wants_more_memory_gets_none_on_the_disk() {
    let program = Program::start();
    let (versions, relays) = both_kinds(&program.label());
    assert_eq!((versions.len(), relays.len()), (4, 4));
    let hostile = hostile(&versions);
    let (took, (may_have, _)) = (takes_memory(hostile), limits(hostile));
    assert!(took < may_have, "it has {took} bytes of {may_have}");
    // A computer without swap would hide a mistake from that look, and the relays have the same rule.
    for id in versions.iter().chain(&relays) {
        let (memory, with_disk) = limits(id);
        assert_eq!(u64::try_from(with_disk), Ok(memory), "with the disk");
    }
    assert_eq!(program.ends_with("-INT"), Some(0));
    assert_eq!(labelled(LABEL), Vec::<String>::new());
}

/// Two bits of the kernel's list. Apache needs them, because it begins as root and goes on as the app's user.
const SETGID: u64 = 1 << 6;
const SETUID: u64 = 1 << 7;

/// The most that any program in this container can ever have.
fn rights(container: &str) -> u64 {
    let first = docker(&["exec", container, "cat", "/proc/1/status"]);
    let mut lines = first.lines();
    let rights = lines.find_map(|line| line.strip_prefix("CapBnd:\t"));
    u64::from_str_radix(rights.unwrap(), 16).unwrap()
}

/// Whoever finds a way to be root in a version can go on as somebody else in there, and nothing more. In a relay not even that.
#[test]
#[ignore = "needs Docker: demo/test"]
fn root_in_a_version_has_two_rights_and_in_a_relay_none() {
    let program = Program::start();
    let (versions, relays) = both_kinds(&program.label());
    assert_eq!((versions.len(), relays.len()), (4, 4));
    for id in &versions {
        let rights = rights(id);
        assert_eq!(rights, SETGID | SETUID, "a version has {rights:#x}");
    }
    for id in &relays {
        let rights = rights(id);
        assert_eq!(rights, 0, "a relay has {rights:#x}");
    }
    assert_eq!(program.ends_with("-INT"), Some(0));
    assert_eq!(labelled(LABEL), Vec::<String>::new());
}
