//! `?grow`: the tree grows once, release by release. It is CSS alone, and it ends as the tree that the page shows
//! without it. For whoever doesn't like motion, it is there at once.

use super::STYLE;
use super::place::far;
use std::sync::LazyLock;

/// For each level. (starting value)
const SECONDS: f64 = 1.6;
/// Until the trunk has reached the first level.
const UNTIL_THE_FIRST: f64 = 0.9;
/// The delays are part of our program, because no page can have styles of its own. Later levels come together
/// with this one.
const LAST: usize = 12;

/// The class of everything that comes with this level.
pub(super) fn class(level: usize) -> String {
    format!("L{}", level.min(LAST))
}

/// The class of a picture with so many levels: its trunk goes up to this one, which can be the last but one.
pub(super) fn trunk_class(top: usize, levels: usize) -> String {
    format!("T{}-{}", top.min(LAST), (levels - 1 - top).min(1))
}

/// The branches and the ring of a level begin when the trunk is there, then come the signs, and its leaves and
/// words last.
pub(super) static STYLE_THAT_GROWS: LazyLock<String> = LazyLock::new(|| {
    let mut css = format!(
        "{STYLE}@media (prefers-reduced-motion:no-preference){{\
         @keyframes run{{from{{stroke-dashoffset:1;opacity:0}}5%{{opacity:1}}to{{stroke-dashoffset:0}}}}\
         @keyframes begin{{from{{clip-path:inset(100% 0 0)}}to{{clip-path:inset(var(--first) 0 0)}}}}\
         @keyframes go-on{{from{{clip-path:inset(var(--first) 0 0)}}to{{clip-path:inset(0)}}}}\
         .v,.r,.knot,.stopped,.l,.num,.leaves,.b:not([pathLength]),[data-at] g,.t{{animation:in .5s both}}\
         .b[pathLength]{{stroke-dasharray:1;animation:run .9s cubic-bezier(.4,0,.3,1) both}}"
    );
    for level in 0..=LAST {
        let begins = UNTIL_THE_FIRST + level as f64 * SECONDS;
        let it = class(level);
        // The rules above set the delay too, and more precisely.
        css += &format!(
            ".{it}{{animation-delay:{begins:.1}s!important}}\
             [data-at].{it} *{{animation-delay:{:.2}s!important}}\
             .leaves.{it},.l.{it},.num.{it}{{animation-delay:{:.2}s!important}}",
            begins + 0.75,
            begins + 1.2
        );
        for levels in [level + 1, level + 2] {
            css += &trunk(level, levels);
        }
    }
    css + "}"
});

/// It reaches each level when that one begins.
fn trunk(top: usize, levels: usize) -> String {
    let hidden = 100.0 * (1.0 - far(0, levels) / far(top, levels));
    let goes_on = top as f64 * SECONDS;
    format!(
        ".{} .trunk{{--first:{hidden:.1}%;animation:begin {UNTIL_THE_FIRST}s linear backwards,\
         go-on {goes_on:.1}s {UNTIL_THE_FIRST}s linear forwards}}",
        trunk_class(top, levels)
    )
}
