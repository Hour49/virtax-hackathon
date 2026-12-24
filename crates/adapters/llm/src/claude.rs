//! The Claude Code command on this computer, as a pure function: text in, text out. The rules are in
//! docs/specs/04-wish-builder.md, "The way through `claude -p`".

mod ends;
#[cfg(target_os = "linux")]
mod run;
/// Without process groups we couldn't end what we start.
#[cfg(not(target_os = "linux"))]
#[path = "claude/no_run.rs"]
mod run;

use crate::anthropic::{self, Got, shown};
use crate::{LogLine, OpenError, Price};
use std::path::{Path, PathBuf};
use tokio::process::Command;
use yours_core::ports::model::Question;
use yours_core::secret::Secret;

/// The first word in the name of a kept answer. The number goes up when the words or the environment change.
pub(crate) const WAY: &str = "claude-p 1";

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
    /// Looks at the settings and touches nothing.
    pub(crate) fn check(&self) -> Result<(), OpenError> {
        if !self.program.is_absolute() {
            let path = self.program.clone();
            return Err(OpenError::Program { path });
        }
        anthropic::check_key(&self.token)
    }

    /// Removes what a crash left. Only whoever has the ledger may do this: another client could still be
    /// running in these folders.
    pub(crate) fn open(mut self) -> Result<Self, OpenError> {
        self.scratch = run::open(&self.scratch)?;
        Ok(self)
    }

    /// One run.
    pub(crate) async fn ask(
        &self,
        question: &Question,
        body: &str,
        price: Price,
        line: &mut LogLine<'_>,
    ) -> Got {
        let folder = match run::Folder::new(&self.scratch, &question.instructions) {
            Ok(folder) => folder,
            Err(error) => {
                let why = format!("a run of `claude` gets no folder: {error}");
                return Got::Refused(why);
            }
        };
        let budget = anthropic::most(question, body, price);
        let command = self.command(question, budget, folder.path());
        match run::run(command, folder, question.input.as_bytes()).await {
            Ok(ended) => ends::judge(ended, &question.model, line, |words| {
                shown(words, &self.token)
            }),
            Err(error) => {
                let program = self.program.display();
                Got::Refused(format!("`claude` can't be started: {program}: {error}"))
            }
        }
    }

    /// Each word and each variable is a protection or a promise. The spec says what happens without it.
    fn command(&self, question: &Question, budget: u64, folder: &Path) -> Command {
        let mut command = Command::new(&self.program);
        command
            .args(["-p", "--output-format", "json"])
            .args(["--restricted", "--safe-mode", "--tools", ""])
            .args(["--strict-mcp-config", "--disable-slash-commands"])
            .args(["--no-session-persistence", "--effort", "high"])
            .args(["--model", &question.model])
            .args(["--max-budget-usd", &dollars(budget)])
            .arg("--system-prompt-file")
            .arg(folder.join(run::INSTRUCTIONS))
            .current_dir(folder.join(run::WORK))
            .env_clear()
            .env("PATH", "/usr/bin:/bin")
            .env("HOME", folder.join(run::HOME))
            .env("CLAUDE_CONFIG_DIR", folder.join(run::HOME))
            .env("TMPDIR", folder.join(run::TEMPORARY))
            .env("CLAUDE_CODE_OAUTH_TOKEN", self.token.expose())
            .env(
                "CLAUDE_CODE_MAX_OUTPUT_TOKENS",
                question.max_answer_tokens.to_string(),
            )
            .env("CLAUDE_CODE_MAX_RETRIES", "0")
            .env("CLAUDE_CODE_DISABLE_NONSTREAMING_FALLBACK", "1")
            .env("CLAUDE_CODE_DISABLE_REFUSAL_FALLBACK", "1")
            .env("CLAUDE_CODE_DISABLE_MODEL_ACCESS_FALLBACK", "1")
            .env("DISABLE_PROMPT_CACHING", "1")
            .env("CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC", "1");
        command
    }
}

/// The most that one question can cost. Claude Code looks at its budget only after a request, so it can ask
/// a second time, with the first answer in the input.
pub(crate) fn most(question: &Question, body: &str, price: Price) -> u64 {
    let one = anthropic::most(question, body, price);
    let again = price.usage(question.max_answer_tokens.into(), 0);
    let both = one.saturating_mul(2);
    both.saturating_add(again.cost_micro_dollars)
}

fn dollars(micro: u64) -> String {
    format!("{}.{:06}", micro / 1_000_000, micro % 1_000_000)
}
