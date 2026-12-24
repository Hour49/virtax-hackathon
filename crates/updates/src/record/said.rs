//! What the run hears about a comparison. The place goes to the AI and into the log.

use super::FIRST;
use crate::compare::{CompareInput, Comparison, Fault, Gap, Reason, Verdict};
use yours_core::ports::live::StoreError;
use yours_core::ports::updates::{Compared, Itself};
use yours_core::ports::versions::{CheckError, LastFailure, VisitError};
use yours_core::version::Verdict as Said;

/// What the run hears. The place in `failure` goes to the AI and into the log.
pub fn compared(input: &CompareInput, comparison: &Comparison) -> Result<Compared, CheckError> {
    let (verdict, why) = match &comparison.overall {
        Verdict::Same => (Said::Passed, None),
        Verdict::NeedsPerson(_) => (Said::LooksDifferent, None),
        Verdict::Failed(reason) => {
            let mut why = place(input, reason, words(reason.kind));
            if let Some(part) = &reason.place {
                why += &format!(" ({part})");
            }
            (Said::Failed, Some(why))
        }
        Verdict::Unsure(reason) => match reason.kind {
            // Two rounds have to end in the same words, so they come from us alone.
            Gap::SilentVersion => {
                let why = place(input, reason, "no answer in time");
                (Said::Unsure, Some(why))
            }
            Gap::BadRenames => return Err(ours("the list of renames of the release")),
            Gap::BadSelector => return Err(ours("the list of shared parts of the app")),
            // With a place, the run would count it, and it is not known to be the version's fault.
            Gap::CheckUnknown
            | Gap::NothingToCompare
            | Gap::MissingStep
            | Gap::CutOffRun
            | Gap::MissingRun
            | Gap::ControlsDiffer
            | Gap::TooMuch
            | Gap::Unreadable
            | Gap::NotShown
            | Gap::NoAnswer => (Said::Unsure, None),
        },
    };
    let failure = why.map(|why| LastFailure::OtherTest { why });
    Ok(Compared { verdict, failure })
}

/// What the run hears about the plain new app next to itself. Only what a second time can settle is unknown.
pub fn itself(_: &CompareInput, _: &Comparison) -> Result<Itself, CheckError> {
    let why = "not built yet".to_owned();
    Ok(Itself::Unknown { why })
}

/// Testing again would not help, and no version is at fault.
fn ours(what: &str) -> CheckError {
    let why = format!("{what} cannot be used");
    VisitError::Store(StoreError::Damaged { why }).into()
}

fn words(fault: Fault) -> &'static str {
    match fault {
        Fault::CheckFailed => "its own check failed",
        Fault::Headers => "other headers",
        Fault::Styles => "another style file",
        Fault::Content => "other content",
        Fault::Reads => "it reads other data",
        Fault::Saves => "it saves something else",
        Fault::Status => "another status",
        Fault::Way => "the step can't be done, or only here",
        Fault::TooMuch => "the page is too large",
        Fault::Unreadable => "the page is not UTF-8",
        Fault::NotShown => "nobody would see this answer",
    }
}

/// Such as "journey check, step 2, on /messages: other content". It names a page only if it is on our own
/// list, because every other address is a text of a version.
fn place<Kind>(input: &CompareInput, reason: &Reason<Kind>, what: &str) -> String {
    let Some(key) = &reason.step else {
        return format!("the whole version: {what}");
    };
    let runs = [&input.a, &input.a2, &input.a_plus, &input.b, &input.b_plus];
    let mut steps = FIRST
        .iter()
        .filter_map(|number| runs.get(*number)?.steps.get(key));
    let page = steps.find(|step| step.page.is_ok());
    let page = page.and_then(|step| step.address.split('?').next());
    let page = page.filter(|page| input.known_pages.contains(*page));
    let page = page.map_or(String::new(), |page| format!(", on {page}"));
    format!("journey {}, step {}{page}: {what}", key.journey, key.step)
}
