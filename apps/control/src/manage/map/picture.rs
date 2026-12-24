//! The two trees as SVG. Positions are attributes, because the policy forbids `style` attributes.

use super::changed::Marks;
use super::meaning::{Kind, Map, Outcome, Parent, Stage, Wish, the_main_one};
use super::place::{OUTER, Place, SUN, places};
use super::words::{captions, short};
use crate::frame::escape;
use std::collections::BTreeMap;
use yours_core::ids::ReleaseId;
use yours_core::machine::MachineRecord;
use yours_core::version::Sharing;

/// With more wishes, their words don't fit into the picture.
pub(super) const MOST_WORDS: usize = 12;
/// The smallest circle that a number fits into.
const FITS_A_NUMBER: f64 = 13.0;
/// How many letters of a wish fit into one of its two lines in the picture.
const LINE: usize = 24;

struct Sky<'a> {
    map: &'a Map<'a>,
    marks: &'a Marks,
    places: BTreeMap<u32, Place>,
    has_words: bool,
}

/// `has_words`: the owner wants to see the words of the wishes.
pub(super) fn sky(map: &Map<'_>, marks: &Marks, has_words: bool) -> String {
    let has_words = has_words && map.wishes.len() <= MOST_WORDS;
    let sky = Sky {
        map,
        marks,
        places: places(&map.wishes),
        has_words: has_words && !map.has_next,
    };
    let (now, next) = captions(map);
    let mut html = format!("<div class=\"sky\">{}", sky.now(&now));
    if let Some(next) = next {
        html += &sky.next(&next);
    }
    if has_words && map.has_next {
        html += &beside(map);
    }
    html + "</div>"
}

/// Next to two trees there is no room for words, so they get a list of their own.
fn beside(map: &Map<'_>) -> String {
    let wishes = map.wishes.iter().map(|wish| {
        let (number, words) = (wish.number, escape(&short(wish.row.words.as_str(), 80)));
        format!(
            "<li data-words=\"{number}\"><b>{number}</b> <span dir=\"auto\">{words}</span></li>"
        )
    });
    let wishes: String = wishes.collect();
    format!("<ol class=\"beside\" aria-hidden=\"true\">{wishes}</ol>")
}

impl Sky<'_> {
    fn now(&self, caption: &str) -> String {
        let (map, has_switched) = (self.map, self.map.has_switched());
        let lines: String = self
            .map
            .wishes
            .iter()
            .map(|wish| self.line(wish, ""))
            .collect();
        let wishes: String = self.map.wishes.iter().map(|wish| self.wish(wish)).collect();
        let is_new = if self.marks.has_switched() {
            " data-new"
        } else {
            ""
        };
        let title = if has_switched { "live now" } else { "live" };
        let sun = sun(title, map.live);
        figure(
            "now",
            &format!("{}{is_new}", main_kind(&map.main)),
            &format!("{lines}<circle class=\"halo\" r=\"112\"/>{sun}{wishes}"),
            caption,
        )
    }

    fn next(&self, caption: &str) -> String {
        let map = self.map;
        let all = map
            .wishes
            .iter()
            .filter_map(|wish| Some((wish, wish.next.as_ref()?.result)));
        let lines: String = all
            .clone()
            .map(|(wish, how)| self.line(wish, how.name()))
            .collect();
        let wishes: String = all.map(|(wish, how)| self.tested(wish, how)).collect();
        let sun = sun("next", map.update.map(|update| &update.to));
        let main = main_kind(&map.next_main);
        figure("next", &main, &format!("{lines}{sun}{wishes}"), caption)
    }

    fn place(&self, wish: u32) -> Place {
        let middle = Place {
            angle: 0.0,
            far: 0.0,
            size: SUN,
            is_outer: false,
        };
        self.places.get(&wish).copied().unwrap_or(middle)
    }

    /// From what the wish is built on to the wish.
    fn line(&self, wish: &Wish<'_>, class: &str) -> String {
        let to = self.place(wish.number);
        let from = match wish.parent {
            Parent::Wish(parent) => self.place(parent),
            Parent::Main | Parent::Lost => Place { far: SUN, ..to },
        };
        let half = f64::midpoint(from.far, to.far);
        let (first, second) = (Place { far: half, ..from }, Place { far: half, ..to });
        let lost = if wish.parent == Parent::Lost {
            " lost"
        } else {
            ""
        };
        format!(
            "<path class=\"e {class}{lost}\" d=\"M{:.0} {:.0}C{:.0} {:.0} {:.0} {:.0} {:.0} {:.0}\"/>",
            from.x(),
            from.y(),
            first.x(),
            first.y(),
            second.x(),
            second.y(),
            to.x(),
            to.y()
        )
    }

    /// A wish in the live tree, with its machines and maybe its words.
    fn wish(&self, wish: &Wish<'_>) -> String {
        let (place, number) = (self.place(wish.number), wish.number);
        let stage = match wish.stage {
            Stage::Making => "making",
            Stage::Ready => "ready",
            Stage::CannotStart => "cannot-start",
            Stage::Ended => "ended",
        };
        let kinds = wish.machines.iter().filter_map(|one| Kind::of(one.state));
        let first = kinds.min().map_or("none", Kind::name);
        let ring = match wish.row.sharing {
            Sharing::Shared => format!("<circle class=\"ring\" r=\"{:.1}\"/>", place.size * 1.28),
            Sharing::Private
            | Sharing::Candidate
            | Sharing::InFactory
            | Sharing::FactoryFailed
            | Sharing::WaitingForOwner
            | Sharing::OwnerRefused => String::new(),
        };
        let is_new = self.marks.woke(number);
        let inside = format!(
            "{ring}{}{}{}",
            number_at(number, place, 0.0, 0.0),
            machines(&wish.machines, place),
            self.words(wish, place)
        );
        let what = format!("class=\"n {first}\" data-stage=\"{stage}\"");
        node(wish, place, &what, is_new, &inside)
    }

    /// The same wish in the new tree, with its result.
    fn tested(&self, wish: &Wish<'_>, how: Outcome) -> String {
        let (place, name) = (self.place(wish.number), how.name());
        let shape = match how.shape() {
            "" => String::new(),
            shape => format!(
                "<path class=\"shape\" transform=\"scale({:.1})\" d=\"{shape}\"/>",
                place.size
            ),
        };
        let tests = wish
            .next
            .as_ref()
            .map(|next| machines(&next.machines, place));
        let inside = format!(
            "{shape}{}{}",
            number_at(wish.number, place, 0.0, 0.0),
            tests.unwrap_or_default()
        );
        let what = format!("class=\"n {name}\" data-result=\"{name}\"");
        node(
            wish,
            place,
            &what,
            self.marks.has_result(wish.number),
            &inside,
        )
    }

    /// Outside of the circle, on the side that is away from the middle.
    fn words(&self, wish: &Wish<'_>, place: Place) -> String {
        if !self.has_words {
            return String::new();
        }
        let is_right = place.angle.cos() >= 0.0;
        let (side, anchor) = if is_right {
            (1.0, "start")
        } else {
            (-1.0, "end")
        };
        let away = if wish.machines.is_empty() { 1.0 } else { 2.0 };
        let (x, y) = if place.is_outer {
            let far = place.size * away + 12.0;
            (
                place.angle.cos() * far + side * 8.0,
                place.angle.sin() * far,
            )
        } else {
            (side * (place.size + 10.0), -place.size)
        };
        let lines = two_lines(&short(wish.row.words.as_str(), 80));
        let first = y + 7.0 - 12.0 * (lines.len().max(1) as f64 - 1.0);
        let lines = (0_u8..).zip(&lines).map(|(line, text)| {
            let y = first + 24.0 * f64::from(line);
            format!("<tspan x=\"{x:.0}\" y=\"{y:.0}\">{}</tspan> ", escape(text))
        });
        let lines: String = lines.collect();
        format!(
            "<text class=\"w\" data-words=\"{}\" text-anchor=\"{anchor}\">{lines}</text>",
            wish.number
        )
    }
}

/// `inside` comes after the circle that says how large the wish is.
fn node(wish: &Wish<'_>, place: Place, what: &str, is_new: bool, inside: &str) -> String {
    let parent = match wish.parent {
        Parent::Wish(parent) => parent.to_string(),
        Parent::Main | Parent::Lost => "main".to_owned(),
    };
    format!(
        "<g {what} data-wish=\"{}\" data-parent=\"{parent}\"{} transform=\"translate({:.1} {:.1})\">\
         <circle class=\"body\" r=\"{:.1}\"/>{inside}</g>",
        wish.number,
        if is_new { " data-new" } else { "" },
        place.x(),
        place.y(),
        place.size
    )
}

fn number_at(number: u32, place: Place, x: f64, y: f64) -> String {
    if place.size < FITS_A_NUMBER {
        return String::new();
    }
    let size = place.size * if number < 100 { 0.92 } else { 0.7 };
    let y = y + size * 0.35;
    format!("<text class=\"no\" x=\"{x:.0}\" y=\"{y:.0}\" font-size=\"{size:.0}\">{number}</text>")
}

/// In a row away from the middle. Many of them get smaller, so that they stay in the picture.
fn machines(machines: &[&MachineRecord], place: Place) -> String {
    let kinds: Vec<_> = machines
        .iter()
        .filter_map(|one| Kind::of(one.state))
        .collect();
    let room = 498.0 - OUTER - place.size;
    let count = f64::from(u32::try_from(kinds.len()).unwrap_or(u32::MAX)).max(1.0);
    let size = (place.size * 0.36).max(2.6).min(room / (2.6 * count + 0.6));
    // One that others are built on has a line there, so its machines stand beside it.
    let angle = if place.is_outer {
        place.angle
    } else {
        place.angle + 1.0
    };
    let one = |(at, kind): (u32, &Kind)| {
        let away = place.size + size * (1.9 + 2.6 * f64::from(at));
        let name = format!(" data-machine=\"{}\"", kind.name());
        kind.draw(angle.cos() * away, angle.sin() * away, size, &name)
    };
    (0..).zip(&kinds).map(one).collect()
}

fn main_kind(machines: &[&MachineRecord]) -> String {
    let kind = the_main_one(machines);
    kind.map_or(String::new(), |kind| {
        format!(" data-main=\"{}\"", kind.name())
    })
}

fn sun(title: &str, release: Option<&ReleaseId>) -> String {
    let release = release.map_or("unknown", ReleaseId::as_str);
    let letters = u32::try_from(release.chars().count()).unwrap_or(u32::MAX);
    let size = (250.0 / f64::from(letters.max(1))).min(20.0);
    format!(
        "<g class=\"sun\"><circle class=\"core\" r=\"{SUN}\"/><text y=\"-6\">{title}</text> \
         <text class=\"rel\" y=\"24\" font-size=\"{size:.1}\">{}</text></g>",
        escape(release)
    )
}

/// `caption` is markup.
fn figure(tree: &str, more: &str, inside: &str, caption: &str) -> String {
    format!(
        "<figure class=\"tree {tree}\"><svg viewBox=\"-500 -500 1000 1000\" data-map=\"{tree}\"{more} \
         aria-hidden=\"true\"><circle class=\"orbit\" r=\"{OUTER}\"/>{inside}</svg>\
         <figcaption data-caption=\"{tree}\">{caption}</figcaption></figure>"
    )
}

/// Breaks between two words where it can. What is too long for two lines ends with `…`.
fn two_lines(text: &str) -> Vec<String> {
    let mut lines = vec![String::new()];
    let mut words = text.split_whitespace();
    while let Some(word) = words.next() {
        let is_second = lines.len() == 2;
        let Some(line) = lines.last_mut() else { break };
        let length = line.chars().count() + 1 + word.chars().count();
        if line.is_empty() || length <= LINE {
            if !line.is_empty() {
                line.push(' ');
            }
            line.push_str(word);
        } else if is_second {
            line.push('…');
            break;
        } else {
            lines.push(word.to_owned());
        }
    }
    lines.iter().map(|line| short(line, LINE + 4)).collect()
}
