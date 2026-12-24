//! The labels on everything we make: always all three, because a copy otherwise keeps those of its
//! source. And its name, for people: we find our things by their labels only.

use crate::error::unknown;
use std::collections::BTreeMap;
use yours_core::ids::{Hash, OperationId};
use yours_core::ports::platform::{PlatformError, Seen, Tag, Which};
use yours_core::text::Invalid;

pub(crate) type Labels = BTreeMap<String, String>;

const MARK: &str = "yours";
const OPERATION: &str = "yours-operation";
const STEP: &str = "yours-step";

pub(crate) fn of(mark: &str, tag: &Tag) -> Labels {
    [
        (MARK, mark.to_owned()),
        (OPERATION, tag.operation.to_string()),
        (STEP, tag.step.to_string()),
    ]
    .map(|(key, value)| (key.to_owned(), value))
    .into()
}

/// What virtax's own lists show, like `yours-fork-1f2e3d4c-5`: the kind of thing, eight letters that all
/// things of one operation share, and the step. The letters come from a hash, because an operation can
/// have the ID of a wish, and a guest reads the name of its machine: virtax makes it the host name.
/// For that it needs these letters and at most 63 of them.
pub(crate) fn name(kind: &str, tag: &Tag) -> String {
    let hash = Hash::of(tag.operation.as_str().as_bytes());
    format!("yours-{kind}-{:.8}-{}", hash.as_str(), tag.step)
}

pub(crate) fn is_ours(mark: &str, labels: &Labels) -> bool {
    labels.get(MARK).is_some_and(|value| value == mark)
}

/// What a thing must carry to be in the list.
pub(crate) fn asked(mark: &str, which: &Which) -> Labels {
    match which {
        Which::AllOurs => [(MARK.to_owned(), mark.to_owned())].into(),
        Which::MadeBy(tag) => of(mark, tag),
    }
}

/// `None` if a label is missing or not written the way we write it.
fn tag(labels: &Labels) -> Option<Tag> {
    let operation = OperationId::new(labels.get(OPERATION)?).ok()?;
    let step = labels.get(STEP)?;
    let tag = Tag {
        operation,
        step: step.parse().ok()?,
    };
    (tag.step.to_string() == *step).then_some(tag)
}

/// The things of a list that virtax narrowed for us, checked again here. An ID that we cannot
/// read fails the whole list: without it, the list would be a part that looks whole.
pub(crate) fn seen<Id>(
    asked: &Labels,
    things: impl IntoIterator<Item = (String, Labels)>,
    id: impl Fn(String) -> Result<Id, Invalid>,
) -> Result<Vec<Seen<Id>>, PlatformError> {
    things
        .into_iter()
        .filter(|(_, labels)| {
            asked
                .iter()
                .all(|(key, value)| labels.get(key) == Some(value))
        })
        .map(|(text, labels)| {
            let id = own_id(text, &id)?;
            let tag = tag(&labels);
            Ok(Seen { id, tag })
        })
        .collect()
}

/// An ID from virtax as one of ours. The thing exists, so a strange ID is not a refusal.
pub(crate) fn own_id<Id>(
    text: String,
    id: impl Fn(String) -> Result<Id, Invalid>,
) -> Result<Id, PlatformError> {
    id(text).map_err(|_| unknown("virtax gave an ID that we cannot read"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use yours_core::ids::DiskId;

    fn made_by(step: usize) -> Tag {
        let operation = OperationId::new("op").unwrap();
        Tag { operation, step }
    }

    fn with(changes: &[(&str, &str)]) -> Labels {
        let mut labels = of("mark", &made_by(1));
        for (key, value) in changes {
            labels.insert((*key).to_owned(), (*value).to_owned());
        }
        labels
    }

    fn list(which: &Which, labels: Labels) -> Vec<Seen<DiskId>> {
        let things = [("disk".to_owned(), labels)];
        seen(&asked("mark", which), things, DiskId::new).unwrap()
    }

    #[test]
    fn a_thing_is_found_by_its_tag() {
        let found = list(&Which::MadeBy(made_by(1)), with(&[]));
        assert_eq!(found[0].tag, Some(made_by(1)));
        assert_eq!(list(&Which::AllOurs, with(&[])), found);
        assert_eq!(list(&Which::MadeBy(made_by(2)), with(&[])), []);
    }

    #[test]
    fn what_has_another_mark_is_never_shown() {
        for labels in [with(&[(MARK, "other")]), Labels::new()] {
            assert_eq!(list(&Which::AllOurs, labels.clone()), []);
            assert_eq!(list(&Which::MadeBy(made_by(1)), labels.clone()), []);
            assert!(!is_ours("mark", &labels));
        }
    }

    #[test]
    fn unreadable_labels_do_not_hide_a_thing() {
        let mut half = with(&[]);
        half.remove(STEP);
        for labels in [
            half,
            with(&[(STEP, "+1")]),
            with(&[(STEP, "one")]),
            with(&[(OPERATION, "Not An ID")]),
        ] {
            let found = list(&Which::AllOurs, labels);
            assert_eq!((found.len(), &found[0].tag), (1, &None));
        }
    }

    #[test]
    fn a_strange_id_fails_the_whole_list() {
        let things = ["good", "Not An ID"].map(|id| (id.to_owned(), with(&[])));
        let all = asked("mark", &Which::AllOurs);
        let answer = seen(&all, things, DiskId::new);
        assert!(matches!(answer, Err(PlatformError::Unknown { .. })));
    }
}
