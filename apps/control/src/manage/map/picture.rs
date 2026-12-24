//! The two trees as SVG. Positions are attributes, because the policy forbids `style` attributes.

use super::changed::Marks;
use super::meaning::{Kind, Map, Outcome, Parent, Stage, Wish, the_main_one};
use super::place::{OUTER, Place, SUN, places};
use super::words::{captions, short};
use crate::frame::escape;
use std::collections::BTreeMap;
use std::f64::consts::FRAC_PI_2;
use yours_core::ids::ReleaseId;
use yours_core::machine::MachineRecord;
use yours_core::version::Sharing;

/// With more wishes, their words don't fit into the picture.
pub(super) const MOST_WORDS: usize = 12;
/// From so many on, their lines are thinner. They would cover each other.
const MANY: usize = 60;
/// The smallest circle that a number fits into.
const FITS_A_NUMBER: f64 = 13.0;
/// How many letters of a wish fit into one of its two lines in the picture.
const LINE: usize = 30;
/// The same for a wish that others are built on. It is between the lines of its neighbours.
const INNER_LINE: usize = 18;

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
    let many = if map.wishes.len() >= MANY {
        " many"
    } else {
        ""
    };
    let mut html = format!("<div class=\"sky{many}\">{}", sky.now(&now));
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
            depth: 0,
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
        // Nobody could read a number on a cross or a bar, so it stands beside them.
        let (x, y) = match how {
            Outcome::Failed | Outcome::LeftBehind | Outcome::ParentFailed => {
                let far = place.size * 1.7;
                (place.angle.cos() * far, place.angle.sin() * far)
            }
            Outcome::Waits
            | Outcome::Tested
            | Outcome::TestedAgain
            | Outcome::Passed
            | Outcome::Differs
            | Outcome::Unsure => (0.0, 0.0),
        };
        let tests = wish
            .next
            .as_ref()
            .map(|next| machines(&next.machines, place));
        let inside = format!(
            "{shape}{}{}",
            number_at(wish.number, place, x, y),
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

    /// Further out than the wish and its machines. A wish that others are built on has lines on both sides, so
    /// its words stand beside them.
    fn words(&self, wish: &Wish<'_>, place: Place) -> String {
        if !self.has_words {
            return String::new();
        }
        let reach = reach(place, wish.machines.len());
        let (angle, far) = match (place.is_outer, place.depth % 2) {
            (true, _) => (place.angle, reach + 14.0),
            // Its machines are on the other side.
            (false, 1) => (place.angle - FRAC_PI_2, place.size + 16.0),
            // One further out would run into the words of the one before it.
            (false, _) => (place.angle + FRAC_PI_2, reach + 12.0),
        };
        let (mut x, mut y) = (angle.cos() * far, angle.sin() * far);
        if place.is_outer && angle.cos().abs() < 0.5 {
            // At the top and at the bottom there is no room further out, so they stand beside the machines.
            let beside = reach * angle.cos().abs() + place.size * 0.36 + 10.0;
            x = beside.copysign(angle.cos());
            y = angle.sin() * (place.size + 14.0);
        }
        let anchor = match angle.cos() {
            right if right > 0.25 => "start",
            left if left < -0.25 => "end",
            _ if place.is_outer && angle.cos() >= 0.0 => "start",
            _ if place.is_outer => "end",
            _ => "middle",
        };
        let most = if place.is_outer { LINE } else { INNER_LINE };
        let lines = two_lines(&short(wish.row.words.as_str(), 80), most);
        // Two lines stand around the middle, or on the side that is away from the circle.
        let more = 24.0 * f64::from(u8::from(lines.len() > 1));
        let first = y + 7.0 - more * (1.0 - angle.sin()) / 2.0;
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

/// How large a machine is. Many of them get smaller, so that they stay in the picture.
fn machine_size(place: Place, count: usize) -> f64 {
    let room = 498.0 - OUTER - place.size;
    (place.size * 0.36)
        .max(2.6)
        .min(room / (2.6 * small(count) + 0.6))
}

/// From the middle of the wish to the end of its last machine.
fn reach(place: Place, count: usize) -> f64 {
    match count {
        0 => place.size,
        count => place.size + machine_size(place, count) * (0.3 + 2.6 * small(count)),
    }
}

fn small(count: usize) -> f64 {
    f64::from(u32::try_from(count).unwrap_or(u32::MAX))
}

/// In a row away from the middle.
fn machines(machines: &[&MachineRecord], place: Place) -> String {
    let kinds = machines.iter().filter_map(|one| Kind::of(one.state));
    let kinds: Vec<_> = kinds.collect();
    let size = machine_size(place, kinds.len());
    // One that others are built on has a line there, so its machines stand beside it.
    let angle = if place.is_outer {
        place.angle
    } else {
        place.angle + FRAC_PI_2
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
    let size = (225.0 / f64::from(letters.max(1))).min(23.0);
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

/// One line if it fits. Otherwise it breaks where both are about as long. What is still too long ends with `…`.
fn two_lines(text: &str, most: usize) -> Vec<String> {
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let length = |text: &str| text.chars().count();
    if length(&text) <= most {
        return vec![text];
    }
    let breaks = text
        .match_indices(' ')
        .filter_map(|(at, _)| Some((text.get(..at)?, text.get(at + 1..)?)));
    // The first line may be a bit longer than the second one.
    let best = breaks.min_by_key(|(first, second)| length(first).abs_diff(length(second) + 1));
    match best {
        Some((first, second)) => vec![short(first, most), short(second, most)],
        None => vec![short(&text, most)],
    }
}
