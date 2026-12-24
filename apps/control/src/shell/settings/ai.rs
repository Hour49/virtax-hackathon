//! Which AI makes the wishes, and what it may cost (spec 04, "Settings of `control`").

use super::{SettingsError, key, not_only_here, number, word, wrong};
use serde_json::{Map, Value};
use std::ffi::OsString;
use std::path::PathBuf;
use yours_core::secret::Secret;

/// The key of Anthropic's API, only for `"ai": "key"`.
pub const AI_KEY: &str = "CONTROL_AI_KEY";
/// The e-mail address of the account that `claude` is signed in with, only for `"ai": "claude"`.
pub const CLAUDE_ADDRESS: &str = "CONTROL_CLAUDE_ADDRESS";

/// For every way to an AI.
pub(super) const ALL: &[&str] = &[
    "ai_model",
    "ai_max_answer_tokens",
    "ai_at_once",
    "ai_input_price",
    "ai_output_price",
    "ai_cap",
    "ai_folder",
];
/// Only for `claude`.
pub(super) const OF_CLAUDE: &[&str] = &["claude_program", "claude_scratch", "claude_config"];

#[derive(Debug, Clone)]
pub struct AiSettings {
    pub way: Way,
    pub model: String,
    pub max_answer_tokens: u32,
    /// So many wishes are worked on at the same time.
    pub at_once: u32,
    /// Prices and the cap are in micro-dollars, and the prices are for a million tokens.
    pub input_price: u32,
    pub output_price: u32,
    pub cap: u32,
    /// The ledger of what is spent, and the kept answers.
    pub folder: PathBuf,
}

#[derive(Debug, Clone)]
pub enum Way {
    Key(Secret<String>),
    /// The Claude Code command of this computer, with its normal sign-in.
    Claude {
        program: PathBuf,
        scratch: PathBuf,
        config: PathBuf,
        address: Secret<String>,
    },
}

/// What the field `ai` says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Choice {
    Off,
    Claude,
    Key,
}

impl Choice {
    pub(super) fn read(fields: &Map<String, Value>) -> Result<Self, SettingsError> {
        match word(fields, "ai")? {
            "off" => Ok(Self::Off),
            "claude" => Ok(Self::Claude),
            "key" => Ok(Self::Key),
            _ => Err(wrong("ai")),
        }
    }

    pub(super) fn has(self, field: &str) -> bool {
        match self {
            Self::Off => false,
            Self::Key => ALL.contains(&field),
            Self::Claude => ALL.contains(&field) || OF_CLAUDE.contains(&field),
        }
    }
}

/// `only_here`: no other computer reaches us.
pub(super) fn read(
    fields: &Map<String, Value>,
    environment: &dyn Fn(&str) -> Option<OsString>,
    only_here: bool,
) -> Result<Option<AiSettings>, SettingsError> {
    let way = match Choice::read(fields)? {
        Choice::Off => return Ok(None),
        Choice::Key => Way::Key(key(environment, AI_KEY, 1)?),
        // A personal sign-in is for the wishes of its owner, never for those of visitors.
        Choice::Claude if !only_here => return Err(not_only_here("ai")),
        Choice::Claude => Way::Claude {
            program: whole_path(fields, "claude_program")?,
            scratch: whole_path(fields, "claude_scratch")?,
            config: whole_path(fields, "claude_config")?,
            address: key(environment, CLAUDE_ADDRESS, 1)?,
        },
    };
    Ok(Some(AiSettings {
        way,
        model: word(fields, "ai_model")?.to_owned(),
        max_answer_tokens: not_zero(fields, "ai_max_answer_tokens")?,
        at_once: not_zero(fields, "ai_at_once")?,
        input_price: not_zero(fields, "ai_input_price")?,
        output_price: not_zero(fields, "ai_output_price")?,
        cap: not_zero(fields, "ai_cap")?,
        folder: word(fields, "ai_folder")?.into(),
    }))
}

fn not_zero(fields: &Map<String, Value>, field: &str) -> Result<u32, SettingsError> {
    match number(fields, field)? {
        0 => Err(wrong(field)),
        number => Ok(number),
    }
}

/// `claude` runs in another folder than we do.
fn whole_path(fields: &Map<String, Value>, field: &str) -> Result<PathBuf, SettingsError> {
    let path = PathBuf::from(word(fields, field)?);
    if path.is_absolute() {
        Ok(path)
    } else {
        Err(wrong(field))
    }
}
