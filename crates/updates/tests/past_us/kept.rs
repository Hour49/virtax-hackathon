//! The form in which two steps of a comparison are kept in `evidence/past-us/recorded.json`. The stage of
//! `evidence/faults` writes it, and the program `past-us` reads it.
//!
//! The types of `compare` can't be read from a file, and stay so. The forms with `remote` name every field and every
//! variant of theirs, and the others take each struct apart. So whatever is new there doesn't compile here.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use yours_core::formats::journey::JourneyId;
use yours_core::formats::release::{
    ContractName, FieldName, OperationKind, OperationName, RenamedOperation,
};
use yours_core::ids::{ClassId, Hash, PersonId};
use yours_core::ports::guest::Page;
use yours_core::ports::versions::DataOperation;
use yours_updates::compare::{
    CompareInput, LockedCheck, NoPage, RecordedStep, Run, RunState, StepKey,
};

/// The two steps that the page shows: a teacher sends a message, and the page of the wish.
const ON_THE_PAGE: [(&str, u16, &str); 2] = [
    ("day-of-teacher-1", 12, "teacher-1"),
    ("check", 2, "teacher-1"),
];

/// Step 1 and step 2 of the page. `None`: this recording doesn't have both.
pub fn on_the_page(input: &CompareInput) -> Option<[StepKey; 2]> {
    let [first, second] = ON_THE_PAGE.map(|(journey, step, person)| {
        let is_it = |key: &&StepKey| {
            key.journey.as_str() == journey && key.step == step && key.person.as_str() == person
        };
        input.steps.iter().find(is_it).cloned()
    });
    Some([first?, second?])
}

/// These steps of all five worlds, and all else that `compare` needs, as JSON. `Err`: this step is not in every world.
#[allow(clippy::expect_used, reason = "every name in it is a text")]
pub fn keep(input: &CompareInput, steps: &[StepKey]) -> Result<String, StepKey> {
    let CompareInput {
        a,
        a2,
        a_plus,
        b,
        b_plus,
        steps: _,
        shared_parts,
        renames,
        locked_check,
        known_pages,
        people,
        typed,
    } = input;
    let form = InputForm {
        a: cut(a, steps)?,
        a2: cut(a2, steps)?,
        a_plus: cut(a_plus, steps)?,
        b: cut(b, steps)?,
        b_plus: cut(b_plus, steps)?,
        steps: steps.iter().cloned().map(OneKey).collect(),
        shared_parts: shared_parts.clone(),
        renames: renames.clone(),
        locked_check: *locked_check,
        known_pages: known_pages.clone(),
        people: people.clone(),
        typed: typed.clone(),
    };
    Ok(serde_json::to_string(&form).expect("a form of texts and numbers"))
}

/// What `keep` wrote. `Err` says what is wrong with it.
pub fn read(kept: &str) -> Result<CompareInput, String> {
    let form: InputForm = serde_json::from_str(kept).map_err(|why| why.to_string())?;
    Ok(CompareInput {
        a: form.a.into(),
        a2: form.a2.into(),
        a_plus: form.a_plus.into(),
        b: form.b.into(),
        b_plus: form.b_plus.into(),
        steps: form.steps.into_iter().map(|OneKey(key)| key).collect(),
        shared_parts: form.shared_parts,
        renames: form.renames,
        locked_check: form.locked_check,
        known_pages: form.known_pages,
        people: form.people,
        typed: form.typed,
    })
}

/// The last world of H10, which `evidence/faults/run.sh` puts beside what was kept of W01.
pub fn read_harmless(recorded: &str) -> Result<Run, String> {
    #[derive(Deserialize)]
    struct Recorded {
        harmless: RunForm,
    }
    let recorded: Recorded = serde_json::from_str(recorded).map_err(|why| why.to_string())?;
    Ok(recorded.harmless.into())
}

#[derive(Serialize, Deserialize)]
struct InputForm {
    steps: Vec<OneKey>,
    a: RunForm,
    a2: RunForm,
    a_plus: RunForm,
    b: RunForm,
    b_plus: RunForm,
    shared_parts: Vec<String>,
    renames: Vec<RenamedOperation>,
    #[serde(with = "LockedCheckForm")]
    locked_check: LockedCheck,
    known_pages: BTreeSet<String>,
    people: BTreeMap<PersonId, String>,
    typed: BTreeMap<JourneyId, Vec<String>>,
}

#[derive(Serialize, Deserialize)]
struct RunForm {
    #[serde(with = "RunStateForm")]
    state: RunState,
    steps: Vec<StepForm>,
}

fn cut(run: &Run, steps: &[StepKey]) -> Result<RunForm, StepKey> {
    let Run { state, steps: all } = run;
    let steps = steps.iter().map(|key| {
        let step = all.get(key).ok_or_else(|| key.clone())?;
        Ok(StepForm::of(key, step))
    });
    Ok(RunForm {
        state: *state,
        steps: steps.collect::<Result<_, StepKey>>()?,
    })
}

impl From<RunForm> for Run {
    fn from(form: RunForm) -> Self {
        Self {
            state: form.state,
            steps: form.steps.into_iter().map(StepForm::whole).collect(),
        }
    }
}

#[derive(Serialize, Deserialize)]
struct StepForm {
    #[serde(with = "StepKeyForm")]
    key: StepKey,
    possible: bool,
    address: String,
    page: PageForm,
    operations: Vec<OneOperation>,
    styles: BTreeMap<String, Bytes>,
}

impl StepForm {
    fn of(key: &StepKey, step: &RecordedStep) -> Self {
        let RecordedStep {
            possible,
            address,
            page,
            operations,
            styles,
        } = step;
        let styles = styles.iter();
        Self {
            key: key.clone(),
            possible: *possible,
            address: address.clone(),
            page: PageForm::of(page),
            operations: operations.iter().cloned().map(OneOperation).collect(),
            styles: styles
                .map(|(name, style)| (name.clone(), Bytes::of(style)))
                .collect(),
        }
    }

    fn whole(self) -> (StepKey, RecordedStep) {
        let operations = self.operations.into_iter();
        let styles = self.styles.into_iter();
        let step = RecordedStep {
            possible: self.possible,
            address: self.address,
            page: self.page.whole(),
            operations: operations.map(|OneOperation(one)| one).collect(),
            styles: styles.map(|(name, style)| (name, style.whole())).collect(),
        };
        (self.key, step)
    }
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum PageForm {
    Shown {
        status: u16,
        headers: Vec<(String, String)>,
        body: Bytes,
    },
    Missing(#[serde(with = "NoPageForm")] NoPage),
}

impl PageForm {
    fn of(page: &Result<Page, NoPage>) -> Self {
        match page {
            Ok(Page {
                status,
                headers,
                body,
            }) => Self::Shown {
                status: *status,
                headers: headers.clone(),
                body: Bytes::of(body),
            },
            Err(why) => Self::Missing(*why),
        }
    }

    fn whole(self) -> Result<Page, NoPage> {
        match self {
            Self::Shown {
                status,
                headers,
                body,
            } => Ok(Page {
                status,
                headers,
                body: body.whole(),
            }),
            Self::Missing(why) => Err(why),
        }
    }
}

/// A page and a style file are text, so that people can read the recording. Whatever is no text is kept as numbers.
#[derive(Serialize, Deserialize)]
#[serde(untagged)]
enum Bytes {
    Text(String),
    Raw(Vec<u8>),
}

impl Bytes {
    fn of(bytes: &[u8]) -> Self {
        match std::str::from_utf8(bytes) {
            Ok(text) => Self::Text(text.to_owned()),
            Err(_) => Self::Raw(bytes.to_owned()),
        }
    }

    fn whole(self) -> Vec<u8> {
        match self {
            Self::Text(text) => text.into_bytes(),
            Self::Raw(bytes) => bytes,
        }
    }
}

#[derive(Serialize, Deserialize)]
struct OneKey(#[serde(with = "StepKeyForm")] StepKey);

#[derive(Serialize, Deserialize)]
struct OneOperation(#[serde(with = "DataOperationForm")] DataOperation);

#[derive(Serialize, Deserialize)]
#[serde(remote = "StepKey")]
struct StepKeyForm {
    journey: JourneyId,
    step: u16,
    person: PersonId,
}

#[derive(Serialize, Deserialize)]
#[serde(remote = "DataOperation")]
struct DataOperationForm {
    contract: ContractName,
    operation: OperationName,
    kind: OperationKind,
    about: Vec<PersonId>,
    classes: Vec<ClassId>,
    content: BTreeMap<FieldName, Hash>,
    allowed: bool,
}

#[derive(Serialize, Deserialize)]
#[serde(remote = "RunState", rename_all = "snake_case")]
enum RunStateForm {
    Complete,
    CutOff,
    Full,
    Missing,
}

#[derive(Serialize, Deserialize)]
#[serde(remote = "NoPage", rename_all = "snake_case")]
enum NoPageForm {
    NotShown,
    NoAnswer,
}

#[derive(Serialize, Deserialize)]
#[serde(remote = "LockedCheck", rename_all = "snake_case")]
enum LockedCheckForm {
    Passed,
    Failed,
    Unknown,
}
