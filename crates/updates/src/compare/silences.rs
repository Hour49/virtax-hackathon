//! An error page that can be our own silence. The app says 502 when our doorman gave up, and also when its code
//! breaks, and nobody can tell the two apart (spec 05, "An error page can be our own silence").

use super::step::as_before;
use super::types::{CompareInput, Fault, NoPage, Run, StepKey};
use crate::crawl::can_be_our_silence;

/// The input with each such page as a step without an answer, so that all rules for those hold. `None`: there is
/// none, as nearly always.
pub(super) fn named(input: &CompareInput) -> Option<CompareInput> {
    let mut named = None;
    for key in &input.steps {
        let silent = silent_worlds(input, key);
        if silent.contains(&true) {
            let input = named.get_or_insert_with(|| input.clone());
            for (run, _) in worlds(input).into_iter().zip(silent).filter(|(_, is)| *is) {
                if let Some(step) = run.steps.get_mut(key) {
                    step.page = Err(NoPage::NoAnswer);
                    step.styles.clear();
                }
            }
        }
    }
    named
}

fn worlds(input: &mut CompareInput) -> [&mut Run; 5] {
    [
        &mut input.a,
        &mut input.a2,
        &mut input.a_plus,
        &mut input.b,
        &mut input.b_plus,
    ]
}

/// Nothing is one if every status is as it should be, or if the old app has such an error here too. Only the version
/// can still be silent then.
fn silent_worlds(input: &CompareInput, key: &StepKey) -> [bool; 5] {
    let runs = [&input.a, &input.a2, &input.a_plus, &input.b, &input.b_plus];
    let status = runs.map(|run| Some(run.steps.get(key)?.page.as_ref().ok()?.status));
    if as_before(status, Fault::Status).is_none() {
        return [false; 5];
    }
    let [a, a2, a_plus, b, b_plus] = status.map(|status| status.is_some_and(can_be_our_silence));
    let is_the_app = a && a2;
    let [a, a2, a_plus, b] = [a, a2, a_plus, b].map(|is_error| is_error && !is_the_app);
    [a, a2, a_plus, b, b_plus]
}
