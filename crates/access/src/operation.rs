//! What a version may ask for, and what it gets. `Debug` shows the kind only: the rest is people's
//! data.

use serde_json::Value;
use std::fmt;
use yours_core::formats::class_app_v1::{Read, Write};
use yours_core::ids::{FormId, SaveStep};
use yours_core::ports::live::Saved;

/// A typed data operation. Reading it from HTTP is the job of `apps/control`.
#[derive(Clone, PartialEq)]
pub enum Operation {
    Read(Read),
    Save {
        step: SaveStep,
        /// What the app says in `x-app-form-id`. It has to be the form of the page.
        form: FormId,
        write: Write,
    },
}

#[derive(Clone, PartialEq)]
pub enum Output {
    Read(Value),
    Saved(Saved),
}

impl fmt::Debug for Operation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Read(_) => "Read([hidden])",
            Self::Save { .. } => "Save([hidden])",
        })
    }
}

impl fmt::Debug for Output {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Read(_) => "Read([hidden])",
            Self::Saved(Saved::Now(_)) => "Saved(Now([hidden]))",
            Self::Saved(Saved::Before(_)) => "Saved(Before([hidden]))",
        })
    }
}
