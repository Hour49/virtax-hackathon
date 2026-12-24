//! The Claude Code command on this computer, as a pure function: text in, text out. The rules are in
//! docs/specs/04-wish-builder.md, "The way through `claude -p`".

use crate::anthropic::Got;
use std::path::PathBuf;
use yours_core::secret::Secret;

/// Runs one process for each request, in an empty folder and with nothing of ours in its environment.
#[derive(Debug)]
pub struct Claude {
    /// The whole path. Nobody looks at it before the first question, so a missing program stops nothing else.
    pub program: PathBuf,
    /// From `claude setup-token`. Never the sign-in in the home folder: with that one, Claude Code writes
    /// the e-mail address of the account into each question.
    pub token: Secret<String>,
    /// Each run gets a folder `ask-<number>` in here and loses it at its end. What a crash left is removed at
    /// the start. The AI is told this path, so it must not say anything about us. Only for one client.
    pub scratch: PathBuf,
}

impl Claude {
    #[expect(clippy::unused_async, reason = "vx-map builds it")]
    pub(crate) async fn ask(&self) -> Got {
        Got::Refused("`claude` can't be asked yet: this way isn't built".to_owned())
    }
}
