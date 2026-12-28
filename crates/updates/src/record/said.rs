//! What the run hears about a comparison. The place goes to the AI and into the log.

use super::kept::differs;
use super::{FIRST, FROM_THE_CHECK, PAGES_OF_THE_CHECK};
use crate::compare::{CompareInput, Comparison, Fault, Gap, Look, Reason, StepKey, Verdict};
use yours_core::ports::live::StoreError;
use yours_core::ports::updates::{Compared, Itself};
use yours_core::ports::versions::{CheckError, LastFailure, VisitError};
use yours_core::version::{NotSeen, Verdict as Said};

const VERSION: &str = "the whole version";
const NEW_APP: &str = "the whole app";

/// What the run hears. The place in `failure` goes to the AI and into the log.
pub fn compared(input: &CompareInput, comparison: &Comparison) -> Result<Compared, CheckError> {
    let (verdict, why) = match &comparison.overall {
        Verdict::Same => (Said::Passed, None),
        Verdict::NeedsPerson(_) => (Said::LooksDifferent, None),
        Verdict::Failed(reason) => {
            let mut why = place(input, reason, VERSION, words(reason.kind));
            if let Some(part) = &reason.place {
                why += &format!(" ({part})");
            }
            (Said::Failed, Some(why))
        }
        Verdict::Unsure(reason) => match reason.kind {
            // Two rounds have to end in the same words, so they come from us alone.
            Gap::SilentVersion => {
                let why = place(input, reason, VERSION, "no answer in time");
                (Said::Unsure, Some(why))
            }
            Gap::BadRenames => return Err(ours("the list of renames of the release")),
            Gap::BadSelector => return Err(ours("the list of shared parts of the app")),
            // With a place, the run would count it, and it is not known to be the version's fault.
            Gap::CheckUnknown
            | Gap::NothingToCompare
            | Gap::MissingStep
            | Gap::CutOffRun
            | Gap::FullRun
            | Gap::MissingRun
            | Gap::ControlsDiffer
            | Gap::TooMuch
            | Gap::Unreadable
            | Gap::NotShown
            | Gap::NoAnswer => (Said::Unsure, None),
        },
    };
    let failure = why.map(|why| LastFailure::OtherTest { why });
    let is_known = matches!(verdict, Said::Passed | Said::LooksDifferent);
    let unreached = is_known.then(|| comparison.unreached.clone());
    Ok(Compared {
        verdict,
        failure,
        differs: (verdict == Said::LooksDifferent).then(|| differs(input, comparison)),
        not_seen: NotSeen {
            pages: unreached.unwrap_or_default(),
            check_step: is_known.then(|| first_undone(input)).flatten(),
            // Whoever planned the journeys knows which ones were left out.
            ..NotSeen::default()
        },
    })
}

/// The first step of the wish's own check that no world could do. What comes after it can't be done because of it.
fn first_undone(input: &CompareInput) -> Option<String> {
    let runs = [&input.a, &input.a2, &input.a_plus, &input.b, &input.b_plus];
    let nobody_could = |key: &&StepKey| {
        let mut its = runs.iter().map(|run| run.steps.get(*key));
        its.all(|step| step.is_some_and(|step| !step.possible))
    };
    let steps = input.steps.iter();
    let of_the_check = steps.filter(|key| key.journey.as_str() == FROM_THE_CHECK);
    let first = of_the_check
        .filter(nobody_could)
        .min_by_key(|key| key.step)?;
    Some(place_of(input, first))
}

/// What the run hears about the plain new app next to itself. Only what a second time can settle is unknown.
pub fn itself(input: &CompareInput, comparison: &Comparison) -> Result<Itself, CheckError> {
    let differs = |why| Ok(Itself::Differs { why });
    match &comparison.overall {
        Verdict::Same => Ok(Itself::Same),
        Verdict::NeedsPerson(reason) => differs(place(input, reason, NEW_APP, look(reason.kind))),
        Verdict::Failed(reason) => differs(place(input, reason, NEW_APP, words(reason.kind))),
        Verdict::Unsure(reason) => {
            let (is_lasting, what) = match reason.kind {
                Gap::ControlsDiffer => (true, "it does something else the second time"),
                Gap::TooMuch => (true, "the page is too large for our tests"),
                Gap::Unreadable => (true, "the page is not UTF-8"),
                Gap::NotShown => (true, "nobody would see this answer"),
                Gap::NoAnswer | Gap::SilentVersion => (false, "no answer in time"),
                Gap::FullRun => (true, "all pages together are too large for our tests"),
                Gap::MissingStep | Gap::CutOffRun | Gap::MissingRun => (false, "it was cut off"),
                Gap::BadRenames => return Err(ours("the list of renames of the release")),
                Gap::BadSelector => return Err(ours("the list of shared parts of the app")),
                // Neither can be: a release has a check of the owner, and the new app has passed it.
                Gap::CheckUnknown | Gap::NothingToCompare => {
                    return Err(ours("the recording of the new app"));
                }
            };
            let why = place(input, reason, NEW_APP, what);
            if is_lasting {
                differs(why)
            } else {
                Ok(Itself::Unknown { why })
            }
        }
    }
}

fn look(kind: Look) -> &'static str {
    match kind {
        Look::Noise => "it shows something else the second time",
        Look::LooksDifferent => "it looks different the second time",
        Look::ReadInPieces => "it reads a list in smaller pieces the second time",
    }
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
        Fault::Names => "it names a person, maybe only in its source, whom nobody else names here",
        Fault::Reads => "it reads other data",
        Fault::Saves => "it saves something else",
        Fault::Status => "another status",
        Fault::Way => "the step can't be done, or only here",
        Fault::TooMuch => "the page is too large",
        Fault::Unreadable => "the page is not UTF-8",
        Fault::NotShown => "nobody would see this answer",
    }
}

/// Such as "journey check, step 2, on /messages: other content". Without a step it is about the `whole`.
fn place<Kind>(input: &CompareInput, reason: &Reason<Kind>, whole: &str, what: &str) -> String {
    let step = reason.step.as_ref().map(|key| place_of(input, key));
    format!("{}: {what}", step.as_deref().unwrap_or(whole))
}

/// Such as "journey check, step 2, on /messages". It names a page only if it is on our own list, because every
/// other address is a text of a version.
pub(super) fn place_of(input: &CompareInput, key: &StepKey) -> String {
    let runs = [&input.a, &input.a2, &input.a_plus, &input.b, &input.b_plus];
    let mut steps = FIRST
        .iter()
        .filter_map(|number| runs.get(*number)?.steps.get(key));
    let page = steps.find(|step| step.page.is_ok());
    let page = page.and_then(|step| step.address.split('?').next());
    let page = page.filter(|page| input.known_pages.contains(*page));
    let page = page.map_or(String::new(), |page| format!(", on {page}"));
    if key.journey.as_str() == PAGES_OF_THE_CHECK {
        let number = key.step;
        return format!("page {number} of the check as the wish's author sees it{page}");
    }
    format!("journey {}, step {}{page}", key.journey, key.step)
}
