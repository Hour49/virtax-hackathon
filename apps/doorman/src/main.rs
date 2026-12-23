//! The virtax host service. Its only job is to say which VM is calling.

use std::process::ExitCode;

fn main() -> ExitCode {
    eprintln!("doorman is not built yet");
    ExitCode::FAILURE
}
