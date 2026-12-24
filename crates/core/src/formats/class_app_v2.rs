//! The class app's data operations, contract version 2 (`guests/class-app-v2/CONTRACT.md`).
//!
//! Reads have the same questions as in version 1, and other answers. Of the saves, only the types with
//! new fields are here.

use super::class_app_v1;
pub use super::class_app_v1::{ExtraRef, ExtraValue, NewSubmission, Read};
use crate::ids::{ClassId, PersonId};
use crate::text::Text;
use crate::time::TextTime;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq)]
pub enum Write {
    ScheduleAssignment(NewAssignment),
    CreateSubmission(NewSubmission),
    CreateMessage(NewMessage),
    PutExtra(ExtraRef, ExtraValue),
    DeleteExtra(ExtraRef),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewAssignment {
    pub class: ClassId,
    pub title: Text<512>,
    pub instructions: Text<16384>,
    pub due_at: TextTime,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewMessage {
    pub to: PersonId,
    pub about_pupil: PersonId,
    pub text: Text<8192>,
    /// Always said. Nobody may take a missing field for "no".
    pub teacher_only: bool,
}

impl Write {
    /// The same save for the rules that both contracts share: who may do it, and what has to be right
    /// about it. It leaves `teacher_only` out, which has a rule of its own.
    pub fn in_v1(&self) -> class_app_v1::Write {
        match self.clone() {
            Self::ScheduleAssignment(new) => {
                class_app_v1::Write::CreateAssignment(class_app_v1::NewAssignment {
                    class: new.class,
                    title: new.title,
                    instructions: new.instructions,
                    deadline: new.due_at,
                })
            }
            Self::CreateSubmission(new) => class_app_v1::Write::CreateSubmission(new),
            Self::CreateMessage(new) => {
                class_app_v1::Write::CreateMessage(class_app_v1::NewMessage {
                    to: new.to,
                    about_pupil: new.about_pupil,
                    text: new.text,
                })
            }
            Self::PutExtra(extra, value) => class_app_v1::Write::PutExtra(extra, value),
            Self::DeleteExtra(extra) => class_app_v1::Write::DeleteExtra(extra),
        }
    }
}
