//! What people see from outside, through the router, during an update.

use crate::savers::{
    App, NEW, Person, append, ask, between, is_over, is_whole, now, opens, status, write_look,
};
use crate::wishes::{HANDED_IN, MISSED, PUT_AWAY, WEEK};
use control::frame::FORM_ID;
use serde_json::json;
use std::fs::OpenOptions;
use std::io::Write;
use std::net::SocketAddr;
use std::path::Path;
use std::time::Duration;
use tokio::time::sleep;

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

async fn sees(person: &mut Person, path: &str, mark: &str, file: &str) -> Result<String, String> {
    let (app, around) = opens(person).await?;
    let line = format!("GET {path}");
    let asked = now();
    let page = ask(person.server, &line, &app.host, &app.cookie, "").await;
    let page = page.ok_or("broken no-answer")?;
    if path == "/messages" {
        write_look(file, asked, now(), &person.name, &page);
    }
    is_whole(&page)?;
    let release = if page.contains(NEW) { "new" } else { "old" };
    let wish = if page.contains(mark) {
        "with-wish"
    } else {
        "plain"
    };
    let frame = if around.contains(LEFT_BEHIND) {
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

/// Where the wish of these two is a page of its own: on their first page is only the link to it.
const OWN_PAGE: [(&str, &str); 2] = [
    (MISSED.author, "/missed-deadlines"),
    (WEEK.author, "/this-week"),
];

/// Keeps the page of each of the five, and the style sheet that it asks for: PERSON-WHEN.html and .css. Gives a line
/// for each: "kept" and which page it was, or what came instead of the page or its style sheet.
pub async fn shows(server: SocketAddr, folder: &Path, when: &str) -> Vec<String> {
    let mut lines = Vec::new();
    for (name, path, _) in PEOPLE {
        match page_and_style(server, name, path).await {
            Ok((path, files)) => {
                lines.push(format!("kept {name} {path}"));
                for (end, text) in files {
                    std::fs::write(folder.join(format!("{name}-{when}.{end}")), text).unwrap();
                }
            }
            Err(why) => lines.push(format!("NOT kept {name}: {why}")),
        }
    }
    lines
}

async fn page_and_style(
    server: SocketAddr,
    name: &str,
    path: &str,
) -> Result<(String, [(&'static str, String); 2]), String> {
    let (app, _) = opens(&mut person(server, name)).await?;
    let get = async |path: &str| {
        let answer = ask(server, &format!("GET {path}"), &app.host, &app.cookie, "").await;
        answer.ok_or("broken no-answer")
    };
    let body = |answer: &str| answer.split_once("\r\n\r\n").unwrap().1.to_owned();
    let mut path = path;
    let mut page = get(path).await?;
    is_whole(&page)?;
    // Whoever is back on the normal app has no such page and no link to it.
    let own = OWN_PAGE.iter().find(|(person, _)| *person == name);
    if let Some((_, own)) = own.filter(|(_, own)| page.contains(&format!("href=\"{own}\""))) {
        path = own;
        page = get(path).await?;
        is_whole(&page).map_err(|word| format!("{path}: {word}"))?;
    }
    let link = between(&page, "<link rel=\"stylesheet\" href=\"", "\"").ok_or("no style sheet")?;
    let style = get(link).await?;
    if status(&style) != "200" || !style.to_lowercase().contains("content-type: text/css") {
        return Err(format!("{link}: broken {}", status(&style)));
    }
    let files = [("html", body(&page)), ("css", body(&style))];
    Ok((path.to_owned(), files))
}

/// The messages of the parent with the wish: the page, and where to send its forms.
async fn messages(server: SocketAddr) -> (App, String) {
    let mut parent = person(server, PUT_AWAY.author);
    let (app, _) = opens(&mut parent).await.unwrap();
    let page = ask(server, "GET /messages", &app.host, &app.cookie, "").await;
    let page = page.unwrap();
    assert_eq!(status(&page), "200", "the messages of {}", PUT_AWAY.author);
    (app, page)
}

/// This person puts the message with this text away. `asked` and `had` are about that request.
fn write_away(file: &str, asked: u128, had: u128, who: &str, text: &str) {
    let away = json!({ "asked": asked, "had": had, "who": who, "away": text });
    append(file, "looks", &away.to_string());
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
    // Whatever the answer is, and also if none came: the message can be away from now on.
    write_away(file, asked, now(), PUT_AWAY.author, text);
    match answer {
        Some(answer) if status(&answer) == "303" => "put away",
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
