//! Where everything stands. Each level is a half circle around the foot of the trunk, the newest one outside,
//! and each branch goes outwards from one to the next.

use super::{Branch, Tree};
use std::collections::BTreeMap;

/// With more wishes than this, there is no room for anything beside a branch but its signs.
pub(super) const MANY: usize = 40;
/// Up to so many, each branch says beside its end how it came through, and has room for the tries that did not pass.
pub(super) const MOST_WORDS: usize = 12;
/// Up to so many are drawn larger. We film this one, and thin lines in a wide picture would look like a mistake.
const FEW: usize = 4;

/// One drawing for one size of screen. CSS chooses one of them.
#[derive(Debug, Clone, Copy)]
pub(super) struct Sheet {
    pub name: &'static str,
    pub wide: f64,
    pub high: f64,
    /// The foot of the trunk.
    pub foot: (f64, f64),
    /// How far the outer level is from it, to each side and up.
    pub reach: (f64, f64),
    /// The size of the letters for the releases.
    pub letters: f64,
    /// Is there room for words at the ends of the branches?
    pub has_words: bool,
}

const WIDE: Sheet = Sheet {
    name: "wide",
    wide: 1820.0,
    high: 860.0,
    foot: (910.0, 802.0),
    reach: (640.0, 690.0),
    letters: 16.0,
    has_words: true,
};
/// Beside this one there is a list.
const DENSE: Sheet = Sheet {
    name: "wide",
    wide: 1460.0,
    high: 790.0,
    foot: (730.0, 738.0),
    reach: (690.0, 720.0),
    letters: 15.0,
    has_words: false,
};
const MIDDLE: Sheet = Sheet {
    name: "middle",
    wide: 1200.0,
    high: 660.0,
    foot: (600.0, 618.0),
    reach: (392.0, 500.0),
    letters: 13.5,
    has_words: true,
};
const NARROW: Sheet = Sheet {
    name: "narrow",
    wide: 720.0,
    high: 480.0,
    foot: (360.0, 430.0),
    reach: (312.0, 372.0),
    letters: 24.0,
    has_words: false,
};

pub(super) fn sheets(wishes: usize) -> &'static [Sheet] {
    match wishes {
        many if many > MANY => &[DENSE, NARROW],
        _ => &[WIDE, MIDDLE, NARROW],
    }
}

/// How large things are on a sheet.
#[derive(Debug, Clone, Copy)]
pub(super) struct Scale {
    /// Half the width of a sign on the outer level.
    pub sign: f64,
    /// For words and leaves.
    pub zoom: f64,
    pub is_few: bool,
    /// The thickness of a branch that one person uses, and how much each step adds.
    line: (f64, f64),
}

impl Scale {
    fn of(sheet: &Sheet, wishes: usize) -> Self {
        let is_middle = sheet.name == MIDDLE.name;
        match wishes {
            many if many > MANY => Self {
                sign: 4.4,
                zoom: 0.4,
                is_few: false,
                line: (1.6, 0.9),
            },
            few if few <= FEW => Self {
                sign: 17.0,
                zoom: if is_middle { 1.15 } else { 1.45 },
                is_few: true,
                line: (8.0, 2.4),
            },
            _ => Self {
                sign: 11.0,
                zoom: if is_middle { 0.9 } else { 1.0 },
                is_few: false,
                line: (3.5, 2.4),
            },
        }
    }

    /// By the root of the number, so that 50 people don't cover their neighbours, and never much wider than a
    /// sign. Nobody is not invisible, and what we don't know looks like one person.
    pub fn thickness(self, people: Option<usize>) -> f64 {
        let (one, more) = self.line;
        let others = people.unwrap_or(1).saturating_sub(1) as f64;
        (one + others.sqrt() * more).min(self.sign * 2.2)
    }
}

/// Where a level is, if there are so many: 0 at the foot of the trunk, 1 outside.
pub(super) fn far(level: usize, levels: usize) -> f64 {
    match levels {
        0 | 1 => 1.0,
        _ => first(levels) + (1.0 - first(levels)) * level as f64 / (levels - 1) as f64,
    }
}

/// The oldest of them. With only one after it, it stands in the middle.
fn first(levels: usize) -> f64 {
    if levels > 2 { 0.3 } else { 0.52 }
}

pub(super) struct Places {
    pub sheet: Sheet,
    pub scale: Scale,
    pub is_dense: bool,
    /// How many levels there are.
    levels: usize,
    /// Where each branch ends, by its number: 0 is on the right, 90 on top, 180 on the left.
    tips: BTreeMap<u32, f64>,
}

impl Places {
    pub fn of(tree: &Tree<'_>, sheet: Sheet) -> Self {
        let wishes = tree.branches.len();
        Self {
            sheet,
            scale: Scale::of(&sheet, wishes),
            is_dense: wishes > MANY,
            levels: tree.levels.len(),
            tips: tips(&tree.branches, &sheet),
        }
    }

    /// How far out a level is, from 0 to 1.
    pub fn far(&self, level: usize) -> f64 {
        far(level, self.levels)
    }

    /// The oldest level.
    pub fn first(&self) -> f64 {
        first(self.levels)
    }

    /// From one level to the next.
    pub fn gap(&self) -> f64 {
        match self.levels {
            0 | 1 => 0.5,
            levels => (1.0 - first(levels)) / (levels - 1) as f64,
        }
    }

    /// How large a sign is on this level. Those inside have less room.
    pub fn sign(&self, level: usize) -> f64 {
        self.scale.sign * (0.8 + 0.2 * self.far(level))
    }

    /// Where the AI begins anew on the way to this level: so far from the one before. The gap has to be seen
    /// between the sign there and the round end of the new line.
    pub fn cut(&self, level: usize, thickness: f64) -> f64 {
        let sign = self.sign(level.saturating_sub(1));
        let hidden = (sign + thickness / 2.0 + 8.0) / self.sheet.reach.0;
        hidden.max(self.gap() * 0.16).min(self.gap() * 0.5)
    }

    /// The angle at the end of a branch.
    pub fn tip(&self, wish: u32) -> f64 {
        self.tips.get(&wish).copied().unwrap_or(90.0)
    }

    pub fn is_there(&self, wish: u32) -> bool {
        self.tips.contains_key(&wish)
    }

    /// Where a branch is, so far out. Branches bend outwards a little, like those of a tree.
    pub fn at(&self, wish: u32, far: f64) -> (f64, f64) {
        let angle = 90.0 + (self.tip(wish) - 90.0) * (0.74 + 0.26 * far);
        let angle = angle.to_radians();
        let ((x, y), (wide, high)) = (self.sheet.foot, self.sheet.reach);
        (x + wide * far * angle.cos(), y - high * far * angle.sin())
    }

    /// So far up the trunk.
    pub fn up(&self, far: f64) -> f64 {
        self.sheet.foot.1 - self.sheet.reach.1 * far
    }
}

/// The oldest wishes stand lowest, half of them on each side. A twig stands next to its branch, the newest one
/// closest, so that no two lines cross.
fn tips(branches: &[Branch<'_>], sheet: &Sheet) -> BTreeMap<u32, f64> {
    let mut twigs = BTreeMap::<Option<u32>, Vec<u32>>::new();
    for one in branches {
        let is_there = |parent: &u32| branches.iter().any(|one| one.number == *parent);
        let parent = one.parent.filter(is_there);
        twigs.entry(parent).or_default().push(one.number);
    }
    let of = |one| twigs.get(&one).map(Vec::as_slice).unwrap_or_default();
    let (mut left, mut right) = (vec![], vec![]);
    for one in of(None) {
        let side = if left.len() > right.len() {
            &mut right
        } else {
            &mut left
        };
        let mut open = vec![*one];
        while let Some(one) = open.pop() {
            side.push(one);
            open.extend(of(Some(one)));
        }
    }
    let angles = |side: Vec<u32>| {
        let (low, high) = match side.len() {
            0 | 1 => (42.0, 42.0),
            2 | 3 => (28.0, 66.0),
            _ if branches.len() > MANY => (5.0, 87.0),
            _ if sheet.name == MIDDLE.name => (5.0, 77.0),
            _ => (5.0, 79.0),
        };
        let step = (high - low) / (side.len().max(2) - 1) as f64;
        let all = side.into_iter().enumerate();
        all.map(move |(at, one)| (one, low + step * at as f64))
    };
    let left = angles(left).map(|(one, angle)| (one, 180.0 - angle));
    left.chain(angles(right)).collect()
}
