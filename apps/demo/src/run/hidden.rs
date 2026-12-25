//! A computer that doesn't say whether a run is over. A folder stands in for its `/proc`.

use super::Run;
use std::fs::{create_dir, remove_dir_all, remove_file, write};
use std::path::PathBuf;

/// It goes again at the end, also when the test fails.
struct Proc(PathBuf);

impl Drop for Proc {
    fn drop(&mut self) {
        let _ = remove_dir_all(&self.0);
    }
}

/// The next start removes the containers of a run that is over. So whoever took "I can't find out" for "over" would take them away
/// from a demo that somebody is using.
#[test]
fn a_run_that_nobody_can_look_at_is_not_over() {
    let name = format!("yours-demo-{}-proc", std::process::id());
    let proc = Proc(std::env::temp_dir().join(name));
    let (first, its) = (proc.0.join("1"), proc.0.join("47"));
    let run = Run {
        process: 47,
        started: 11,
    };
    create_dir(&proc.0).unwrap();
    let is_over = || run.is_over_in(&proc.0);
    assert!(!is_over(), "it hides the processes of others");
    // Now it hides nobody. Without this, "not over" could be a look that is broken.
    create_dir(first).unwrap();
    assert!(is_over(), "its process is gone");
    create_dir(&its).unwrap();
    write(its.join("stat"), "47 (demo) says something new").unwrap();
    assert!(!is_over(), "nobody understands what it says");
    remove_file(its.join("stat")).unwrap();
    create_dir(its.join("stat")).unwrap();
    assert!(!is_over(), "it can't be read");
}
