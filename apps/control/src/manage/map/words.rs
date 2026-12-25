//! Everything around the picture, and the same facts in words. Every text that is not ours goes through
//! `escape`. Nobody's name or ID is on this page.

use super::changed::Marks;
use super::meaning::{Kind, Map, Outcome, Parent, Stage, Wish, is_test};
use super::{MAP, TREE, Wanted, picture};
use crate::frame::escape;
use std::collections::BTreeMap;
use yours_core::machine::{MachineRecord, MachineState, Purpose};
use yours_core::ports::platform::Room;
use yours_core::time::{TextTime, Time};
use yours_core::version::{Sharing, UpdateState};
use yours_updates::plan::Doubt;

/// Without the ledger.
pub(super) const NO_MAP: &str = "<h1>The map</h1><p>We can't read our records right now, so there is no map. \
     Please open the page again in a moment, if it doesn't look again by itself.</p>";

/// About a new version, on both pages of the map: `Doubt::NobodySaw`, before the owner has read it.
pub(super) const NOBODY_SAW: &str =
    "works in our tests, but nobody has seen all of it with live data";

const GIB: f64 = (1_u64 << 30) as f64;

pub(super) fn page(map: &Map<'_>, marks: &Marks, wanted: Wanted, now: Time) -> String {
    let update = map
        .update
        .map_or(String::new(), |update| steps(map, update.state));
    format!(
        "{}{}{update}{}{}{}",
        top(wanted, now),
        numbers(map),
        picture::sky(map, marks, wanted.words),
        legend(map.has_next),
        facts(map, wanted.words, now)
    )
}

fn top(wanted: Wanted, now: Time) -> String {
    let time = String::from(TextTime(now));
    let clock = time.get(11..19).unwrap_or_default();
    let to = |path, wanted: Wanted, text| {
        format!("<a href=\"{}\">{text}</a>", escape(&wanted.address(path)))
    };
    let link = |wanted, text| to(MAP, wanted, text);
    let still = Wanted {
        still: !wanted.still,
        ..wanted
    };
    let words = Wanted {
        words: !wanted.words,
        ..wanted
    };
    let (says, still) = match wanted.still {
        true => ("It stands still.", link(still, "Let it go on")),
        false => ("It looks again by itself.", link(still, "Hold still")),
    };
    let words = match wanted.words {
        true => link(words, "Hide the words of the wishes"),
        false => link(words, "Show the words of the wishes"),
    };
    let moves = Wanted {
        still: false,
        ..wanted
    };
    let tree = to(TREE, moves, "The whole life of the app");
    format!(
        "<div class=\"top\"><h1>The map</h1><p class=\"quiet\">As of <time datetime=\"{time}\">{clock} UTC</time>. \
         {says} {still} <span aria-hidden=\"true\">·</span> {words} <span aria-hidden=\"true\">·</span> {tree}</p></div>"
    )
}

fn numbers(map: &Map<'_>) -> String {
    let counts = map.counts;
    let number = |name: &str, number: usize, text: &str| {
        format!(
            "<div class=\"{name}\"><dt>{text}</dt><dd data-number=\"{name}\">{number}</dd></div>"
        )
    };
    let wishes = if map.wishes.len() == 1 {
        "wish"
    } else {
        "wishes"
    };
    let awake = if counts.awake == 1 {
        "machine awake"
    } else {
        "machines awake"
    };
    let mut all = number("wishes", map.wishes.len(), wishes);
    all += &number("awake", counts.awake, awake);
    all += &number("asleep", counts.asleep, "asleep");
    all += &number("moving", counts.moving, "on the way");
    if counts.no_answer > 0 {
        all += &number("no-answer", counts.no_answer, "without an answer");
    }
    if counts.tests > 0 || map.update.is_some() {
        all += &number("tests", counts.tests, "of them in tests");
    }
    format!(
        "<dl class=\"numbers\">{all}{}</dl>",
        memory(map.room.as_ref())
    )
}

/// virtax measures the whole server. We don't measure single machines, so we say nothing about them.
fn memory(room: Option<&Room>) -> String {
    let Some(room) = room else {
        return "<div class=\"memory\" data-number=\"memory\"><dt>memory in use on the server</dt>\
                <dd>unknown</dd></div>"
            .to_owned();
    };
    let total = room.total_bytes as f64 / GIB;
    let used = room.total_bytes.saturating_sub(room.free_bytes) as f64 / GIB;
    let part = if total > 0.0 {
        used / total * 100.0
    } else {
        0.0
    };
    format!(
        "<div class=\"memory\" data-number=\"memory\"><dt>of {total:.1} GiB memory in use on the server</dt>\
         <dd>{used:.1}<svg viewBox=\"0 0 100 4\" preserveAspectRatio=\"none\" aria-hidden=\"true\">\
         <rect class=\"all\" width=\"100\" height=\"4\"/><rect class=\"use\" width=\"{part:.1}\" height=\"4\"/>\
         </svg></dd></div>"
    )
}

const STEPS: [&str; 5] = [
    "Copy the data",
    "Test the new app",
    "Carry each wish over",
    "Get the machines ready",
    "Switch",
];

/// How far the update is.
fn steps(map: &Map<'_>, state: UpdateState) -> String {
    let (step, says) = match state {
        UpdateState::Planned => (0, "It has begun".to_owned()),
        UpdateState::Copied => (1, "On the copy".to_owned()),
        UpdateState::Migrated => (2, carried(map)),
        UpdateState::VersionsTested => (3, "The tests are over".to_owned()),
        UpdateState::Ready => (4, "Everything is ready".to_owned()),
        UpdateState::Switching => (4, "Everybody moves now".to_owned()),
        UpdateState::Done => (4, done(map)),
        UpdateState::Stopped => {
            return "<p class=\"stopped\" data-update>The update was stopped. Nobody was moved, and we clear up \
                    after the tests.</p>"
                .to_owned();
        }
    };
    let is_over = state == UpdateState::Done;
    let steps = (0..).zip(STEPS).map(|(at, name)| {
        let (class, more) = match step.cmp(&at) {
            std::cmp::Ordering::Greater => ("done", ""),
            std::cmp::Ordering::Equal if is_over => ("done last", ""),
            std::cmp::Ordering::Equal => ("now", " aria-current=\"step\""),
            std::cmp::Ordering::Less => ("later", ""),
        };
        let says = if step == at {
            format!(" <b>{}</b>", escape(&says))
        } else {
            String::new()
        };
        format!("<li class=\"{class}\"{more}>{name}{says}</li>")
    });
    format!(
        "<ol class=\"way\" data-update>{}</ol>",
        steps.collect::<String>()
    )
}

fn carried(map: &Map<'_>) -> String {
    if !map.knows_results {
        return "We can't read the results now".to_owned();
    }
    match map.carried() {
        (_, 0) => "Nobody uses a wish".to_owned(),
        (passed, all) => format!("{passed} of {all} work already"),
    }
}

/// Only the live database can say that a release is live.
fn done(map: &Map<'_>) -> String {
    match map.live.filter(|_| map.has_switched()) {
        Some(live) => format!("{live} is live"),
        None => "The switch is done".to_owned(),
    }
}

/// What stands under the live tree and under the new one, as markup.
pub(super) fn captions(map: &Map<'_>) -> (String, Option<String>) {
    let name = |release: &yours_core::ids::ReleaseId| escape(release.as_str());
    let before = map
        .update
        .filter(|update| update.state == UpdateState::Done);
    let now = match (map.live, before) {
        (Some(live), Some(update)) if map.has_switched() => format!(
            "<strong>Live now: {}.</strong> Before: {}.",
            name(live),
            name(&update.from)
        ),
        (Some(live), _) => format!("Live: <strong>{}</strong>", name(live)),
        (None, _) => "Which release is live: <strong>unknown</strong>".to_owned(),
    };
    let next = map.update.filter(|_| map.has_next);
    let next =
        next.map(|update| format!("Tested on a copy: <strong>{}</strong>", name(&update.to)));
    (now, next)
}

fn legend(has_results: bool) -> String {
    let sign = |name: &str, drawn: &str, text: &str| {
        format!(
            "<li data-key=\"{name}\"><svg viewBox=\"-1.5 -1.5 3 3\" class=\"{name}\" aria-hidden=\"true\">\
             {drawn}</svg>{text}</li>"
        )
    };
    let machines = Kind::ALL.map(|(kind, text)| {
        let size = if kind == Kind::NoAnswer { 0.9 } else { 1.0 };
        sign(kind.name(), &kind.draw(0.0, 0.0, size, ""), text)
    });
    let shared = "<circle class=\"ring\" r=\"1.25\"/><circle class=\"dot\" r=\".75\"/>";
    let shared = sign("shared", shared, "shared with others");
    let mut keys = format!("<ul class=\"key\">{}{shared}</ul>", machines.concat());
    if has_results {
        let results = Outcome::ALL.map(|(result, text)| {
            let shape = match result.shape() {
                "" => String::new(),
                shape => format!("<path class=\"shape\" d=\"{shape}\"/>"),
            };
            sign(
                result.name(),
                &format!("<circle class=\"body\" r=\"1\"/>{shape}"),
                text,
            )
        });
        keys += &format!("<ul class=\"key results\">{}</ul>", results.concat());
    }
    format!("<div class=\"keys\">{keys}</div>")
}

/// The same as the picture says, for whoever does not see it.
fn facts(map: &Map<'_>, has_words: bool, now: Time) -> String {
    let mut all = main_app(map, now);
    for wish in &map.wishes {
        all += &fact(wish, has_words, now);
    }
    if !map.others.is_empty() {
        let others = map.others.iter().map(|one| (what(one), *one));
        all += &format!(
            "<li id=\"others\"><strong>Other machines</strong><br><span class=\"quiet\">{}</span></li>",
            machines(others, now)
        );
    }
    format!("<h2>The same in words</h2><ul class=\"facts\">{all}</ul>")
}

fn main_app(map: &Map<'_>, now: Time) -> String {
    let release = match map.live {
        Some(live) => format!("{} is live.", escape(live.as_str())),
        None => "Which release is live is unknown right now.".to_owned(),
    };
    let own = map.main.iter().map(|one| ("machine of the main app", *one));
    let next = map
        .next_main
        .iter()
        .map(|one| ("machine of the new release", *one));
    let databases = map.databases.iter().map(|one| ("database", *one));
    format!(
        "<li id=\"main-app\"><strong>The main app</strong><br><span class=\"quiet\">{release} {}</span></li>",
        machines(own.chain(databases).chain(next), now)
    )
}

fn fact(wish: &Wish<'_>, has_words: bool, now: Time) -> String {
    let number = wish.number;
    let words = match has_words {
        true => {
            let words = escape(&short(wish.row.words.as_str(), 80));
            format!(" <span dir=\"auto\">{words}</span>")
        }
        false => String::new(),
    };
    let on = match wish.parent {
        Parent::Main => "Built on the main app".to_owned(),
        Parent::Wish(parent) => format!("Built on wish {parent}"),
        Parent::Lost => {
            "What it is built on is not on the map, so it stands at the main app".to_owned()
        }
    };
    let shared = match wish.row.sharing {
        Sharing::Shared => ", shared with others",
        Sharing::Private
        | Sharing::Candidate
        | Sharing::InFactory
        | Sharing::FactoryFailed
        | Sharing::WaitingForOwner
        | Sharing::OwnerRefused => "",
    };
    let release = wish
        .row
        .build
        .as_ref()
        .map(|build| escape(build.release.as_str()));
    let release = release.unwrap_or_default();
    let stage = match wish.stage {
        Stage::Making => "It is being made.".to_owned(),
        Stage::Ready => format!("Made for {release}."),
        Stage::CannotStart => {
            format!("Made for {release}. It can't start any more, so its people get the main app.")
        }
        Stage::Ended => "It is over.".to_owned(),
    };
    let own = wish.machines.iter().map(|one| match is_test(one) {
        true => ("machine that tests it", *one),
        false => ("machine", *one),
    });
    let next = wish.next.as_ref().map(|next| {
        let tests = next
            .machines
            .iter()
            .map(|one| ("machine that tests it", *one));
        let tests = if next.machines.is_empty() {
            String::new()
        } else {
            machines(tests, now)
        };
        format!(" <br>{} {tests}", result(next.result, next.doubt))
    });
    format!(
        "<li id=\"wish-{number}\"><strong>Wish {number}</strong>{words}<br><span class=\"quiet\">{on}{shared}. \
         {stage} {}{}</span></li>",
        machines(own, now),
        next.unwrap_or_default()
    )
}

fn result(result: Outcome, doubt: Option<Doubt>) -> String {
    let says = match result {
        Outcome::Waits => "Update: not tested yet.",
        Outcome::Tested => "Update: it is being built and tested.",
        Outcome::TestedAgain => {
            "Update: the last try did not work. It is being built and tested again."
        }
        Outcome::Passed => match doubt {
            // Nobody has shown that it works.
            Some(Doubt::Check | Doubt::CheckAndPage) => {
                "Update: it comes along, because the owner said yes."
            }
            Some(Doubt::Page | Doubt::NobodySaw) | None => "Update: it works with the new release.",
        },
        Outcome::Differs => match doubt {
            Some(Doubt::Check) => {
                "Update: its check does not show whether it works with the new release."
            }
            Some(Doubt::CheckAndPage) => {
                "Update: its check does not show whether it works with the new release, and a page looks different."
            }
            Some(Doubt::NobodySaw) => return format!("Update: it {NOBODY_SAW}."),
            Some(Doubt::Page) | None => {
                "Update: it works with the new release, but a page looks different."
            }
        },
        Outcome::Failed => "Update: it does not work with the new release.",
        Outcome::LeftBehind => "Update: it stays behind, because the owner said no.",
        Outcome::ParentFailed => "Update: what it is built on does not come along.",
        Outcome::Unsure => {
            "Update: the tests did not say whether it works, so it counts as not working."
        }
    };
    says.to_owned()
}

/// A machine that is at no wish and not the main app.
fn what(machine: &MachineRecord) -> &'static str {
    match (&machine.purpose, is_test(machine)) {
        (Purpose::Workspace { .. }, _) => "machine that builds a change",
        (Purpose::Database, _) => "database for tests",
        (Purpose::App(_), true) => "machine for tests",
        (Purpose::App(_), false) => "machine that belongs to nothing on the map",
    }
}

/// `A machine is awake. 2 databases are asleep, last used 14 minutes ago.`
fn machines<'a>(all: impl Iterator<Item = (&'static str, &'a MachineRecord)>, now: Time) -> String {
    let mut groups = BTreeMap::<_, usize>::new();
    for (what, machine) in all {
        *groups.entry((what, how(machine, now))).or_default() += 1;
    }
    if groups.is_empty() {
        return "No machine runs for it.".to_owned();
    }
    let says = groups.iter().map(|((what, (is, are)), count)| match count {
        1 => format!("A {what} {is}."),
        // `machines that test it` and `databases for tests`.
        count => {
            let (first, rest) = what.split_once(' ').unwrap_or((what, ""));
            let rest = rest
                .replace("that tests", "that test")
                .replace("that builds", "that build");
            let rest = rest.replace("that belongs", "that belong");
            format!("{count} {first}s {rest} {are}.").replace("  ", " ")
        }
    });
    says.collect::<Vec<_>>().join(" ")
}

/// For one machine, and for several.
fn how(machine: &MachineRecord, now: Time) -> (String, String) {
    let is = |text: &str| (format!("is {text}"), format!("are {text}"));
    match machine.state {
        MachineState::Starting => is("starting"),
        MachineState::Running => is("awake"),
        MachineState::Draining => is("about to sleep"),
        // Only here: while a machine is awake, the ledger's time is that of an old lease.
        MachineState::Sleeping => is(&format!(
            "asleep, last used {}",
            ago(now.since(machine.last_used))
        )),
        MachineState::Waking => is("waking up"),
        MachineState::Retiring => is("being removed"),
        MachineState::Unknown => ("gives no answer".to_owned(), "give no answer".to_owned()),
        MachineState::Gone => is("gone"),
    }
}

fn ago(seconds: u64) -> String {
    let (count, unit) = match seconds {
        0..60 => return "less than a minute ago".to_owned(),
        60..3_600 => (seconds / 60, "minute"),
        3_600..86_400 => (seconds / 3_600, "hour"),
        _ => (seconds / 86_400, "day"),
    };
    let more = if count == 1 { "" } else { "s" };
    format!("{count} {unit}{more} ago")
}

/// At most so many characters. What is cut off ends with `…`.
pub(super) fn short(text: &str, most: usize) -> String {
    if text.chars().count() <= most {
        return text.to_owned();
    }
    let cut: String = text.chars().take(most.saturating_sub(1)).collect();
    format!("{}…", cut.trim_end())
}
