//! One person comes back to their app, and looks for their wish and for their last save.

use crate::savers::{App, Person, ask, is_whole, opens};
use std::net::SocketAddr;
use std::time::Duration;
use tokio::time::{Instant, sleep};

/// Who, the page with their wish, and what only their wish puts there (`golden_2/live/seen.rs` has the same).
const WISHES: [(&str, &str, &str); 4] = [
    ("teacher-1", "/", "Missed deadlines"),
    ("parent-1", "/messages", "Messages to deal with"),
    ("parent-2", "/", "This week"),
    ("pupil-3", "/", "Tasks handed in"),
];
const MESSAGES: &str = "/messages";
/// How `savers.rs` names our page that asks to wait.
const WAIT: &str = "asked-to-wait";
/// Before they load it again.
const PAUSE: Duration = Duration::from_millis(500);

/// What has to be on the page with their messages.
#[derive(Clone, Copy)]
pub enum Save<'a> {
    /// The message with this text.
    There(&'a str),
    /// Not this one, because it was put away, but others.
    Away(&'a str),
}

/// "wish and save", or what was wrong.
pub async fn visit(server: SocketAddr, name: &str, save: Save<'_>, limit: Duration) -> String {
    let Some((_, path, mark)) = WISHES.iter().find(|(who, ..)| *who == name) else {
        return format!("{name} has no wish in this run");
    };
    let mut person = Person {
        name: name.to_owned(),
        server,
        session: None,
    };
    let begun = Instant::now();
    loop {
        let found = match looks(&mut person, path, mark, save).await {
            Ok(found) => found.to_owned(),
            Err(word) => word,
        };
        if !found.starts_with(WAIT) {
            return found;
        }
        if begun.elapsed() >= limit {
            return format!("still {found}");
        }
        sleep(PAUSE).await;
    }
}

/// `Err`: what came in the place of a page.
async fn looks(
    person: &mut Person,
    path: &str,
    mark: &str,
    save: Save<'_>,
) -> Result<&'static str, String> {
    let (app, _) = opens(person).await?;
    if !page(person, &app, path).await?.contains(mark) {
        return Ok("the wish is not there");
    }
    let messages = page(person, &app, MESSAGES).await?;
    // The whole text of a message, so that save-pupil-3-10 is not taken for save-pupil-3-1.
    let has = |text: &str| messages.contains(&format!(">{text}<"));
    Ok(match save {
        Save::There(text) if has(text) => "wish and save",
        Save::There(_) => "the save is not there",
        Save::Away(text) if has(text) => "the message is there again",
        // On a page without any message, nothing would show that this one is away.
        Save::Away(_) if !messages.contains(">save-") => "no message is there",
        Save::Away(_) => "wish and save",
    })
}

async fn page(person: &Person, app: &App, path: &str) -> Result<String, String> {
    let line = format!("GET {path}");
    let page = ask(person.server, &line, &app.host, &app.cookie, "").await;
    let page = page.ok_or("broken no-answer")?;
    is_whole(&page)?;
    Ok(page)
}
