//! What the test of a wish can't tell, as places that a person can look at. A pupil can't judge a piece of
//! code, but can look at a page.

use std::collections::BTreeSet;
use yours_core::formats::change::{Block, Change};
use yours_wishes::accept::Trying;

/// Both lists are text and not markup. They are empty if the test noticed every part of the change.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Unsure {
    /// Where to look, such as "the new page". Each place once, in the order of the parts.
    pub places: Vec<String>,
    /// How we know it, for whoever asks: whole sentences with the parts, counted from 1, and their files.
    pub parts: Vec<String>,
}

/// Every part that `trying` names, with the file that it has in `change`, the one of the version's build. That
/// is a part that the test didn't notice, one that doesn't fit without it, or one that we didn't try. None is
/// left out: a part that `change` doesn't have could be anything, so it is something that every page shares.
pub fn unsure(change: &Change, trying: &Trying) -> Unsure {
    let mut unsure = Unsure::default();
    let mut all = Numbers::new();
    for missed in &trying.not_noticed {
        let parts: Numbers = [missed.block].iter().chain(&missed.with).copied().collect();
        let without = named(change, &parts);
        let sentence = format!("It still passed without {without}.");
        unsure.parts.push(sentence);
        all.extend(parts);
    }
    let not_tried: Numbers = trying.not_looked_at.iter().copied().collect();
    if !not_tried.is_empty() {
        let without = named(change, &not_tried);
        let sentence = format!("We didn't try it without {without}.");
        unsure.parts.push(sentence);
        all.extend(not_tried);
    }
    for number in all {
        let place = place(change, number);
        if !unsure.places.contains(&place) {
            unsure.places.push(place);
        }
    }
    unsure
}

/// Parts of a change, counted from 1, each once and in order.
type Numbers = BTreeSet<u8>;

fn file(change: &Change, number: u8) -> Option<&str> {
    let at = usize::from(number).checked_sub(1)?;
    let (Block::New { file, .. } | Block::Edit { file, .. }) = change.as_slice().get(at)?;
    Some(file.as_str())
}

/// `parts 5, 6 and 7 (lib/dates.php, pages/messages.php)`
fn named(change: &Change, parts: &Numbers) -> String {
    let numbers: Vec<String> = parts.iter().map(u8::to_string).collect();
    let numbers = match numbers.split_last() {
        Some((last, before)) if !before.is_empty() => {
            format!("parts {} and {last}", before.join(", "))
        }
        _ => format!("part {}", numbers.concat()),
    };
    let mut files = Vec::new();
    for file in parts.iter().filter_map(|number| file(change, *number)) {
        if !files.contains(&file) {
            files.push(file);
        }
    }
    if files.is_empty() {
        numbers
    } else {
        format!("{numbers} ({})", files.join(", "))
    }
}

fn place(change: &Change, number: u8) -> String {
    let Some(file) = file(change, number) else {
        return SHARED.to_owned();
    };
    if file.ends_with(".css") {
        return "how it looks: colours, sizes and spaces".to_owned();
    }
    let Some(page) = file.strip_prefix(PAGES) else {
        return SHARED.to_owned();
    };
    let new = new_pages(change);
    if new.contains(file) {
        // Whoever reads "the new page" looks at one of them, and it could be the wrong one.
        let page = if new.len() == 1 { "page" } else { "pages" };
        return format!("the new {page}");
    }
    let name = match page {
        "home.php" => return "the start page".to_owned(),
        "assignment.php" => return "the page of an assignment".to_owned(),
        "assignments.php" => "Assignments",
        "new-assignment.php" => "New assignment",
        "submissions.php" => "Submissions",
        "messages.php" => "Messages",
        // A page of an earlier wish. We know no other name of it.
        _ => {
            let name = page.rsplit('/').next().unwrap_or(page);
            name.rsplit_once('.').map_or(name, |(name, _)| name)
        }
    };
    format!("the page \"{name}\"")
}

const PAGES: &str = "pages/";
const SHARED: &str = "something that every page shares";

/// The pages that the change makes, also if a later part changes them again.
fn new_pages(change: &Change) -> BTreeSet<&str> {
    let made = change.as_slice().iter().filter_map(|part| match part {
        Block::New { file, .. } => Some(file.as_str()),
        Block::Edit { .. } => None,
    });
    made.filter(|file| file.starts_with(PAGES) && !file.ends_with(".css"))
        .collect()
}

#[cfg(test)]
mod tests;
