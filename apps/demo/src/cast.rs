//! Who is in the demo, and what the start looks for. The table is in the spec.

/// Stands on each of our own pages, and on none of the app.
pub const SAYS: &str = "Demo without virtax: containers stand in for its machines, and recorded answers for the AI. The AI wrote Ana's and Mira's versions in an earlier test.";

pub const ANA: &str = "pupil-1";
pub const MIRA: &str = "teacher-1";
pub const TOMA: &str = "teacher-2";
/// Uses the normal app too, until she has made a wish. The start says which one.
pub const IONA: &str = "parent-1";
/// Uses the hostile version.
pub const DORIAN: &str = "pupil-2";

/// What a person has to see on a page of the app.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Looks {
    pub person: &'static str,
    pub path: &'static str,
    pub sees: &'static str,
    /// Would be somebody else's version.
    pub never: Option<&'static str>,
}

pub const LOOKS: [Looks; 3] = [
    Looks {
        person: ANA,
        path: "/assignment?id=5",
        sees: "Save steps",
        never: None,
    },
    Looks {
        person: MIRA,
        path: "/",
        sees: "Missed deadlines",
        never: None,
    },
    Looks {
        person: TOMA,
        path: "/",
        sees: "Hello, Toma Brin",
        never: Some("Missed deadlines"),
    },
];

/// Only Ana and her teacher may read it.
pub const WORK_OF_ANA: &str = "The shadow was twelve centimetres.";
pub const WORK_OF_DORIAN: &str = "My ruler showed nine centimetres.";
