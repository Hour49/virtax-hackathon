//! The program `past-us`: the comparison of an update, on two recorded steps and with somebody's changes (spec 09,
//! "The page 'Try to get a mistake past us'"). A command goes in, one JSON line comes out.

/// Why there is no answer, in a sentence.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refused(pub String);

/// Carries out one command, such as `["compare", "harmless"]`, on this recording, the text of `recorded.json`.
pub fn answer(_words: &[&str], _recorded: &str) -> Result<String, Refused> {
    Err(Refused("not built yet".into()))
}
