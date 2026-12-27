//! The owner at their real pages: requests to them over HTTP, with cookies and forms, and not a owner. They sign in
//! at the app, go over to `manage`, and press what is there. Nothing here calls a part of `control`.

use crate::savers::{NEW, ask, between, now};
use control::frame::{FORM_ID, SIGN_IN};
use control::manage::updates::{
    BEGIN, FINE, FINE_UNSEEN, HAVE_READ, LOOK, NO_PAGE, NOT_FINE, NOT_SHOWN, OR_IN_PIECES, RELEASE,
    UPDATES, VERSION, WHAT_ELSE,
};
use std::collections::BTreeMap;
use std::net::SocketAddr;
use std::time::Duration;
use tokio::time::sleep;

/// More than any of our pages needs.
const MOST_HOPS: usize = 8;

/// One a second.
const MOST_PRESSES: usize = 60;

/// The menu of the class app alone has more. A page that came empty has none.
const FEWEST_WORDS: usize = 10;

/// How many words somebody can read there.
fn words_of(page: &str) -> usize {
    let body = page.split_once("<body").map_or("", |(_, body)| body);
    let texts = body.split('<').filter_map(|one| one.split_once('>'));
    texts.map(|(_, text)| text.split_whitespace().count()).sum()
}

/// A page, and where it came from.
struct Page {
    host: String,
    status: String,
    text: String,
}

impl Page {
    /// The hidden field of the form for this button.
    fn field(&self, action: &str) -> Result<String, String> {
        let form = between(&self.text, &format!("action=\"{action}\""), "</form>");
        let field =
            form.and_then(|form| between(form, &format!("name=\"{FORM_ID}\" value=\""), "\""));
        let field = field.ok_or_else(|| format!("no button for {action}: {}", self.says()))?;
        Ok(format!("{FORM_ID}={field}"))
    }

    fn says(&self) -> String {
        let title = between(&self.text, "<title>", "</title>").unwrap_or("no title");
        format!("{} {title}", self.status)
    }

    fn or_why(self) -> Result<Self, String> {
        if self.status == "200" {
            Ok(self)
        } else {
            Err(self.says())
        }
    }
}

/// Who presses the owner's answer. The pointer is that of `demo/record/update-take.sh`.
#[derive(Clone, Copy)]
pub enum Presses {
    Program,
    Pointer,
}

pub struct Owner {
    server: SocketAddr,
    /// Of each address its own.
    cookies: BTreeMap<String, BTreeMap<String, String>>,
}

impl Owner {
    pub async fn signs_in(server: SocketAddr, name: &str) -> Result<Self, String> {
        let mut owner = Self {
            server,
            cookies: BTreeMap::new(),
        };
        let app = owner.at("app");
        let door = owner.opens(&app, "/").await?.or_why()?;
        let form = format!("{}&person={name}", door.field(SIGN_IN)?);
        owner.sends(&app, SIGN_IN, &form).await?.or_why()?;
        Ok(owner)
    }

    fn at(&self, label: &str) -> String {
        format!("{label}.localhost:{}", self.server.port())
    }

    async fn opens(&mut self, host: &str, path: &str) -> Result<Page, String> {
        self.goes(format!("GET {path}"), host.to_owned(), String::new())
            .await
    }

    async fn sends(&mut self, host: &str, path: &str, form: &str) -> Result<Page, String> {
        self.goes(format!("POST {path}"), host.to_owned(), form.to_owned())
            .await
    }

    /// Presses an answer, and gives how often. While a piece of work runs, our page asks them to try again in a moment.
    async fn presses(&mut self, button: &str, form: &str) -> Result<usize, String> {
        let manage = self.at("manage");
        let mut presses = 1;
        let mut answer = self.sends(&manage, button, form).await?;
        while answer.status == "409" && presses < MOST_PRESSES {
            sleep(Duration::from_secs(1)).await;
            presses += 1;
            answer = self.sends(&manage, button, form).await?;
        }
        answer.or_why()?;
        Ok(presses)
    }

    /// Reads the list of what nobody saw with live data, if the page has one, and presses its only button. Gives a line
    /// for each wish on it. There is no "no" there, so a build with a planted mistake ends the run.
    async fn reads_the_list(
        &mut self,
        updates: &Page,
        mistaken: &[&str],
        presses: Presses,
    ) -> Result<Vec<String>, String> {
        let list = to_read(&updates.text)?;
        if let Some((wish, _)) = list.iter().find(|(wish, _)| mistaken.contains(&&**wish)) {
            return Err(format!(
                "{wish}: a build with the mistake that we planted waits only to be read"
            ));
        }
        if list.is_empty() {
            return Ok(vec![]);
        }
        let done = match presses {
            Presses::Program => {
                let shown = form_of(&updates.text, HAVE_READ).and_then(|form| hidden(form, LIST));
                let shown = shown.ok_or("the list does not say which builds are on it")?;
                let form = format!("{}&{LIST}={}", updates.field(HAVE_READ)?, encoded(shown));
                let times = self.presses(HAVE_READ, &form).await?;
                format!("pressed \"I have read this\" {times} times")
            }
            Presses::Pointer => "left \"I have read this\" to the pointer".to_owned(),
        };
        let line = |(wish, step)| {
            format!("{wish}: ASKED TO READ that nobody saw it with live data ({step}), {done}")
        };
        Ok(list.into_iter().map(line).collect())
    }

    /// How many pairs of pages the question shows. Each of them is opened and looked at.
    async fn sees_the_pairs(&mut self, look: &Page, version: &str) -> Result<usize, String> {
        // What the owner sees in the frames, each from an address of its own: always the page as people have it now,
        // and then the one with the new release.
        let mut shown = Vec::new();
        for frame in look.text.split("<iframe").skip(1) {
            let source =
                between(frame, "src=\"http://", "\"").ok_or("a frame without an address")?;
            let source = source.replace("&amp;", "&");
            let (host, path) = source.split_once('/').ok_or("a frame without a path")?;
            let page = self.opens(host, &format!("/{path}")).await?.or_why()?;
            if page.host == self.at("manage") || words_of(&page.text) < FEWEST_WORDS {
                return Err(format!("{version}: a frame without a page in it"));
            }
            shown.push(page.text);
        }
        // The menu says which release a page is of. If the two were mixed up, the owner would say yes to the wrong one.
        let mut pairs = shown.chunks(2);
        let is_right =
            |pair: &[String]| pair.len() == 2 && !pair[0].contains(NEW) && pair[1].contains(NEW);
        if shown.is_empty() != look.text.contains(NO_PAGE) || !pairs.all(is_right) {
            return Err(format!(
                "{version}: not the page of now and then the new one in each pair"
            ));
        }
        Ok(shown.len() / 2)
    }

    /// Goes where it is sent, until there is a page.
    async fn goes(&mut self, line: String, host: String, form: String) -> Result<Page, String> {
        let (mut line, mut host, mut form) = (line, host, form);
        for _ in 0..MOST_HOPS {
            let jar = self.cookies.entry(host.clone()).or_default();
            let cookies: Vec<_> = jar
                .iter()
                .map(|(name, value)| format!("{name}={value}"))
                .collect();
            let answer = ask(self.server, &line, &host, &cookies.join("; "), &form).await;
            // Every address and its answer, so that nobody has to guess it afterwards (run 9). A code works once.
            let shown = line.split("code=").next().unwrap_or_default();
            let said = answer
                .as_deref()
                .map_or("no answer", |one| one.lines().next().unwrap_or_default());
            eprintln!("{} {host} {shown}: {said}", now());
            let answer = answer.ok_or_else(|| format!("no answer to {line} on {host}"))?;
            let (head, body) = answer.split_once("\r\n\r\n").unwrap_or((&answer, ""));
            for cookie in head
                .lines()
                .filter_map(|one| one.strip_prefix("set-cookie: "))
            {
                let pair = cookie
                    .split(';')
                    .next()
                    .and_then(|pair| pair.split_once('='));
                let Some((name, value)) = pair else { continue };
                if value.is_empty() {
                    jar.remove(name);
                } else {
                    jar.insert(name.to_owned(), value.to_owned());
                }
            }
            let next = head.lines().find_map(|one| one.strip_prefix("location: "));
            let Some(next) = next else {
                return Ok(Page {
                    host,
                    status: head.split(' ').nth(1).unwrap_or("none").to_owned(),
                    text: body.to_owned(),
                });
            };
            let path = match next.strip_prefix("http://") {
                Some(address) => {
                    let (other, path) = address.split_once('/').unwrap_or((address, ""));
                    host = other.to_owned();
                    format!("/{path}")
                }
                None => next.to_owned(),
            };
            line = format!("GET {path}");
            form = String::new();
        }
        Err(format!("sent on {MOST_HOPS} times, at last to {host}"))
    }
}

/// Types the release and presses "Begin". Gives what the owner reads then.
pub async fn begins(server: SocketAddr, name: &str, release: &str) -> Result<String, String> {
    let mut owner = Owner::signs_in(server, name).await?;
    let manage = owner.at("manage");
    let page = owner.opens(&manage, UPDATES).await?.or_why()?;
    let form = format!("{}&{RELEASE}={release}", page.field(BEGIN)?);
    let page = owner.sends(&manage, BEGIN, &form).await?.or_why()?;
    // Without "Begin" on the page that comes, an update is going on.
    if page.field(BEGIN).is_ok() {
        return Err("the page still offers to begin".to_owned());
    }
    Ok(format!("begun: {}", page.says()))
}

/// The places that a yes counts for too, although the owner sees only their names.
fn not_shown(look: &str) -> String {
    let list = look.split_once(&format!("{WHAT_ELSE}</h2>"));
    let list = list.and_then(|(_, rest)| rest.split("</ul>").next());
    let places = list.unwrap_or_default().split("<li>").skip(1);
    let places: Vec<_> = places.filter_map(|one| one.split('<').next()).collect();
    if places.is_empty() {
        "nothing".to_owned()
    } else {
        places.join("; ")
    }
}

/// The row of the update has one word for both, so `evidence/site/fill.py` and `evidence/check-readme` know such a question
/// only by this line, and refuse the run.
fn in_pieces(version: &str, look: &str) -> Option<String> {
    let is_there = look.contains(OR_IN_PIECES);
    is_there.then(|| {
        format!("{version}: LOOKS DIFFERENT OR READS A LIST IN SMALLER PIECES, and our page can't say which")
    })
}

/// The hidden field of `HAVE_READ` with the builds that are on the list: WISH:BUILD, and a space between two.
const LIST: &str = "list";

fn form_of<'a>(page: &'a str, action: &str) -> Option<&'a str> {
    between(page, &format!("action=\"{action}\""), "</form>")
}

fn hidden<'a>(form: &'a str, name: &str) -> Option<&'a str> {
    between(form, &format!("name=\"{name}\" value=\""), "\"")
}

fn encoded(text: &str) -> String {
    text.bytes().map(|byte| format!("%{byte:02X}")).collect()
}

/// The wishes that the button `HAVE_READ` counts for, each with the step that the owner reads about it. Empty if the page
/// does not ask for it. The list above the button has to show these wishes and no others, in this order.
pub fn to_read(page: &str) -> Result<Vec<(String, String)>, String> {
    let Some(form) = form_of(page, HAVE_READ) else {
        return Ok(vec![]);
    };
    let list = hidden(form, LIST).ok_or("the list does not say which builds are on it")?;
    let wishes = list.split_whitespace();
    let wishes: Vec<_> = wishes.filter_map(|one| one.split(':').next()).collect();
    // A person reads what is above the button.
    let above = page.split(&format!("action=\"{HAVE_READ}\"")).next();
    let items = above.unwrap_or_default().split("<li data-wish=\"").skip(1);
    let shown: Vec<_> = items
        .filter_map(|item| {
            let (wish, says) = item.split_once('"')?;
            Some((wish, between(says, CAN_NOT_SEE, "<")?.trim()))
        })
        .collect();
    if wishes.is_empty() || !shown.iter().map(|(wish, _)| wish).eq(&wishes) {
        return Err(format!(
            "\"I have read this\" counts for {wishes:?}, and the owner reads about {shown:?}"
        ));
    }
    let all = shown.iter();
    Ok(all
        .map(|(wish, step)| ((*wish).to_owned(), (*step).to_owned()))
        .collect())
}

/// Before the step where its own check ends.
const CAN_NOT_SEE: &str = "With live data, nobody could do its own check from here on:";

/// Opens each question with its pairs of pages, if it is about pages, and says yes. Gives a line for each, with what
/// was asked: a yes to a check that proves nothing is not a yes to a page that somebody has seen. If the page can't say
/// whether the version looks different or only reads a list in smaller pieces, there is a second line.
///
/// A version in `mistaken` gets a no: its build has a mistake that we planted, and no test has stopped it.
///
/// Before that, it reads the list of what nobody saw with live data, if there is one: that is on the first page.
///
/// `Presses::Pointer`: it looks at the same things in the same way, and leaves each button to somebody at the page.
pub async fn answers(
    server: SocketAddr,
    name: &str,
    mistaken: &[&str],
    presses: Presses,
) -> Result<Vec<String>, String> {
    let mut owner = Owner::signs_in(server, name).await?;
    let manage = owner.at("manage");
    let page = owner.opens(&manage, UPDATES).await?.or_why()?;
    let link = format!("href=\"{LOOK}?{VERSION}=");
    let asked = page.text.split(&link).skip(1);
    let asked: Vec<_> = asked.filter_map(|one| one.split_once('"')).collect();
    let asked: Vec<_> = asked
        .into_iter()
        .map(|(version, _)| version.to_owned())
        .collect();
    let mut lines = owner.reads_the_list(&page, mistaken, presses).await?;
    for version in asked {
        let path = format!("{LOOK}?{VERSION}={version}");
        let look = owner.opens(&manage, &path).await?.or_why()?;
        if look.text.contains(NOT_SHOWN) {
            return Err(format!("{version}: the two pages are not shown"));
        }
        let question = between(&look.text, "<h1>", "</h1>").ok_or("a question without a title")?;
        let pairs = owner.sees_the_pairs(&look, &version).await?;
        let unseen = not_shown(&look.text);
        let (button, said) = if mistaken.contains(&version.as_str()) {
            (
                NOT_FINE,
                "NO, because this build has the mistake that we planted",
            )
        } else if look.field(FINE_UNSEEN).is_ok() {
            (FINE_UNSEEN, "yes, also to what was not shown")
        } else {
            (FINE, "yes")
        };
        let form = format!("{}&{VERSION}={version}", look.field(button)?);
        let done = match presses {
            Presses::Program => {
                let times = owner.presses(button, &form).await?;
                format!("said {said}, pressed {times} times")
            }
            Presses::Pointer => "left the button to the pointer".to_owned(),
        };
        lines.push(format!(
            "{version}: asked \"{question}\", {pairs} pairs of pages with content, {done}, and it counts without being shown for {unseen}"
        ));
        lines.extend(in_pieces(&version, &look.text));
    }
    Ok(lines)
}
