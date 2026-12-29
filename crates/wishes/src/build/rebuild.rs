//! The port `Rebuild`: a wish that was built before, for the files as they are now.

use super::app::{as_text, read, read_change};
use super::question::AboutCode;
use super::{Builder, NotUsable};
use serde_json::json;
use yours_core::Answer;
use yours_core::files::{NoWay, files_of, made_of};
use yours_core::formats::change::{Block, Change};
use yours_core::ports::fleet::FleetError;
use yours_core::ports::model::{ModelError, Question};
use yours_core::ports::versions::{LastFailure, Rebuild, RebuildError, RebuildOrder, Rebuilt};
use yours_core::version::MadeBy;

impl Rebuild for Builder {
    fn rebuild<'a>(&'a self, order: &'a RebuildOrder) -> Answer<'a, Rebuilt, RebuildError> {
        Box::pin(async move {
            let ports = &self.tools.ports;
            let ledger = &*ports.ledger;
            let old = ledger.version(&order.version).await;
            let old = old.map_err(FleetError::from)?.ok_or(FleetError::NotBuilt)?;
            let made_of = made_of(ledger, &order.new_parent, &order.release).await;
            let made_of = made_of.map_err(|error| match error {
                NoWay::NotBuilt(_) | NoWay::NoBase(_) => FleetError::NotBuilt,
                NoWay::Ledger(error) => error.into(),
            })?;
            let lease = ports.fleet.workspace(&made_of.main).await?;
            let main = read(ports, lease).await.map_err(FleetError::from)?;
            let files = files_of(main, &made_of.builds).map_err(|_| {
                let why = "The files of the version that this one is built on can't be made again.";
                NotUsable(why.to_owned())
            })?;
            let files = as_text(files)?;
            let app = self.tools.in_release(&order.release).await;
            // Nobody was asked, so it is no try.
            let app = app.map_err(|error| ModelError::Unavailable {
                why: format!("{} can't be read: {error}", order.release),
            })?;
            let about = AboutCode {
                files: &files,
                told: &app.told,
                names: &order.names,
                family: &old.family,
                role: None,
                words: &order.words,
                earlier: Some(as_reply(&order.old_change)),
                happened: order.last_failure.as_ref().map(what_happened),
            };
            let question = about.question(&self.settings, order.try_number);
            let reply = ports.model.ask(&question).await?;
            let (change, _) = read_change(&reply.text, &files)?;
            Ok(Rebuilt {
                change,
                made_by: made_by(&question),
            })
        })
    }
}

impl From<NotUsable> for RebuildError {
    fn from(NotUsable(why): NotUsable) -> Self {
        Self::NotUsable { why }
    }
}

fn what_happened(failure: &LastFailure) -> String {
    match failure {
        LastFailure::CheckFailed(failure) => json!(failure).to_string(),
        LastFailure::NotUsable { why } | LastFailure::OtherTest { why } => why.clone(),
    }
}

pub(super) fn made_by(question: &Question) -> MadeBy {
    MadeBy {
        model: question.model.clone(),
        prompt_version: format!("{}-{}", question.prompt, question.prompt_version),
    }
}

/// A change as the AI writes it: the way back from `parse`.
pub(super) fn as_reply(change: &Change) -> String {
    let blocks = change.as_slice().iter().map(|block| match block {
        Block::Edit {
            file,
            find,
            replace,
        } => {
            let (find, replace) = (escaped(find.as_str()), escaped(replace));
            format!("FILE {file}\nSEARCH\n{find}REPLACE\n{replace}END\n")
        }
        Block::New { file, content } => {
            format!("NEW {file}\nCONTENT\n{}END\n", escaped(content))
        }
    });
    format!("CHANGE 1\n{}DONE\n", blocks.collect::<String>())
}

/// Lines of code with a `\` before each one that `parse` would read as something else.
fn escaped(code: &str) -> String {
    let lines = code.split_terminator('\n').map(|line| {
        let word = line.trim_start_matches('\\');
        let is_keyword = matches!(
            word,
            "CHANGE 1" | "SEARCH" | "REPLACE" | "CONTENT" | "END" | "DONE"
        ) || word.starts_with("FILE ")
            || word.starts_with("NEW ");
        let escape = if is_keyword || line.starts_with(r"\\") {
            r"\"
        } else {
            ""
        };
        format!("{escape}{line}\n")
    });
    lines.collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::change::parse;

    /// `parse` takes one `\` away from each of the last three.
    #[test]
    fn only_a_line_that_would_be_misread_gets_a_backslash() {
        let code = "\\App\\run();\n\\\n\\\\\n\\\\App\n\\END\n";
        let escaped = "\\App\\run();\n\\\n\\\\\\\n\\\\\\App\n\\\\END\n";
        let reply = format!("CHANGE 1\nNEW pages/a.php\nCONTENT\n{escaped}END\nDONE\n");
        let change = parse(&reply).unwrap();
        let [Block::New { content, .. }] = change.as_slice() else {
            panic!("{change:?}")
        };
        assert_eq!(content, code);
        assert_eq!(as_reply(&change), reply);
    }
}
