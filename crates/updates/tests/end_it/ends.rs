//! The program `end-it`: an update that ends at any place, and what became of everybody (spec 09, "The page
//! 'End our server'"). A command goes in, JSON lines come out.

use crate::stage::{Program, Stage};

/// The words are no command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Usage;

/// Looks at everything once the update has ended at this place and the repair is done. It panics if something is wrong.
pub type Look<'a> = &'a dyn Fn(usize, &Stage, &Program);

/// Carries out one command, such as `["at", "7", "off"]`, and says each line as soon as it is known. After every end
/// comes `look`, before the line for that place.
pub fn answer(words: &[&str], look: Look<'_>, say: &mut dyn FnMut(String)) -> Result<(), Usage> {
    let _ = (words, look, say);
    panic!("not built yet");
}

/// The checks of the crash tests, after the repair. It panics if one of them fails.
pub fn check(stage: &Stage, program: &Program) {
    let _ = (stage, program);
}
