//! What the owner's checks of the live release say about a wish (spec 04). It is a warning and never a no.

use serde::{Deserialize, Serialize};
use yours_core::access::Role;
use yours_core::formats::Label;
use yours_core::text::Text;

/// Would this version come along, if the next update were today? Don't log it: a check can quote what stands on a page.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OwnerChecks {
    /// We don't know. Also for a wish from before these checks ran.
    #[default]
    NotTried,
    /// All of them. That is no promise: the next release brings its own.
    Passed,
    /// The first one that fails with the wish, and doesn't without any.
    Fails {
        /// Of the test person in the scene that fails.
        role: Role,
        misses: Misses,
    },
}

/// What the first step that failed was looking for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Misses {
    /// `expect_text`
    Text(Text<4096>),
    /// `expect_absent`: it is there.
    NotAbsent(Text<4096>),
    /// `follow`, by its text.
    Link(Label),
    /// `submit`, by its label or its heading.
    Form(Label),
    /// Every other step.
    Else,
}

#[cfg(test)]
mod tests {
    use super::super::blocks::Missed;
    use super::OwnerChecks;
    use serde_json::json;

    /// A wish that was ready before this version of the program can still be tried.
    #[test]
    fn an_older_row_says_that_nobody_tried_them() {
        let row = json!({ "not_noticed": [], "not_looked_at": [] });
        let missed: Missed = serde_json::from_value(row).unwrap();
        assert_eq!(missed.owner_checks, OwnerChecks::NotTried);
    }
}
