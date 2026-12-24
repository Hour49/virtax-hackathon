//! What the owner's checks type, and who sees it afterwards.

use super::SHORTEST_TEXT;
use crate::crawl::{Look, Shows};
use crate::run::asking::Question;
use std::collections::{BTreeMap, BTreeSet};
use yours_core::formats::check::{Action, Step};
use yours_core::ids::PersonId;

/// As a page shows it, with single spaces.
type Text = String;

/// What the owner's checks among these type, and what can prove something: long enough, and not also typed
/// for a wish.
pub fn typed(first: &[Question], wishes: &[Question]) -> BTreeSet<Text> {
    let of = |questions: &[Question], of_owner: bool| -> BTreeSet<Text> {
        let its = questions
            .iter()
            .filter(|one| one.wish.is_none() == of_owner);
        let scenes = its.flat_map(|one| one.check.scenes.as_slice());
        let steps = scenes.flat_map(|scene| scene.steps.as_slice());
        let fields = steps.flat_map(|step| match step {
            Step::Do(Action::Submit(submit)) => submit.fields.as_slice(),
            Step::Do(Action::Open(_) | Action::Follow(_)) | Step::Expect(_) => &[],
        });
        fields.map(|field| as_shown(&field.value)).collect()
    };
    let mut texts = of(first, true);
    let of_wishes = of(wishes, false);
    texts.retain(|text| text.chars().count() >= SHORTEST_TEXT && !of_wishes.contains(text));
    texts
}

/// The page reader splits a page at the same characters.
fn as_shown(text: &str) -> Text {
    text.split_ascii_whitespace().collect::<Vec<_>>().join(" ")
}

/// Which of these texts one app shows to whom.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Shown(BTreeMap<PersonId, BTreeSet<Text>>);

impl Shown {
    pub fn add(&mut self, person: &PersonId, look: &Look, texts: &BTreeSet<Text>) {
        let its = self.0.entry(person.clone()).or_default();
        for page in &look.pages {
            // An error page can repeat what was sent.
            if let Shows::Page {
                status: 200, text, ..
            } = &page.shows
            {
                let found = texts.iter().filter(|one| text.contains(one.as_str()));
                its.extend(found.cloned());
            }
        }
    }

    pub fn to_anybody(&self) -> impl Iterator<Item = &Text> {
        self.0.values().flatten()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use yours_testkit::build::family;

    fn types(texts: &[&str], wish: Option<&str>) -> Question {
        let submits = texts.iter().map(|text| {
            let fields = [serde_json::json!({ "label": "Message", "value": text })];
            serde_json::json!({ "submit": { "form": { "heading": "New" }, "fields": fields } })
        });
        let check = serde_json::json!({
            "version": 1,
            "names": { "links": [], "headings": [], "labels": [], "records": [] },
            "scenes": [{ "as": "pupil-1", "steps": submits.collect::<Vec<_>>() }],
        });
        Question {
            check: serde_json::from_value(check).unwrap(),
            wish: wish.map(family),
        }
    }

    /// The main app shows no text of a wish. If the owner's check types the same one, only the old version
    /// may show it, and that is no fault.
    #[test]
    fn a_text_that_is_also_typed_for_the_wish_does_not_count() {
        let owners = types(&["Bring your  atlas", "Read page 12", "7 chars"], None);
        let wish = types(&["Read page 12", "Only of the wish"], Some("steps"));
        let all = [wish, owners];
        let expected = BTreeSet::from(["Bring your atlas".to_owned()]);
        assert_eq!(typed(&all, &all), expected);
    }
}
