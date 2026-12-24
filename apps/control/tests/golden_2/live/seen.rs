//! What people see from outside, through the router, during an update.

use crate::savers::{NEW, Person, append_look, ask, between, is_over, now, write_look};
use crate::wishes::{HANDED_IN, MISSED, PUT_AWAY, WEEK};
use control::frame::{FORM_ID, Pages};
use control::router::{OurPage, OurPages};
use serde_json::json;
use std::fs::OpenOptions;
use std::io::Write;
use std::net::SocketAddr;
use std::time::Duration;
use tokio::time::sleep;
use yours_core::choice::{Notice, WhyNot};

/// Who, their page, and what only their wish puts there. The last one has no wish.
const PEOPLE: [(&str, &str, &str); 5] = [
    (MISSED.author, "/", "Missed deadlines"),
    (PUT_AWAY.author, "/messages", "Messages to deal with"),
    (WEEK.author, "/", "This week"),
    (HANDED_IN.author, "/", "Tasks handed in"),
    ("teacher-2", "/", "Missed deadlines"),
];
/// What our page says around the normal app.
const LEFT_BEHIND: &str = "your version could not come along";
/// Between two pages.
const PAUSE: Duration = Duration::from_millis(500);

fn status(page: &str) -> &str {
    page.split(' ').nth(1).unwrap_or("none")
}

/// An open app: its address, its cookie, and whether our page around it says that the version is gone.
struct App {
    host: String,
    cookie: String,
    left_behind: bool,
}

/// `Err`: what came instead, in one word and its status.
async fn opens(person: &mut Person) -> Result<App, String> {
    if person.session.is_none() {
        person.session = Some(person.sign_in().await.ok_or("no-sign-in none")?);
    }
    let session = person.session.as_deref().unwrap();
    let frame = ask(person.server, "GET /", &person.app(), session, "").await;
    let frame = frame.ok_or("broken no-answer")?;
    let source = between(&frame, "src=\"http://", "\"");
    let source = source.ok_or_else(|| format!("broken no-frame-{}", status(&frame)))?;
    let (host, path) = source.split_once('/').unwrap();
    let entered = ask(person.server, &format!("GET /{path}"), host, "", "").await;
    let entered = entered.ok_or("broken no-answer")?;
    let cookie = between(&entered, "set-cookie: ", ";").ok_or_else(|| instead(&entered))?;
    Ok(App {
        host: host.to_owned(),
        cookie: cookie.to_owned(),
        left_behind: frame.contains(LEFT_BEHIND),
    })
}

/// The titles of our own pages that ask to try again, from `control` itself, and what they ask for.
fn ours() -> Vec<(String, &'static str)> {
    let typed = None;
    // The reason is in the text and not in the title.
    let why = WhyNot::NotSure;
    let mut pages = vec![
        (
            OurPage::Starting {
                typed: typed.clone(),
            },
            "asked-to-wait",
        ),
        (OurPage::Updating { typed }, "asked-to-wait"),
        (OurPage::Moved, "asked-to-open-again"),
    ];
    for notice in [
        Notice::AppUpdated,
        Notice::VersionCameAlong,
        Notice::OldVersionStays(why),
        Notice::VersionLeftBehind(why),
    ] {
        // Not a good page, and not a broken one: whoever had the app open hears it once (spec 03).
        pages.push((OurPage::AfterUpdate { notice }, "told-of-the-update"));
    }
    let title = |page: &OurPage| title(&String::from_utf8(Pages.html(page)).unwrap()).to_owned();
    pages
        .iter()
        .map(|(page, word)| (title(page), *word))
        .collect()
}

fn title(page: &str) -> &str {
    between(page, "<title>", "</title>").unwrap_or("no title")
}

/// A page without the app in it. Some of ours ask to try again, and are no broken page. Of a broken one, its title is
/// written down too.
fn instead(page: &str) -> String {
    let title = title(page);
    match ours().iter().find(|(ours, _)| ours == title) {
        Some((_, word)) => format!("{word} {}", status(page)),
        None => format!("broken {} {title}", status(page)),
    }
}

async fn sees(person: &mut Person, path: &str, mark: &str, file: &str) -> Result<String, String> {
    let app = opens(person).await?;
    let line = format!("GET {path}");
    let asked = now();
    let page = ask(person.server, &line, &app.host, &app.cookie, "").await;
    let page = page.ok_or("broken no-answer")?;
    if path == "/messages" {
        write_look(file, asked, now(), &person.name, &page);
    }
    if status(&page) != "200" {
        return Err(instead(&page));
    }
    // The whole page: a PHP error in the middle ends it early.
    if !page.contains("</html>") || !page.contains("<nav") {
        return Err("broken cut-off".to_owned());
    }
    let release = if page.contains(NEW) { "new" } else { "old" };
    let wish = if page.contains(mark) {
        "with-wish"
    } else {
        "plain"
    };
    let frame = if app.left_behind {
        "says-why"
    } else {
        "says-nothing"
    };
    Ok(format!("page {release}-{wish}-{frame}"))
}

fn person(server: SocketAddr, name: &str) -> Person {
    Person {
        name: name.to_owned(),
        server,
        session: None,
    }
}

/// Lines: when they asked, when they had it, who, and what it was.
pub async fn watch(server: SocketAddr, file: &str) {
    let log = OpenOptions::new().create(true).append(true).open(file);
    let mut log = log.unwrap();
    let mut people = PEOPLE.map(|(name, path, mark)| (person(server, name), path, mark));
    while !is_over(file) {
        for (person, path, mark) in &mut people {
            let begun = now();
            let seen = sees(person, path, mark, file)
                .await
                .unwrap_or_else(|word| word);
            let line = format!("{begun} {} {} {seen}\n", now(), person.name);
            log.write_all(line.as_bytes()).unwrap();
            sleep(PAUSE).await;
        }
    }
}

/// The messages of the parent with the wish: the page, and where to send its forms.
async fn messages(server: SocketAddr) -> (App, String) {
    let mut parent = person(server, PUT_AWAY.author);
    let app = opens(&mut parent).await.unwrap();
    let page = ask(server, "GET /messages", &app.host, &app.cookie, "").await;
    let page = page.unwrap();
    assert_eq!(status(&page), "200", "the messages of {}", PUT_AWAY.author);
    (app, page)
}

/// This person puts the message with this text away. `asked` and `had` are about that request.
fn write_away(file: &str, asked: u128, had: u128, who: &str, text: &str) {
    let away = json!({ "asked": asked, "had": had, "who": who, "away": text });
    append_look(file, &away);
}

/// Presses "Put away" at the message with this text.
pub async fn put_away(server: SocketAddr, file: &str, text: &str) -> &'static str {
    let (app, page) = messages(server).await;
    let wanted = format!("{text}<");
    let item = page.split("<li").find(|item| item.contains(&wanted));
    let Some(item) = item else {
        return "the message is not there";
    };
    let field = |name: &str| between(item, &format!("name=\"{name}\" value=\""), "\"").unwrap();
    let form = format!("{FORM_ID}={}&message={}", field(FORM_ID), field("message"));
    let asked = now();
    let answer = ask(server, "POST /messages", &app.host, &app.cookie, &form).await;
    match answer {
        Some(answer) if status(&answer) == "303" => {
            write_away(file, asked, now(), PUT_AWAY.author, text);
            "put away"
        }
        Some(_) | None => "not put away",
    }
}

/// "away": this message is not on the page, and other messages are.
pub async fn is_away(server: SocketAddr, text: &str) -> &'static str {
    let (_, page) = messages(server).await;
    let has_wish = page.contains("Messages to deal with") && page.contains("Put away");
    match (has_wish, page.contains(&format!("{text}<"))) {
        (true, false) => "away",
        (true, true) => "there again",
        (false, _) => "the wish is not there",
    }
}
