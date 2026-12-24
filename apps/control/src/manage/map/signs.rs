//! The signs of the map. Each has a shape of its own, the same at every size, so nobody needs the colours.

use super::meaning::{Kind, Outcome};

impl Kind {
    /// The name in the page, for the style too.
    pub fn name(self) -> &'static str {
        match self {
            Self::Awake => "awake",
            Self::Asleep => "asleep",
            Self::Moving => "moving",
            Self::NoAnswer => "no-answer",
        }
    }

    pub const ALL: [(Self, &'static str); 4] = [
        (Self::Awake, "awake"),
        (Self::Asleep, "asleep"),
        (Self::Moving, "starting, waking or going"),
        (Self::NoAnswer, "gives no answer"),
    ];

    /// `more` is markup for the attributes.
    pub fn draw(self, x: f64, y: f64, size: f64, more: &str) -> String {
        let name = self.name();
        match self {
            Self::Awake | Self::Asleep | Self::Moving => {
                format!(
                    "<circle class=\"m {name}\"{more} cx=\"{x:.1}\" cy=\"{y:.1}\" r=\"{size:.1}\"/>"
                )
            }
            Self::NoAnswer => {
                let (left, top, side) = (x - size, y - size, 2.0 * size);
                format!(
                    "<rect class=\"m {name}\"{more} x=\"{left:.1}\" y=\"{top:.1}\" width=\"{side:.1}\" \
                     height=\"{side:.1}\"/>"
                )
            }
        }
    }
}

impl Outcome {
    pub fn name(self) -> &'static str {
        match self {
            Self::Waits => "waits",
            Self::Tested | Self::TestedAgain => "tested",
            Self::Passed => "passed",
            Self::Differs => "differs",
            Self::Failed | Self::LeftBehind => "failed",
            Self::ParentFailed => "parent-failed",
            Self::Unsure => "unsure",
        }
    }

    pub const ALL: [(Self, &'static str); 7] = [
        (Self::Waits, "not tested yet"),
        (Self::Tested, "being built and tested"),
        (Self::Passed, "works, or the owner said yes"),
        (Self::Differs, "a person decides"),
        (Self::Failed, "does not work, or the owner said no"),
        (
            Self::ParentFailed,
            "what it is built on does not come along",
        ),
        (Self::Unsure, "the tests did not say"),
    ];

    /// In a circle around 0 with the radius 1. Empty: only the dotted circle.
    pub fn shape(self) -> &'static str {
        match self {
            Self::Waits => "",
            Self::Tested | Self::TestedAgain => "M0 -1A1 1 0 0 1 0 1Z",
            Self::Passed => "M-1 0A1 1 0 1 1 1 0A1 1 0 1 1 -1 0Z",
            Self::Differs => "M0 -1.2L1.2 0L0 1.2L-1.2 0Z",
            Self::Failed | Self::LeftBehind => "M-.8 -.8L.8 .8M.8 -.8L-.8 .8",
            Self::ParentFailed => "M-1 0H1",
            Self::Unsure => "M0 -1.15L1.15 .85H-1.15Z",
        }
    }
}
