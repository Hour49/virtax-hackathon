//! The owner's checks of release 1. The builder runs them on each wish too, and the page before the yes tells of one that
//! fails (spec 04, "What the owner's checks say about it").

use crate::school::school;
use serde_json::Value;
use yours_core::formats::check::Check;
use yours_testkit::school::School;

/// In the order of its `release.json`.
const OF_RELEASE_1: [&str; 3] = [
    include_str!("../../../releases/release-1/checks/pages.json"),
    include_str!("../../../releases/release-1/checks/work.json"),
    include_str!("../../../releases/release-1/checks/messages.json"),
];

/// They look for texts of the invented school, and ours has other words in some places. So they look for ours there:
/// otherwise they would fail in the normal app too, and nobody would hear anything about their wish.
pub fn owner_checks() -> Result<Vec<Check>, serde_json::Error> {
    let changed = changed_texts();
    let checks = OF_RELEASE_1.into_iter().map(|text| {
        let mut check = serde_json::from_str(text)?;
        with_our_texts(&mut check, &changed);
        serde_json::from_value(check)
    });
    checks.collect()
}

/// Each text of the invented school that is another one in ours, and ours.
fn changed_texts() -> Vec<(String, String)> {
    let (theirs, ours) = (School::invented(), school());
    let titles = theirs.assignments.iter().zip(&ours.assignments);
    let titles = titles.map(|(old, new)| (old.title.as_str(), new.title.as_str()));
    let messages = theirs.messages.iter().zip(&ours.messages);
    let messages = messages.map(|(old, new)| (old.text.as_str(), new.text.as_str()));
    let changed = titles.chain(messages).filter(|(old, new)| old != new);
    changed
        .map(|(old, new)| (old.to_owned(), new.to_owned()))
        .collect()
}

fn with_our_texts(value: &mut Value, changed: &[(String, String)]) {
    match value {
        Value::String(text) => {
            if let Some((_, ours)) = changed.iter().find(|(old, _)| old == text) {
                text.clone_from(ours);
            }
        }
        Value::Array(all) => all.iter_mut().for_each(|one| with_our_texts(one, changed)),
        Value::Object(all) => all
            .values_mut()
            .for_each(|one| with_our_texts(one, changed)),
        Value::Null | Value::Bool(_) | Value::Number(_) => {}
    }
}
