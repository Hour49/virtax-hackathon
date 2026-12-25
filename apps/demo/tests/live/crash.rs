//! A program that crashes in a container leaves no dump on the disk of this computer.

use crate::{LABEL, Program, both_kinds, docker, labelled};

/// A program ends itself as a crash does. Whoever has started it hears from Linux whether there is a dump of it. A computer
/// without a crash handler makes none anyway, so this also says which limits the programs here have.
const CRASHES: &str = r#"
    fork or kill "ABRT", $$;
    wait;
    open my $all, "<", "/proc/self/limits";
    my ($line) = grep /core file/, <$all>;
    my ($soft, $hard) = $line =~ /(\w+)\s+(\w+)\s+bytes/;
    printf "signal %d, dump %s, limits %s %s", $? & 127, $? & 128 ? "yes" : "no", $soft, $hard;
"#;

#[test]
#[ignore = "needs Docker: demo/test"]
fn a_crash_leaves_no_dump_on_this_computer() {
    let program = Program::start();
    let (versions, relays) = both_kinds(&program.label());
    assert_eq!((versions.len(), relays.len()), (4, 4));
    let crash = |id: &str, user: &str| docker(&["exec", "--user", user, id, "perl", "-e", CRASHES]);
    let versions = versions.iter().map(|id| crash(id, "33"));
    let relays = relays.iter().map(|id| crash(id, "65534"));
    for ended in versions.chain(relays) {
        assert_eq!(ended, "signal 6, dump no, limits 1 1");
    }
    assert_eq!(program.ends_with("-INT"), Some(0));
    assert_eq!(labelled(LABEL), Vec::<String>::new());
}
