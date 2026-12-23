//! One save (`contracts/save`). Person, action and step together name it, so that the same save sent
//! twice counts once.

use super::FormatOne;
use super::class_app_v1::{ExtraRef, Write};
use crate::ids::{ActionId, PersonId, SaveStep};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "Fields", into = "Fields")]
pub struct Save {
    pub person: PersonId,
    pub action: ActionId,
    pub step: SaveStep,
    pub write: Write,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Fields {
    version: FormatOne,
    person: PersonId,
    action: ActionId,
    step: SaveStep,
    contract: Contract,
    operation: Operation,
    parameters: Value,
    body: Value,
}

#[derive(Clone, Serialize, Deserialize)]
enum Contract {
    #[serde(rename = "class-app-v1")]
    ClassAppV1,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
enum Operation {
    #[serde(rename = "assignments.create")]
    CreateAssignment,
    #[serde(rename = "submissions.create")]
    CreateSubmission,
    #[serde(rename = "messages.create")]
    CreateMessage,
    #[serde(rename = "extras.put")]
    PutExtra,
    #[serde(rename = "extras.delete")]
    DeleteExtra,
}

/// The body of a write to a small record.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct PutBody {
    value: super::class_app_v1::ExtraValue,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Nothing {}

impl TryFrom<Fields> for Save {
    type Error = serde_json::Error;

    fn try_from(fields: Fields) -> Result<Self, Self::Error> {
        use serde_json::from_value;
        let (parameters, body) = (fields.parameters, fields.body);
        let write = match fields.operation {
            Operation::PutExtra => {
                let body: PutBody = from_value(body)?;
                Write::PutExtra(from_value::<ExtraRef>(parameters)?, body.value)
            }
            Operation::DeleteExtra => {
                from_value::<()>(body)?;
                Write::DeleteExtra(from_value(parameters)?)
            }
            Operation::CreateAssignment => {
                from_value::<Nothing>(parameters)?;
                Write::CreateAssignment(from_value(body)?)
            }
            Operation::CreateSubmission => {
                from_value::<Nothing>(parameters)?;
                Write::CreateSubmission(from_value(body)?)
            }
            Operation::CreateMessage => {
                from_value::<Nothing>(parameters)?;
                Write::CreateMessage(from_value(body)?)
            }
        };
        Ok(Self {
            person: fields.person,
            action: fields.action,
            step: fields.step,
            write,
        })
    }
}

fn object<const N: usize>(fields: [(&str, String); N]) -> Value {
    fields
        .into_iter()
        .map(|(name, value)| (name.to_owned(), Value::String(value)))
        .collect::<Map<_, _>>()
        .into()
}

impl From<Save> for Fields {
    fn from(save: Save) -> Self {
        let extra = |at: ExtraRef| object([("family", at.family.into()), ("key", at.key.into())]);
        let none = || Value::Object(Map::new());
        let (operation, parameters, body) = match save.write {
            Write::CreateAssignment(new) => (
                Operation::CreateAssignment,
                none(),
                object([
                    ("class", new.class.into()),
                    ("title", new.title.into()),
                    ("instructions", new.instructions.into()),
                    ("deadline", new.deadline.into()),
                ]),
            ),
            Write::CreateSubmission(new) => {
                let mut body = object([("work", new.work.into())]);
                if let Value::Object(fields) = &mut body {
                    fields.insert("assignment".into(), u64::from(new.assignment).into());
                }
                (Operation::CreateSubmission, none(), body)
            }
            Write::CreateMessage(new) => (
                Operation::CreateMessage,
                none(),
                object([
                    ("to", new.to.into()),
                    ("about_pupil", new.about_pupil.into()),
                    ("text", new.text.into()),
                ]),
            ),
            Write::PutExtra(at, value) => {
                let body = Map::from_iter([("value".to_owned(), value.into())]);
                (Operation::PutExtra, extra(at), Value::Object(body))
            }
            Write::DeleteExtra(at) => (Operation::DeleteExtra, extra(at), Value::Null),
        };
        Self {
            version: FormatOne,
            person: save.person,
            action: save.action,
            step: save.step,
            contract: Contract::ClassAppV1,
            operation,
            parameters,
            body,
        }
    }
}
