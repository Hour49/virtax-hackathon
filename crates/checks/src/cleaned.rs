//! What a browser keeps of the text in an `input`. The rest is neither shown nor sent.

use std::borrow::Cow;
use yours_core::time::TextTime;
use yours_pages::Element;

pub fn cleaned<'t>(field: &Element, text: &'t str) -> Cow<'t, str> {
    let kind = field.attribute("type").unwrap_or_default();
    let fits = match &*kind.to_ascii_lowercase() {
        "hidden" => true,
        "date" => exists(text, "00:00:00"),
        "month" => exists(&format!("{text}-01"), "00:00:00"),
        "week" => is_week(text),
        "time" => is_time(text),
        "datetime-local" => return moment(text).unwrap_or_default().into(),
        "number" => is_number(text),
        // All others are one line of text.
        _ => return text.replace(['\r', '\n'], "").into(),
    };
    if fits { text } else { "" }.into()
}

fn year(text: &str) -> Option<u32> {
    let plain = text.len() >= 4 && text.bytes().all(|byte| byte.is_ascii_digit());
    text.parse().ok().filter(|year| plain && *year > 0)
}

/// Core knows the years 1970 to 9999. The calendar repeats itself after 400 years.
fn exists(date: &str, time: &str) -> bool {
    let moment = date.split_once('-').and_then(|(text, day)| {
        let year = 2000 + year(text)? % 400;
        TextTime::try_from(format!("{year}-{day}T{time}Z")).ok()
    });
    moment.is_some()
}

/// With or without seconds, and with at most three digits after them.
fn is_time(text: &str) -> bool {
    let (whole, part) = text.split_once('.').unwrap_or((text, "0"));
    let seconds = if text.len() == 5 { ":00" } else { "" };
    let is_part = (1..=3).contains(&part.len()) && part.bytes().all(|byte| byte.is_ascii_digit());
    is_part && exists("2000-01-01", &format!("{whole}{seconds}"))
}

/// A browser writes it in one way only: with a `T`, and without zeros at the end.
fn moment(text: &str) -> Option<String> {
    let (date, time) = text.split_once(['T', ' '])?;
    if !exists(date, "00:00:00") || !is_time(time) {
        return None;
    }
    let short = match time.split_once('.') {
        Some(_) => time.trim_end_matches('0').trim_end_matches('.'),
        None => time,
    };
    let no_seconds = short.strip_suffix(":00").filter(|rest| rest.len() == 5);
    Some(format!("{date}T{}", no_seconds.unwrap_or(short)))
}

/// A year has 53 weeks if it starts or ends on a Thursday.
fn is_week(text: &str) -> bool {
    let weeks = |year: u32| {
        let last_day = |year: u32| (year + year / 4 - year / 100 + year / 400) % 7;
        52 + u32::from(last_day(year) == 4 || last_day(year - 1) == 3)
    };
    let week = text.split_once("-W").and_then(|(text, week)| {
        let plain = week.len() == 2 && !week.starts_with('+');
        let number: u32 = week.parse().ok().filter(|_| plain)?;
        Some((1..=weeks(year(text)?)).contains(&number))
    });
    week == Some(true)
}

fn is_number(text: &str) -> bool {
    let number = text.parse::<f64>();
    number.is_ok_and(f64::is_finite) && !text.starts_with('+') && !text.ends_with('.')
}
