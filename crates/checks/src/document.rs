//! The rules for a check that core leaves open. A check that breaks one causes no request.

use serde::Deserialize;
use std::collections::BTreeSet;
use std::fmt;
use yours_core::formats::check::{
    Action, Check, ExpectCount, Expectation, FailureReason, Field, FormTarget, LinkTarget, Names,
    Place, Scene, Step, Target,
};
use yours_core::formats::class_app_v1::ExtraRef;
use yours_core::formats::record::{Parameters, RecordName};
use yours_core::formats::{Label, Route};
use yours_core::ids::{FamilyId, PersonId};
use yours_core::ports::versions::{CheckError, VisitError};
use yours_steps::form::NotFilled;

const MAX_BYTES: usize = 64 * 1024;
const MAX_STEPS: usize = 200;

/// Why a check cannot be used. Its writer reads this, and so may the AI that writes the code. It has
/// room for names and IDs only, so no expected text, value or place can get in.
pub enum Problem<'a> {
    TooLong,
    TooManySteps,
    NoExpectation,
    NameTwice(&'a Label),
    RecordTwice(&'a RecordName),
    NoSuchPerson(&'a PersonId),
    NotOpened,
    NotInNames(List, &'a Label),
    /// Without its text, because that can be one that the check typed, or a part of it.
    NoSuchLink,
    NoSuchRecord(&'a RecordName),
    WrongParameters(&'a RecordName),
    NoWish,
    FieldTwice(&'a Label),
}

/// The list in `names` that a name belongs to.
#[derive(Clone, Copy)]
pub enum List {
    Links,
    Headings,
    Labels,
}

impl fmt::Display for Problem<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooLong => write!(f, "the check is over 64 KiB."),
            Self::TooManySteps => write!(f, "the check has over {MAX_STEPS} steps."),
            Self::NoExpectation => write!(f, "the check has no expectation."),
            Self::NameTwice(name) => write!(f, "\"{name}\" is twice in one list of names."),
            Self::RecordTwice(name) => write!(f, "the record \"{name}\" is declared twice."),
            Self::NoSuchPerson(id) => write!(f, "\"{id}\" is nobody in the test data."),
            Self::NotOpened => write!(f, "a scene starts with `open`."),
            Self::NotInNames(list, name) => {
                let kind = match list {
                    List::Links => "link",
                    List::Headings => "heading",
                    List::Labels => "label",
                };
                write!(f, "the {kind} \"{name}\" is not in names.")
            }
            Self::NoSuchLink => {
                f.write_str("the link is neither in names nor typed by an earlier step.")
            }
            Self::NoSuchRecord(name) => write!(f, "the record \"{name}\" is not in names."),
            Self::WrongParameters(name) => {
                write!(
                    f,
                    "the parameters don't fit the key of the record \"{name}\"."
                )
            }
            Self::NoWish => write!(f, "only the check of a wish has records."),
            Self::FieldTwice(label) => write!(f, "the field \"{label}\" is set twice."),
        }
    }
}

impl Problem<'_> {
    /// For a problem of one step. Both numbers start at 1.
    pub fn at(self, scene: u64, step: u64) -> CheckError {
        let why = self.place(scene, step);
        CheckError::BadCheck { why }
    }

    pub fn place(&self, scene: u64, step: u64) -> String {
        format!("Scene {scene}, step {step}: {self}")
    }
}

/// Why a step did not pass. This has no room for what was expected, either.
pub enum Stop<'a> {
    Failed(FailureReason),
    BadCheck(Problem<'a>),
    /// Our own trouble. It says nothing about the version.
    Visit(VisitError),
}

impl From<FailureReason> for Stop<'_> {
    fn from(reason: FailureReason) -> Self {
        Self::Failed(reason)
    }
}

impl<'a> From<Problem<'a>> for Stop<'a> {
    fn from(problem: Problem<'a>) -> Self {
        Self::BadCheck(problem)
    }
}

impl<'a> From<NotFilled<'a>> for Stop<'a> {
    fn from(why: NotFilled<'a>) -> Self {
        match why {
            NotFilled::Failed(reason) => reason.into(),
            NotFilled::FieldTwice(label) => Problem::FieldTwice(label).into(),
        }
    }
}

/// What a check can use without declaring it.
#[derive(Default, Deserialize)]
struct Vocabulary {
    links: BTreeSet<Label>,
    headings: BTreeSet<Label>,
    labels: BTreeSet<Label>,
}

#[derive(Deserialize)]
struct Seed {
    people: Vec<Person>,
}

#[derive(Deserialize)]
struct Person {
    id: PersonId,
}

/// The app's names and the test people.
pub struct Known {
    app: Vocabulary,
    people: BTreeSet<PersonId>,
}

impl Known {
    /// The class app's.
    pub fn read() -> Result<Self, serde_json::Error> {
        let app = include_str!("../../../contracts/check/app-names.json");
        let seed = include_str!("../../../contracts/seed.json");
        let seed: Seed = serde_json::from_str(seed)?;
        Self::of([app], seed.people.into_iter().map(|person| person.id))
    }

    /// Those of any app. Each of the `names` is a document like `contracts/check/app-names.json`. The check of a wish can
    /// be older than the release that it runs on, so whatever is in one of them is known.
    pub fn of<'a>(
        names: impl IntoIterator<Item = &'a str>,
        people: impl IntoIterator<Item = PersonId>,
    ) -> Result<Self, serde_json::Error> {
        let mut app = Vocabulary::default();
        for names in names {
            let more: Vocabulary = serde_json::from_str(names)?;
            app.links.extend(more.links);
            app.headings.extend(more.headings);
            app.labels.extend(more.labels);
        }
        Ok(Self {
            app,
            people: people.into_iter().collect(),
        })
    }

    pub fn accept(&self, check: &Check, wish: Option<&FamilyId>) -> Result<(), CheckError> {
        whole(check).map_err(|problem| CheckError::BadCheck {
            why: problem.to_string(),
        })?;
        // The scenes share a database, so one can open what an earlier one made.
        let mut typed = BTreeSet::new();
        for (number, scene) in (1..).zip(check.scenes.as_slice()) {
            start(scene).map_err(|problem| problem.at(number, 1))?;
            if !self.people.contains(&scene.person) {
                return Err(Problem::NoSuchPerson(&scene.person).at(number, 1));
            }
            for (step_number, step) in (1..).zip(scene.steps.as_slice()) {
                self.step(check, wish, step, &typed)
                    .map_err(|problem| problem.at(number, step_number))?;
                typed.extend(texts(step));
            }
        }
        Ok(())
    }

    fn step<'a>(
        &self,
        check: &Check,
        wish: Option<&FamilyId>,
        step: &'a Step,
        typed: &BTreeSet<&str>,
    ) -> Result<(), Problem<'a>> {
        self.names(check, step, typed)?;
        if let Step::Do(Action::Submit(submit)) = step {
            let fields = submit.fields.as_slice().iter();
            let mut places = Vec::new();
            for Field { label, within, .. } in fields {
                if places.contains(&(label, within)) {
                    return Err(Problem::FieldTwice(label));
                }
                places.push((label, within));
            }
        }
        if let Step::Expect(Expectation::ExpectRecord {
            record, parameters, ..
        }) = step
        {
            extra(&check.names, wish, record, parameters)?;
        }
        Ok(())
    }

    /// A step looks only for names. The text of a link can also be one that was typed before.
    pub fn names<'a>(
        &self,
        check: &Check,
        step: &'a Step,
        typed: &BTreeSet<&str>,
    ) -> Result<(), Problem<'a>> {
        let names = &check.names;
        for (list, name) in names_in(step) {
            let (app, declared) = match list {
                List::Links => (&self.app.links, &names.links),
                List::Headings => (&self.app.headings, &names.headings),
                List::Labels => (&self.app.labels, &names.labels),
            };
            let is_link = matches!(list, List::Links);
            let is_typed = is_link && typed.contains(name.as_str());
            if app.contains(name) || declared.as_slice().contains(name) || is_typed {
                continue;
            }
            let mut all = steps(check).flat_map(texts);
            return Err(if is_link && all.any(|text| !text.is_empty()) {
                Problem::NoSuchLink
            } else {
                Problem::NotInNames(list, name)
            });
        }
        Ok(())
    }
}

fn steps(check: &Check) -> impl Iterator<Item = &Step> {
    let scenes = check.scenes.as_slice().iter();
    scenes.flat_map(|scene| scene.steps.as_slice())
}

/// What a step types, or chooses in a list. Only the page shows which of the two.
pub fn texts(step: &Step) -> impl Iterator<Item = &str> {
    let fields = match step {
        Step::Do(Action::Submit(submit)) => submit.fields.as_slice(),
        Step::Do(Action::Open(_) | Action::Follow(_)) | Step::Expect(_) => &[],
    };
    fields.iter().map(|field| &*field.value)
}

/// The rules that need no single step.
fn whole(check: &Check) -> Result<(), Problem<'_>> {
    // A `Check` came from JSON, so it can be written as JSON.
    if serde_json::to_string(check).map_or(true, |text| text.len() > MAX_BYTES) {
        return Err(Problem::TooLong);
    }
    let names = &check.names;
    for list in [&names.links, &names.headings, &names.labels] {
        if let Some(name) = twice(list.as_slice()) {
            return Err(Problem::NameTwice(name));
        }
    }
    let records = names.records.as_slice().iter().map(|kind| &kind.name);
    if let Some(name) = twice(records) {
        return Err(Problem::RecordTwice(name));
    }
    if steps(check).count() > MAX_STEPS {
        return Err(Problem::TooManySteps);
    }
    if !steps(check).any(|step| matches!(step, Step::Expect(_))) {
        return Err(Problem::NoExpectation);
    }
    Ok(())
}

fn twice<T: Ord + Copy>(all: impl IntoIterator<Item = T>) -> Option<T> {
    let mut seen = BTreeSet::new();
    all.into_iter().find(|one| !seen.insert(*one))
}

/// The address that a scene opens first.
pub fn start(scene: &Scene<Step>) -> Result<&Route, Problem<'_>> {
    match scene.steps.as_slice().first() {
        Some(Step::Do(Action::Open(path))) => Ok(path),
        Some(Step::Do(Action::Follow(_) | Action::Submit(_)) | Step::Expect(_)) | None => {
            Err(Problem::NotOpened)
        }
    }
}

/// The record that a step means: the one of this wish, whatever the page says.
pub fn extra<'a>(
    names: &Names,
    wish: Option<&FamilyId>,
    record: &'a RecordName,
    parameters: &Parameters,
) -> Result<ExtraRef, Problem<'a>> {
    let family = wish.ok_or(Problem::NoWish)?.clone();
    let mut kinds = names.records.as_slice().iter();
    let kind = kinds.find(|kind| kind.name == *record);
    let kind = kind.ok_or(Problem::NoSuchRecord(record))?;
    let key = kind.key_pattern.key(parameters);
    let key = key.map_err(|_| Problem::WrongParameters(record))?;
    Ok(ExtraRef { family, key })
}

/// Every link, heading and label that a step looks for. Places and texts are no names.
fn names_in(step: &Step) -> Vec<(List, &Label)> {
    let one = match step {
        Step::Do(Action::Submit(submit)) => {
            let form = match &submit.form {
                FormTarget::Heading { heading } => Some((List::Headings, heading)),
                FormTarget::Label { label, .. } => Some((List::Labels, label)),
                FormTarget::DataId { .. } => None,
            };
            let fields = submit.fields.as_slice().iter().map(|field| &field.label);
            let labels = fields.chain(&submit.button);
            let labels = labels.map(|label| (List::Labels, label));
            return form.into_iter().chain(labels).collect();
        }
        Step::Do(Action::Follow(LinkTarget::Link { link, .. })) => Some((List::Links, link)),
        Step::Expect(
            Expectation::ExpectText { target, .. } | Expectation::ExpectAbsent { target, .. },
        ) => match target {
            Target::Link { link, .. } => Some((List::Links, link)),
            Target::Heading { heading } => Some((List::Headings, heading)),
            Target::Label { label, .. } => Some((List::Labels, label)),
            Target::DataId { .. } | Target::Page { .. } => None,
        },
        Step::Expect(
            Expectation::ExpectCount(ExpectCount { place, .. })
            | Expectation::ExpectOrder { place, .. },
        ) => match place {
            Place::Heading(heading) => Some((List::Headings, heading)),
            Place::DataId(_) | Place::Page(_) => None,
        },
        Step::Expect(Expectation::ExpectField(field)) => Some((List::Labels, &field.label)),
        Step::Do(Action::Open(_) | Action::Follow(LinkTarget::DataId { .. }))
        | Step::Expect(Expectation::ExpectStatus(_) | Expectation::ExpectRecord { .. }) => None,
    };
    one.into_iter().collect()
}
