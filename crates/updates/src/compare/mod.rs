//! Comparing pages and data operations: noise and the four-way rule.

mod types;
pub use types::*;

/// Compares trusted recordings. No I/O, clock, check execution or guest-supplied policy.
/// This deliberately unbuilt entry point keeps the acceptance tests red for the implementer.
pub fn compare(input: &CompareInput) -> Comparison {
    let pages = input
        .pages
        .iter()
        .map(|spec| {
            let verdict = not_built(Some(spec.key.clone()));
            let page = PageComparison {
                classification: Classification::Unknown,
                main: verdict.clone(),
                shared: spec
                    .shared_parts
                    .iter()
                    .map(|id| (id.clone(), verdict.clone()))
                    .collect(),
                styles: verdict.clone(),
                verdict,
            };
            (spec.key.clone(), page)
        })
        .collect();
    Comparison {
        pages,
        overall: not_built(None),
        unreached_routes: Vec::new(),
    }
}

fn not_built(page: Option<PageKey>) -> Verdict {
    Verdict::NeedsPerson(Reason {
        kind: ReasonKind::NotBuiltYet,
        page,
        location: None,
    })
}
