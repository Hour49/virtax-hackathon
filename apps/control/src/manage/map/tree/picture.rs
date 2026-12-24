//! The tree as SVG. Positions are attributes, because the policy forbids `style` attributes. Each thing has the
//! class of its level, for `grow`.

use super::ends::ends;
use super::grow::{class, trunk_class};
use super::place::{MOST_WORDS, Places, Sheet, sheets};
use super::way::Way;
use super::{Branch, LevelState, Sign, Tree};
use crate::frame::escape;
use crate::manage::map::meaning::Outcome;
use std::cmp::Reverse;

/// A leaf that begins at 0 and points to the right.
pub(super) const LEAF: &str = "M0 0C4 -7 13 -8 20 0C13 8 4 7 0 0Z";

impl LevelState {
    pub(super) fn name(self) -> &'static str {
        match self {
            Self::Live => "live",
            Self::Past => "past",
            Self::Next => "next",
            Self::Unknown => "unknown",
        }
    }
}

/// Words may reach so far over the edge of a drawing: `style.css` cuts nothing off there, and the page has a margin of
/// about 38. `ends` takes letters for wider than they are: where it says 51 too far, the words of run 8 need 19.
const MARGIN: f64 = 52.0;

/// `has_words`: the owner wants to see the words of the wishes.
pub(super) fn sky(tree: &Tree<'_>, has_words: bool) -> String {
    let sheets = sheets(tree.branches.len()).iter();
    sheets
        .map(|sheet| drawing(tree, *sheet, has_words))
        .collect()
}

fn drawing(tree: &Tree<'_>, sheet: Sheet, has_words: bool) -> String {
    let it = Drawing {
        tree,
        places: Places::of(tree, sheet),
    };
    // The thick ones first, so that they cover nothing.
    let mut order: Vec<_> = tree.branches.iter().collect();
    order.sort_by_key(|one| Reverse(one.people));
    let wood: String = order.iter().map(|one| it.wood(one)).collect();
    let signs: String = order.iter().map(|one| it.branch(one)).collect();
    let dense = if it.places.is_dense { " dense" } else { "" };
    let (ends, reach) = ends(tree, &it.places, has_words);
    // Words that need more than the margin make the drawing wider, on both sides, so the trunk stays in the middle.
    let more = (reach - sheet.wide / 2.0 - MARGIN).ceil().max(0.0);
    format!(
        "<svg class=\"{name}{dense} {}\" data-tree=\"{name}\" viewBox=\"{} 0 {} {}\" aria-hidden=\"true\">\
         {}{wood}{}{signs}{ends}</svg>",
        trunk_class(tree.grown(), tree.levels.len()),
        0.0 - more,
        sheet.wide + 2.0 * more,
        sheet.high,
        it.levels(),
        it.trunk(),
        name = sheet.name,
    )
}

struct Drawing<'a> {
    tree: &'a Tree<'a>,
    places: Places,
}

impl Drawing<'_> {
    /// The ground, and a half circle for each level with its name at both ends.
    fn levels(&self) -> String {
        let ((x, y), (wide, high)) = (self.places.sheet.foot, self.places.sheet.reach);
        let (left, right) = (x - wide * 1.06, x + wide * 1.06);
        let mut html = format!("<path class=\"ground\" d=\"M{left:.0} {y}H{right:.0}\"/>");
        for (at, level) in self.tree.levels.iter().enumerate() {
            let (far, state) = (self.places.far(at), level.state.name());
            let (wide, high) = (wide * far, high * far);
            let names = [x - wide, x + wide].map(|x| self.level_name(at, level, x));
            html += &format!(
                "<g data-level=\"{}\" data-state=\"{state}\"><path class=\"v {state} {}\" \
                 d=\"M{:.1} {y}A{wide:.1} {high:.1} 0 0 1 {:.1} {y}\"/>{}</g>",
                escape(&level.name),
                class(at),
                x - wide,
                x + wide,
                names.concat()
            );
        }
        html
    }

    fn level_name(&self, at: usize, level: &super::Level, x: f64) -> String {
        let (sheet, state) = (&self.places.sheet, level.state.name());
        let (y, letters, grows) = (sheet.foot.1, sheet.letters, class(at));
        let gap = sheet.reach.0 * self.places.gap();
        let is_phone = sheet.name == "narrow";
        // `release-9` and its neighbour need so much, and their numbers alone.
        let has_room = gap > letters * 5.2;
        let name = match level.name.rsplit_once('-') {
            Some((_, short)) if is_phone || !has_room => short,
            _ => level.name.as_str(),
        };
        // If even those would touch, only some have one. The newest level that people use is one of them.
        let step = (letters * 1.4 / gap).ceil().max(1.0) as usize;
        if !at.abs_diff(self.tree.grown()).is_multiple_of(step) {
            return String::new();
        }
        let under = match level.state {
            LevelState::Live if !is_phone => "live",
            LevelState::Next if !is_phone && has_room && !self.tree.may_have_switched => {
                "on a copy"
            }
            LevelState::Live | LevelState::Next | LevelState::Past | LevelState::Unknown => "",
        };
        let mut html = format!(
            "<text class=\"r {state} {grows}\" x=\"{x:.1}\" y=\"{:.1}\" font-size=\"{letters}\">{}</text>",
            y + letters * 1.35,
            escape(name)
        );
        if !under.is_empty() {
            html += &format!(
                "<text class=\"r {grows}\" x=\"{x:.1}\" y=\"{:.1}\" font-size=\"{:.1}\">{under}</text>",
                y + letters * 2.6,
                letters * 0.85
            );
        }
        html
    }

    /// The normal app, with a knot for each release.
    fn trunk(&self) -> String {
        let (places, tree) = (&self.places, self.tree);
        let ((x, y), base) = (places.sheet.foot, self.base());
        let grows = tree.is(tree.top(), LevelState::Next);
        let top = places.up(places.far(tree.grown()));
        let low = places.up(places.first() * 0.6);
        let side = |sign: f64| {
            let at = |part: f64| x + sign * base * part;
            [at(1.5), at(0.7), at(0.62), at(0.5), at(0.2)]
        };
        let ([a, b, c, d, e], [f, g, h, i, j]) = (side(-1.0), side(1.0));
        let (first, second) = (y - 18.0, y - 50.0);
        let mut html = format!(
            "<g class=\"trunk\"><path class=\"wood\" d=\"M{a:.1} {y}C{b:.1} {first} {c:.1} {second} {d:.1} {low:.1}\
             L{e:.1} {top:.1}H{j:.1}L{i:.1} {low:.1}C{h:.1} {second} {g:.1} {first} {f:.1} {y}Z\"/></g>"
        );
        if grows {
            html += &format!(
                "<path class=\"b tested {}\" stroke-width=\"{:.1}\" d=\"M{x} {top:.1}V{:.1}\"/>",
                class(tree.top()),
                base * 0.3,
                places.up(1.0)
            );
        }
        for (at, level) in tree.levels.iter().enumerate() {
            html += &format!(
                "<circle class=\"knot {} {}\" cx=\"{x}\" cy=\"{:.1}\" r=\"{:.1}\"/>",
                level.state.name(),
                class(at),
                places.up(places.far(at)),
                base * 0.42
            );
        }
        html
    }

    /// Half the width of the trunk near the ground.
    fn base(&self) -> f64 {
        match self.places.is_dense {
            true => self.places.sheet.reach.0 / 26.0,
            false => (self.places.sheet.reach.0 / 14.0).min(30.0),
        }
    }

    /// The lines of a branch: from the trunk or its branch to its first sign, and from there to each next one.
    fn wood(&self, one: &Branch<'_>) -> String {
        let Some(first) = one.signs.first() else {
            return String::new();
        };
        let width = self.places.scale.thickness(one.people);
        let mut html = self.first_line(one, first, width);
        for sign in one.signs.iter().skip(1) {
            html += &self.stopped(one.number, sign);
            // The AI begins anew, so its line is cut off from what was there before.
            let cut = match sign.way {
                Way::Ai(_) if !self.places.is_dense => self.places.cut(sign.at, width),
                Way::Ai(_)
                | Way::Made
                | Way::Itself
                | Way::Along
                | Way::Old(_)
                | Way::Main(_)
                | Way::Making
                | Way::Absent
                | Way::Stands(_) => 0.0,
            };
            // Only a whole line can grow: the others have dots of their own.
            let (whole, width) = match (sign.way.is_there(), self.places.is_dense) {
                (true, _) => (" pathLength=\"1\"", width),
                (false, true) => ("", 1.2),
                (false, false) => ("", 2.5),
            };
            let from = self.places.far(sign.at.saturating_sub(1)) + cut;
            html += &format!(
                "<path class=\"b {} {}\"{whole} stroke-width=\"{width:.1}\" d=\"{}\"/>",
                sign.way.class(),
                class(sign.at),
                self.along(one.number, from, self.places.far(sign.at))
            );
        }
        html
    }

    /// Each try that did not pass: a dead twig on the way to this level.
    fn stopped(&self, wish: u32, sign: &Sign) -> String {
        if self.tree.branches.len() > MOST_WORDS {
            return String::new();
        }
        let from = self.places.far(sign.at.saturating_sub(1));
        let (x, y) = self.places.at(wish, from);
        let (to_x, to_y) = self.places.at(wish, from + self.places.gap() * 0.36);
        let size = self.places.sign(sign.at) * 0.55;
        // Left, right, and further to the left, so that the branch itself has room between them.
        let twigs = [-34.0_f64, 34.0, -74.0].iter().take(sign.stopped);
        let twigs = twigs.map(|turn| {
            let (sin, cos) = turn.to_radians().sin_cos();
            let (dx, dy) = (to_x - x, to_y - y);
            let (end_x, end_y) = (x + dx * cos - dy * sin, y + dx * sin + dy * cos);
            format!(
                "<g class=\"failed stopped {}\" data-stopped=\"{wish}\"><path class=\"b failed\" stroke-width=\"2.5\" \
                 d=\"M{x:.1} {y:.1}L{end_x:.1} {end_y:.1}\"/><g transform=\"translate({end_x:.1} {end_y:.1})\">{}</g></g>",
                class(sign.at),
                Way::Stands(Outcome::Failed).draw(size)
            )
        });
        twigs.collect()
    }

    fn first_line(&self, one: &Branch<'_>, first: &Sign, width: f64) -> String {
        let (places, number) = (&self.places, one.number);
        let (x, y) = places.sheet.foot;
        let far = places.far(first.at);
        let end = places.at(number, far);
        let twig_of = one.parent.filter(|parent| places.is_there(*parent));
        let begin = match twig_of {
            Some(parent) => places.at(parent, (far - places.gap() * 0.85).max(0.1)),
            None => {
                let up = places.up(far - places.gap() * 0.9);
                (x, up.max(end.1 + (y - end.1) * 0.12).min(y - 14.0))
            }
        };
        // It arrives in the direction in which it goes on.
        let before = places.at(number, far - 0.02);
        let (dx, dy) = (end.0 - before.0, end.1 - before.1);
        let long = dx.hypot(dy).max(0.001);
        let bow = (end.0 - begin.0).hypot(end.1 - begin.1) * 0.45;
        let (dx, dy) = (dx / long * bow, dy / long * bow);
        let leaves = match twig_of {
            Some(_) => (begin.0 + dx * 0.5, begin.1 + dy * 0.5),
            None => (x + (end.0 - x) * 0.12, begin.1 - bow * 0.55),
        };
        let made = match first.way {
            Way::Making => "making\"",
            Way::Made
            | Way::Itself
            | Way::Ai(_)
            | Way::Along
            | Way::Old(_)
            | Way::Main(_)
            | Way::Absent
            | Way::Stands(_) => "made\" pathLength=\"1\"",
        };
        format!(
            "<path class=\"b {} {made} stroke-width=\"{width:.1}\" d=\"M{:.1} {:.1}C{:.1} {:.1} {:.1} {:.1} \
             {:.1} {:.1}\"/>",
            class(first.at),
            begin.0,
            begin.1,
            leaves.0,
            leaves.1,
            end.0 - dx,
            end.1 - dy,
            end.0,
            end.1
        )
    }

    /// The path of a branch between two levels. It is bent, so it has a few points on the way.
    fn along(&self, wish: u32, from: f64, to: f64) -> String {
        let steps = if self.places.is_dense { 3 } else { 6 };
        let points = (0..=steps).map(|step| {
            let part = f64::from(step) / f64::from(steps);
            let (x, y) = self.places.at(wish, from + (to - from) * part);
            let letter = if step == 0 { "M" } else { "L" };
            format!("{letter}{x:.1} {y:.1}")
        });
        points.collect()
    }

    /// The signs of a branch and its leaves.
    fn branch(&self, one: &Branch<'_>) -> String {
        let signs: String = one.signs.iter().map(|sign| self.sign(one, sign)).collect();
        let people = one.people.map(|many| format!(" data-people=\"{many}\""));
        let parent = one.parent.map(|parent| parent.to_string());
        format!(
            "<g data-branch=\"{}\" data-parent=\"{}\"{} data-width=\"{:.1}\">{signs}{}</g>",
            one.number,
            parent.as_deref().unwrap_or("main"),
            people.unwrap_or_default(),
            self.places.scale.thickness(one.people),
            self.leaves(one)
        )
    }

    fn sign(&self, one: &Branch<'_>, sign: &Sign) -> String {
        let (at, way) = (sign.at, sign.way);
        if way == Way::Absent {
            return String::new();
        }
        let (x, y) = self.places.at(one.number, self.places.far(at));
        let size = self.places.sign(at);
        let (tries, number) = match way {
            Way::Ai(number) => {
                let (y, letters) = (size * 0.48, size * 1.35);
                let text = format!(
                    "<text class=\"t\" y=\"{y:.1}\" font-size=\"{letters:.1}\">{number}</text>"
                );
                let text = if self.places.is_dense {
                    String::new()
                } else {
                    text
                };
                (format!(" data-try=\"{number}\""), text)
            }
            Way::Made
            | Way::Itself
            | Way::Along
            | Way::Old(_)
            | Way::Main(_)
            | Way::Making
            | Way::Absent
            | Way::Stands(_) => (String::new(), String::new()),
        };
        let level = self.tree.levels.get(at);
        format!(
            "<g class=\"{} {}\" data-at=\"{}\" data-way=\"{}\"{tries} data-size=\"{size:.1}\"{} \
             transform=\"translate({x:.1} {y:.1})\">{}{number}</g>",
            way.class(),
            class(at),
            level.map(|level| escape(&level.name)).unwrap_or_default(),
            way.name(),
            if sign.is_new { " data-new" } else { "" },
            way.draw(size)
        )
    }

    /// At the newest build that people use. Nobody is on the level that grows.
    fn leaves(&self, one: &Branch<'_>) -> String {
        let is_used =
            |sign: &&Sign| sign.way.is_there() && !self.tree.is(sign.at, LevelState::Next);
        let used = one.signs.iter().rfind(is_used).or(one.signs.first());
        let Some(used) = used.filter(|_| !one.machines.is_empty()) else {
            return String::new();
        };
        let (x, y) = self.places.at(one.number, self.places.far(used.at));
        let foot = self.places.sheet.foot;
        let outwards = (y - foot.1).atan2(x - foot.0).to_degrees();
        let away = self.places.scale.sign * 1.1;
        let scale = self.places.scale.zoom * 1.05;
        let leaves = one.machines.iter().enumerate().map(|(nth, kind)| {
            // Beside the branch and a little back, one on each side.
            let side = if nth % 2 == 0 { 1.0 } else { -1.0 };
            let turn = outwards + side * (128.0 + 26.0 * (nth / 2) as f64).min(178.0);
            let (dx, dy) = (turn.to_radians().cos() * away, turn.to_radians().sin() * away);
            format!(
                "<path class=\"leaf {name}\" data-machine=\"{name}\" transform=\"translate({:.1} {:.1}) \
                 rotate({turn:.0}) scale({scale:.2})\" d=\"{LEAF}\"/>",
                x + dx,
                y + dy,
                name = kind.name()
            )
        });
        format!(
            "<g class=\"leaves {}\">{}</g>",
            class(used.at),
            leaves.collect::<String>()
        )
    }
}
