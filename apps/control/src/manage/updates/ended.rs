//! On the owner's page, while no update is going on: the wishes that ended because the owner has to look at them, and
//! why. Never the words of a wish or whose it is, and never the `why` beside the reason.

use crate::frame::escape;
use crate::manage::wishes::work::kind_of;
use yours_core::ids::VersionId;
use yours_core::ports::ledger::Ledger;
use yours_core::version::WishState;
use yours_wishes::accept::{self, Problem};
use yours_wishes::build::{self, End, Look, No, NotYet};
use yours_wishes::owner::ForOwner;

/// How many of them are on the page. (starting value)
const MOST: usize = 5;
/// So many of those that were not built it looks at, because each costs up to three questions to the ledger. (guess)
const LOOKS_AT: usize = 50;

/// Nothing if there is none.
pub(super) async fn list(ledger: &dyn Ledger) -> String {
    let rows = match ledger.versions().await {
        Ok(rows) => rows,
        Err(error) => {
            let kind = NotYet::from(error).kind();
            tracing::warn!(kind, "nobody can read now which wishes need the owner");
            return section(
                "<p>We can't read now if there are any. Please look again in a moment.</p>",
            );
        }
    };
    let not_built = rows.iter().rev();
    let not_built = not_built.filter(|row| row.state == WishState::NotBuilt);
    let not_built = not_built.take(LOOKS_AT);
    let mut lines = vec![];
    for row in not_built {
        let says = match why(ledger, &row.id).await {
            Ok(None) => continue,
            Ok(Some(reason)) => reason.says(),
            Err(kind) => {
                tracing::warn!(wish = %row.id, kind, "nobody can read now why this wish has ended");
                "We can't read now why this wish has ended."
            }
        };
        let wish = escape(row.id.as_str());
        lines.push(format!("<li><p>{says}<br><code>{wish}</code></p></li>"));
        if lines.len() == MOST {
            break;
        }
    }
    if lines.is_empty() {
        return String::new();
    }
    section(&format!(
        "<p>Whoever made one of these wishes has read that you have to look at it. The newest is on top, and there \
         are at most {MOST} here. If the log has a line about one, it is with the same ID.</p><ul>{}</ul>",
        lines.concat()
    ))
}

fn section(text: &str) -> String {
    format!("<h2>Wishes that we couldn't finish</h2>{text}")
}

/// `None`: this one is not for the owner. The error is a kind, for the log.
async fn why(ledger: &dyn Ledger, wish: &VersionId) -> Result<Option<ForOwner>, &'static str> {
    match build::look(ledger, wish).await {
        Ok(Look::Ended(End::No(No::Owner { reason, .. }))) => Ok(Some(reason)),
        Ok(Look::Ended(End::Checked(_))) => match accept::ended(ledger, wish).await {
            Ok(Err(Problem::Owner { reason, .. })) => Ok(Some(reason)),
            Ok(_) => Ok(None),
            Err(problem) => Err(kind_of(&problem)),
        },
        // An update makes versions, too, and nobody built those here.
        Ok(Look::Ended(End::No(_)) | Look::Working { .. }) | Err(NotYet::NoSuchWish) => Ok(None),
        Err(not_yet) => Err(not_yet.kind()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use yours_testkit::ledger::{FakeLedger, LedgerCall, LedgerFault};
    use yours_testkit::run;

    /// "None" and "we don't know" are two answers.
    #[test]
    fn a_list_that_cannot_be_read_is_not_an_empty_one() {
        let ledger = FakeLedger::default();
        assert_eq!(run(list(&ledger)), "");
        ledger.faults.next(LedgerCall::Read, LedgerFault::Fails);
        assert!(run(list(&ledger)).contains("We can't read now if there are any."));
    }
}
