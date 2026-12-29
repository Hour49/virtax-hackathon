//! What the AI decided and the words of a wish left open (`docs/specs/04-wish-builder.md`, "What the AI decided for
//! you"): one question once the check has passed, and then the steps of each card on the version. Whatever goes wrong
//! here costs the wish nothing.

use super::answer::Known;
use super::app::{App, sources};
use super::question::AboutCards;
use super::steps::{Asked, Job, Stop, later};
use super::{NewWish, No};
use crate::change::apply;
use crate::kind::Kind;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeSet;
use yours_core::access::Role;
use yours_core::formats::change::Change;
use yours_core::formats::check::{
    Action, Check, ExpectCount, Expectation, FormTarget, LinkTarget, Names, Place, RecordKind,
    Scene, Step, Submit, Target,
};
use yours_core::formats::{FormatOne, Label};
use yours_core::text::{Few, Text, is_never_seen};

/// One line of the AI. Its steps passed on the version. Nobody checked that they fit the sentence.
pub type Card = Text<160>;

/// Only so many of an answer count.
pub const MOST_CARDS: u8 = 3;

/// What became of the question.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cards {
    /// In the order of the answer.
    pub shown: Vec<Card>,
    /// For the owner. It repeats nothing that the AI wrote.
    pub missing: Vec<NoCard>,
}

/// Why there is no card. The number is its place in the answer, from 1.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NoCard {
    /// The AI gave no answer, for whatever reason.
    NoAnswer,
    /// The answer as a whole has another form.
    BadAnswer,
    /// It breaks a rule for cards.
    Bad(u8),
    /// A step failed, or can't be played on this version.
    NotShown(u8),
    /// Our own side was in trouble with this one or with one before it.
    NotTried(u8),
}

/// The small records of the frozen check. **Nothing else of a check comes into this file:** whoever explains the code
/// sees no expectation, like whoever writes it.
pub(super) type Records = Few<RecordKind, 0, 32>;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Reply {
    cards: Vec<Value>,
}

/// One of them as the AI writes it. It declares no names.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Proposed {
    says: Card,
    scenes: Few<Scene<Step>, 1, 10>,
}

impl Job {
    /// Asks once, and plays each card once. The wish waits only while a test world can still be there.
    pub(super) async fn cards(
        &self,
        app: &App,
        records: &Records,
        change: &Change,
    ) -> Result<Cards, Stop> {
        let NewWish {
            version: wish,
            family,
            role,
            ..
        } = &self.asked.wish;
        let files = apply(&sources(&app.files), change.as_slice());
        let files = files.map_err(|_| later("a change that has passed doesn't fit its app"))?;
        let mut cards = Cards::default();
        // On our own side, or the AI's.
        let mut trouble: Option<Kind> = None;
        let proposed = self.proposed(app, change).await.unwrap_or_else(|error| {
            trouble = Some(error.kind());
            Err(NoCard::NoAnswer)
        });
        let proposed = proposed.unwrap_or_else(|why| {
            cards.missing.push(why);
            vec![]
        });
        for (number, card) in (1..=MOST_CARDS).zip(proposed) {
            let Some((says, check)) = by_the_rules(card, &self.tools.app.known, *role, records)
            else {
                cards.missing.push(NoCard::Bad(number));
                continue;
            };
            if trouble.is_some() {
                cards.missing.push(NoCard::NotTried(number));
                continue;
            }
            match self.run(app, &files, family, &check).await {
                Ok(run) if run.passed(&check) => cards.shown.push(says),
                // Whatever the version did with it, that is no proof.
                Ok(_)
                | Err(Stop::Unusable(_) | Stop::NotTyped { .. } | Stop::No(No::Owner { .. })) => {
                    cards.missing.push(NoCard::NotShown(number));
                }
                Err(stop @ Stop::Left { .. }) => return Err(stop),
                Err(
                    stop @ (Stop::No(_)
                    | Stop::Later { .. }
                    | Stop::Visit { .. }
                    | Stop::NoAnswer { .. }),
                ) => {
                    cards.missing.push(NoCard::NotTried(number));
                    trouble = Some(stop.kind());
                }
            }
        }
        // No warning: the wish goes on, and nobody has to do anything.
        let (shown, missing) = (cards.shown.len(), &cards.missing);
        tracing::info!(%wish, shown, ?missing, trouble, "the cards of a wish");
        Ok(cards)
    }

    /// The cards of the answer. The inner error: it has another form. Nobody asks again, now or later: the wish is built,
    /// and its person waits.
    async fn proposed(
        &self,
        app: &App,
        change: &Change,
    ) -> Result<Result<Vec<Value>, NoCard>, Stop> {
        let Asked { wish, settings } = &self.asked;
        let known = self.known(app).await?;
        let about = AboutCards {
            files: &app.files,
            told: self.told(app).await?,
            known_names: known.names(),
            role: wish.role,
            words: &wish.words,
            change,
        };
        let Some(question) = about.question(settings) else {
            return Ok(Ok(vec![]));
        };
        let reply = self.tools.ports.model.ask(&question).await;
        let reply = reply.map_err(later)?;
        let reply = serde_json::from_str(&reply.text).ok().and_then(object);
        let cards = reply.map(|Reply { cards }| cards);
        Ok(cards.ok_or(NoCard::BadAnswer))
    }
}

/// `None` if it has another form. For serde, a list of its fields would do, too.
fn object<T: DeserializeOwned>(value: Value) -> Option<T> {
    value
        .is_object()
        .then(|| serde_json::from_value(value).ok())
        .flatten()
}

/// The sentence of a card and its steps as a check, or `None` if it breaks a rule.
fn by_the_rules(
    card: Value,
    known: &Known,
    role: Role,
    records: &Records,
) -> Option<(Card, Check)> {
    let Proposed { says, scenes } = object(card)?;
    let sentence = says.as_str();
    // It could look like two lines, read backwards, or say something that the person doesn't see.
    let is_no_letter =
        |c: char| c.is_control() || matches!(c, '\u{2028}' | '\u{2029}') || is_never_seen(c);
    if sentence.trim().is_empty()
        || sentence.contains(is_no_letter)
        || known.names_somebody(sentence)
    {
        return None;
    }
    // Everybody in a test world is on the version, and outside only the person who asked is. So a card ends with what
    // somebody like them sees. A saved value is asked from the database, and not from the page.
    let last = scenes.as_slice().last()?;
    let shows_something = |step: &Step| match step {
        Step::Do(_)
        | Step::Expect(Expectation::ExpectStatus(_) | Expectation::ExpectRecord { .. }) => false,
        Step::Expect(_) => true,
    };
    if known.role(&last.person) != Some(role) || !last.steps.as_slice().iter().any(shows_something)
    {
        return None;
    }
    let names = names_in(scenes.as_slice(), records)?;
    let check = Check {
        version: FormatOne,
        names,
        scenes,
    };
    Some((says, check))
}

/// Every link, heading and label that the steps look for. The check runner refuses one that nobody has declared, and
/// the app has these already. `None`: there are too many.
fn names_in(scenes: &[Scene<Step>], records: &Records) -> Option<Names> {
    let (mut links, mut headings, mut labels) = (BTreeSet::new(), BTreeSet::new(), BTreeSet::new());
    for step in scenes.iter().flat_map(|scene| scene.steps.as_slice()) {
        match step {
            Step::Do(Action::Submit(Submit {
                form,
                fields,
                button,
            })) => {
                match form {
                    FormTarget::Heading { heading } => headings.insert(heading),
                    FormTarget::Label { label, .. } => labels.insert(label),
                    FormTarget::DataId { .. } => false,
                };
                labels.extend(fields.as_slice().iter().map(|field| &field.label));
                labels.extend(button);
            }
            Step::Do(Action::Follow(LinkTarget::Link { link, .. })) => {
                links.insert(link);
            }
            Step::Expect(
                Expectation::ExpectText { target, .. } | Expectation::ExpectAbsent { target, .. },
            ) => {
                match target {
                    Target::Link { link, .. } => links.insert(link),
                    Target::Heading { heading } => headings.insert(heading),
                    Target::Label { label, .. } => labels.insert(label),
                    Target::DataId { .. } | Target::Page { .. } => false,
                };
            }
            Step::Expect(
                Expectation::ExpectCount(ExpectCount { place, .. })
                | Expectation::ExpectOrder { place, .. },
            ) => {
                match place {
                    Place::Heading(heading) => headings.insert(heading),
                    Place::DataId(_) | Place::Page(_) => false,
                };
            }
            Step::Expect(Expectation::ExpectField(field)) => {
                labels.insert(&field.label);
            }
            Step::Do(Action::Open(_) | Action::Follow(LinkTarget::DataId { .. }))
            | Step::Expect(Expectation::ExpectStatus(_) | Expectation::ExpectRecord { .. }) => {}
        }
    }
    let few = |names: BTreeSet<&Label>| Few::new(names.into_iter().cloned().collect()).ok();
    Some(Names {
        links: few(links)?,
        headings: few(headings)?,
        labels: few(labels)?,
        records: records.clone(),
    })
}
