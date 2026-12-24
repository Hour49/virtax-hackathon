//! The program `end-it`: an update that ends at any place, and what became of everybody (spec 09, "The page
//! 'End our server'"). A command goes in, JSON lines come out.

use crate::stage::{Program, Stage};

/// The words are no command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Usage;

/// Carries out one command, such as `["at", "7", "off"]`, and says each line as soon as it is known.
pub fn answer(words: &[&str], say: &mut dyn FnMut(String)) -> Result<(), Usage> {
    let _ = (words, say);
    panic!("not built yet");
}

/// The checks of the crash tests, after the repair. It panics if one of them fails.
pub fn check(stage: &Stage, program: &Program) {
    let _ = (stage, program);
}
