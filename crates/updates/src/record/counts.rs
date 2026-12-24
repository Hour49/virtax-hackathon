//! What each world did in the step that a comparison refused. The worlds are thrown away right after it, and the reason
//! that the AI and the log get says only that something was saved, and not how often in which world.

use super::said::place_of;
use crate::compare::{CompareInput, Comparison, Verdict};
use std::collections::BTreeMap;
use yours_core::formats::release::OperationName;

/// One line for the log: the place as in the reason, and each operation with how often the worlds did it, in the order
/// A, A2, A+, B, B+. Only names of operations and numbers: no field, no text and no person. The names are those of the
/// data contract, because our data service writes down nothing else, so a version can't choose one.
pub(super) fn logs_a_failure(input: &CompareInput, comparison: &Comparison) {
    let Verdict::Failed(reason) = &comparison.overall else {
        return;
    };
    let Some(key) = &reason.step else {
        return;
    };
    let runs = [&input.a, &input.a2, &input.a_plus, &input.b, &input.b_plus];
    let mut counts: BTreeMap<&OperationName, [usize; 5]> = BTreeMap::new();
    for (world, run) in runs.into_iter().enumerate() {
        let operations = run.steps.get(key).map(|step| &step.operations);
        for operation in operations.into_iter().flatten() {
            let of_it = counts.entry(&operation.operation).or_default();
            if let Some(count) = of_it.get_mut(world) {
                *count += 1;
            }
        }
    }
    let counts = counts.iter().map(|(name, count)| {
        let [a, a2, a_plus, b, b_plus] = count;
        format!("{name} {a} {a2} {a_plus} {b} {b_plus}")
    });
    let counts = counts.collect::<Vec<_>>().join(", ");
    tracing::info!(place = place_of(input, key), counts, "a comparison failed");
}
