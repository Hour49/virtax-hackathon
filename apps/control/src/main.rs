//! The control program: starts everything and wires it together.
//!
//! `control <profile.json>`. When both listeners are open, it prints one line to standard output:
//! `ready public=<address> data=<address>`. On SIGTERM or Ctrl-C it stops cleanly and exits with 0.
//! A wrong start exits with 1 and says why on standard error.

use std::process::ExitCode;

fn main() -> ExitCode {
    eprintln!("control is not built yet");
    ExitCode::FAILURE
}
