//! How a wish got to a level: the name, the shape and the words of each way. Each has a shape of its own, the
//! same at every size, so nobody needs the colours.

use super::super::meaning::Outcome;
use yours_core::choice::WhyNot;
use yours_updates::plan::Doubt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Way {
    /// The first level of the wish.
    Made,
    Itself,
    /// With the number of the try.
    Ai(u8),
    /// It came along, and nobody wrote down how.
    Along,
    Old(WhyNot),
    /// The normal app for now.
    Main(WhyNot),
    /// People can't use it yet.
    Making,
    /// It was not part of the update. No sign, and we don't know more.
    Absent,
    /// On the level that grows, and never `Passed`: such a wish has its way already.
    Stands(Outcome),
}

impl Way {
    /// In the update that is going on. `came`: how it came along, if it passed.
    pub fn on_a_copy(result: Outcome, came: impl FnOnce() -> Self) -> Self {
        match result {
            Outcome::Passed => came(),
            Outcome::Waits
            | Outcome::Tested
            | Outcome::TestedAgain
            | Outcome::Differs
            | Outcome::Failed
            | Outcome::LeftBehind
            | Outcome::ParentFailed
            | Outcome::Unsure => Self::Stands(result),
        }
    }

    /// The name in the page.
    pub fn name(self) -> &'static str {
        match self {
            Self::Made => "made",
            Self::Itself => "self",
            Self::Ai(_) => "ai",
            Self::Along => "along",
            Self::Old(_) => "old",
            Self::Main(_) => "main",
            Self::Making => "making",
            Self::Absent => "absent",
            Self::Stands(result) => result.name(),
        }
    }

    /// The name in the style. There, `main` is a button on all our pages.
    pub fn class(self) -> &'static str {
        match self {
            Self::Main(_) => "normal",
            Self::Made
            | Self::Itself
            | Self::Ai(_)
            | Self::Along
            | Self::Old(_)
            | Self::Making
            | Self::Absent
            | Self::Stands(_) => self.name(),
        }
    }

    /// The wish works on this level.
    pub fn is_there(self) -> bool {
        match self {
            Self::Made | Self::Itself | Self::Ai(_) | Self::Along => true,
            Self::Old(_) | Self::Main(_) | Self::Making | Self::Absent | Self::Stands(_) => false,
        }
    }

    /// It is known that the wish is not on this level, or that it could not go there today.
    pub fn is_behind(self) -> bool {
        match self {
            Self::Old(_) | Self::Main(_) | Self::Absent => true,
            Self::Made | Self::Itself | Self::Ai(_) | Self::Along | Self::Making => false,
            Self::Stands(result) => match result {
                Outcome::Waits | Outcome::Tested | Outcome::TestedAgain | Outcome::Passed => false,
                Outcome::Differs
                | Outcome::Failed
                | Outcome::LeftBehind
                | Outcome::ParentFailed
                | Outcome::Unsure => true,
            },
        }
    }

    /// Around 0, about as far as 1 to each side. Empty: only a dotted circle, or no sign.
    fn shape(self) -> &'static str {
        match self {
            Self::Made => "M-.85 0A.85 .85 0 1 1 .85 0A.85 .85 0 1 1 -.85 0Z",
            Self::Itself => "M-1 0A1 1 0 1 1 1 0A1 1 0 1 1 -1 0Z",
            Self::Ai(_) => {
                "M-.7 -1H.7A.3 .3 0 0 1 1 -.7V.7A.3 .3 0 0 1 .7 1H-.7A.3 .3 0 0 1 -1 .7V-.7A.3 .3 0 0 1 -.7 -1Z"
            }
            Self::Along => "M-.85 -.85H0A.85 .85 0 0 1 0 .85H-.85Z",
            Self::Old(_) => "M-1 -.45H1M-1 .45H1",
            Self::Main(_) => "M0 -.95V.95M-.75 .2L0 .95L.75 .2",
            Self::Making | Self::Absent => "",
            Self::Stands(result) => result.shape(),
        }
    }

    /// The sign itself around 0, half as wide as `size`.
    pub fn draw(self, size: f64) -> String {
        let has_ring = match self {
            Self::Making
            | Self::Stands(Outcome::Waits | Outcome::Tested | Outcome::TestedAgain) => true,
            Self::Made
            | Self::Itself
            | Self::Ai(_)
            | Self::Along
            | Self::Old(_)
            | Self::Main(_)
            | Self::Absent
            | Self::Stands(_) => false,
        };
        let ring = if has_ring {
            "<circle class=\"o\" r=\"1\"/>"
        } else {
            ""
        };
        let shape = match self.shape() {
            "" => String::new(),
            shape => format!("<path class=\"s\" d=\"{shape}\"/>"),
        };
        // The line around a shape and the tips of a diamond need the rest.
        let scale = size * 0.88;
        format!("<g transform=\"scale({scale:.1})\">{ring}{shape}</g>")
    }

    /// `is_next`: it is a test on a copy, and nobody has moved. `doubt`: what a person has to decide there, or
    /// has decided. After a yes to a check that proves nothing, nobody has shown that it works.
    pub fn says(self, is_next: bool, doubt: Option<Doubt>) -> String {
        let said_yes = is_next && matches!(doubt, Some(Doubt::Check | Doubt::CheckAndPage));
        match self {
            Self::Made => "new, no update yet".to_owned(),
            Self::Ai(number) if said_yes => {
                format!(
                    "rebuilt by the AI, {}, and the owner said yes",
                    the_try(number)
                )
            }
            Self::Itself | Self::Along if said_yes => "the owner said yes".to_owned(),
            Self::Itself if is_next => "works by itself".to_owned(),
            Self::Itself => "came along by itself".to_owned(),
            Self::Ai(number) if is_next => format!("works, rebuilt by the AI, {}", the_try(number)),
            Self::Ai(number) => format!("rebuilt by the AI, {}", the_try(number)),
            Self::Along if is_next => "works".to_owned(),
            Self::Along => "came along. Nobody wrote down how".to_owned(),
            Self::Old(why) => format!("kept the old version, because {}", because(why)),
            Self::Main(why) => format!("the normal app for now, because {}", because(why)),
            Self::Making => "it is being made".to_owned(),
            Self::Absent => "it was not part of this update".to_owned(),
            Self::Stands(result) => tested(result, doubt).to_owned(),
        }
    }
}

fn the_try(number: u8) -> String {
    let nth = match number {
        1 => "1st",
        2 => "2nd",
        3 => "3rd",
        more => return format!("{more}th try"),
    };
    format!("{nth} try")
}

/// The reasons that its people read too (`frame/news.rs`), and shorter.
fn because(why: WhyNot) -> &'static str {
    match why {
        WhyNot::DidNotWork => "it did not work in our tests",
        WhyNot::LooksDifferent => "a page of it looks different",
        WhyNot::BuiltOnAnother => "it is built on another version that could not come along",
        WhyNot::NotSure => "we could not test it completely",
    }
}

fn tested(result: Outcome, doubt: Option<Doubt>) -> &'static str {
    match result {
        Outcome::Waits => "waits for its test",
        Outcome::Tested => "is being built and tested",
        Outcome::TestedAgain => "the last try did not work, so it is being built again",
        Outcome::Passed => "works",
        Outcome::Differs => match doubt {
            Some(Doubt::Check) => "its check does not show whether it works",
            Some(Doubt::CheckAndPage) => {
                "its check does not show whether it works, and a page looks different"
            }
            Some(Doubt::NobodySaw) => {
                "works in our tests, but nobody has seen all of it with live data"
            }
            Some(Doubt::Page) | None => "works, but a page looks different",
        },
        Outcome::Failed => "does not work",
        Outcome::LeftBehind => "stays behind, because the owner said no",
        Outcome::ParentFailed => "what it is built on does not come along",
        Outcome::Unsure => "the tests did not say whether it works",
    }
}
