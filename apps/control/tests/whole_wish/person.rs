//! A person with a browser. It keeps the cookies of each address, follows redirects, and presses only what stands on
//! the page before.

use scraper::{ElementRef, Html, Selector};
use std::collections::BTreeMap;
use std::net::SocketAddr;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

const SCHEME: &str = "http://";

#[derive(Debug, Clone)]
pub struct Page {
    pub status: u16,
    /// Host and port.
    host: String,
    html: String,
}

fn select(what: &str) -> Selector {
    Selector::parse(what).unwrap()
}

/// As a person reads it.
fn text_of(element: ElementRef<'_>) -> String {
    let words: Vec<_> = element.text().flat_map(str::split_whitespace).collect();
    words.join(" ")
}

/// The whole page as a person reads it.
pub fn words_of(html: &str) -> String {
    let page = Html::parse_document(html);
    page.select(&select("body")).map(text_of).collect()
}

impl Page {
    pub fn text(&self) -> String {
        words_of(&self.html)
    }

    pub fn texts(&self, what: &str) -> Vec<String> {
        let page = Html::parse_document(&self.html);
        page.select(&select(what)).map(text_of).collect()
    }

    /// Without the pages of the app that have none, there is always one.
    pub fn heading(&self) -> String {
        let mut all = self.texts("h1").into_iter();
        all.next()
            .unwrap_or_else(|| panic!("no heading: {}", self.text()))
    }

    pub fn has_link(&self, text: &str) -> bool {
        self.texts("a[href]").iter().any(|link| link == text)
    }

    fn link(&self, text: &str) -> String {
        let page = Html::parse_document(&self.html);
        let all = select("a[href]");
        let mut links = page.select(&all).filter(|link| text_of(*link) == text);
        let link = links.next();
        let link = link.unwrap_or_else(|| panic!("no link {text:?}: {}", self.text()));
        link.attr("href").unwrap().to_owned()
    }

    /// What stands under this title.
    pub fn section(&self, title: &str) -> String {
        let page = Html::parse_document(&self.html);
        let (sections, titles) = (select("section"), select("h2"));
        let mut all = page.select(&sections);
        let has_it = |one: &ElementRef<'_>| one.select(&titles).any(|its| text_of(its) == title);
        let section = all.find(has_it);
        text_of(section.unwrap_or_else(|| panic!("no section {title:?}: {}", self.text())))
    }

    fn frame(&self) -> String {
        let page = Html::parse_document(&self.html);
        let frame = page.select(&select("iframe")).next();
        let frame = frame.unwrap_or_else(|| panic!("no frame: {}", self.text()));
        frame.attr("src").unwrap().to_owned()
    }

    /// The form with this button, as a browser sends it. `typed` has the name of a field and what the person types
    /// there, or the words that they choose.
    fn form(&self, button: &str, typed: &[(&str, &str)]) -> (String, String) {
        let page = Html::parse_document(&self.html);
        let (forms, buttons) = (select("form[method=\"post\"]"), select("button"));
        let pressed = page.select(&forms).find_map(|form| {
            let button = form.select(&buttons).find(|one| {
                let words = text_of(*one);
                words == button || one.attr("value") == Some(button)
            });
            button.map(|button| (form, button))
        });
        let (form, button) =
            pressed.unwrap_or_else(|| panic!("no button {button:?}: {}", self.text()));
        let mut fields: Vec<(&str, &str)> = Vec::new();
        for field in form.select(&select("input, textarea, select")) {
            let name = field.attr("name").unwrap();
            let theirs = typed.iter().find(|(its, _)| *its == name);
            let theirs = theirs.map(|(_, words)| *words);
            let value = match field.value().name() {
                "input" => theirs.or(field.attr("value")).unwrap_or_default(),
                "textarea" => theirs.unwrap(),
                _ => {
                    let options = select("option");
                    let mut options = field.select(&options);
                    let chosen = options.find(|one| Some(text_of(*one).as_str()) == theirs);
                    chosen.unwrap().attr("value").unwrap()
                }
            };
            fields.push((name, value));
        }
        if let Some(name) = button.attr("name") {
            fields.push((name, button.attr("value").unwrap_or_default()));
        }
        let fields = fields.into_iter();
        let fields = fields.map(|(name, value)| format!("{}={}", encoded(name), encoded(value)));
        let body = fields.collect::<Vec<_>>().join("&");
        (form.attr("action").unwrap().to_owned(), body)
    }
}

fn encoded(text: &str) -> String {
    text.bytes().map(|byte| format!("%{byte:02X}")).collect()
}

/// Host and path of an address, seen from a page on `here`.
fn split(address: &str, here: &str) -> (String, String) {
    let Some(rest) = address.strip_prefix(SCHEME) else {
        return (here.to_owned(), address.to_owned());
    };
    let (host, path) = rest.split_once('/').unwrap_or((rest, ""));
    (host.to_owned(), format!("/{path}"))
}

#[derive(Clone)]
pub struct Person {
    address: SocketAddr,
    cookies: BTreeMap<String, BTreeMap<String, String>>,
}

impl Person {
    pub async fn signs_in(id: &'static str, address: SocketAddr) -> Self {
        let cookies = BTreeMap::new();
        let mut person = Self { address, cookies };
        let page = person.opens_ours().await;
        // The button has the person's ID as its value.
        person.presses(&page, id, &[]).await;
        person
    }

    fn app(&self) -> String {
        format!("{SCHEME}app.localhost:{}/", self.address.port())
    }

    /// Our page with the app in its frame.
    pub async fn opens_ours(&mut self) -> Page {
        let app = self.app();
        self.goes(&app, "", None).await
    }

    /// The app that they have.
    pub async fn opens_the_app(&mut self) -> Page {
        let ours = self.opens_ours().await;
        self.looks_into(&ours).await
    }

    pub async fn looks_into(&mut self, page: &Page) -> Page {
        self.goes(&page.frame(), &page.host, None).await
    }

    pub async fn follows(&mut self, page: &Page, link: &str) -> Page {
        self.goes(&page.link(link), &page.host, None).await
    }

    /// Another page at the address of this one, as somebody types it.
    pub async fn opens(&mut self, page: &Page, path: &str) -> Page {
        self.goes(path, &page.host, None).await
    }

    pub async fn loads_again(&mut self, page: &Page) -> Page {
        self.goes("/", &page.host, None).await
    }

    pub async fn presses(&mut self, page: &Page, button: &str, typed: &[(&str, &str)]) -> Page {
        let (action, body) = page.form(button, typed);
        self.goes(&action, &page.host, Some(&body)).await
    }

    async fn goes(&mut self, to: &str, here: &str, form: Option<&str>) -> Page {
        let (mut form, (mut host, mut path)) = (form, split(to, here));
        for _ in 0..8 {
            let answer = self.asks(&host, &path, form.take()).await;
            let (head, html) = answer.split_once("\r\n\r\n").unwrap();
            let mut location = None;
            for (name, value) in head.lines().filter_map(|line| line.split_once(": ")) {
                match name.to_lowercase().as_str() {
                    "set-cookie" => self.keeps(&host, value),
                    "location" => location = Some(value.to_owned()),
                    _ => {}
                }
            }
            let Some(location) = location else {
                let status = head.split(' ').nth(1).unwrap().parse().unwrap();
                return Page {
                    status,
                    host,
                    html: html.to_owned(),
                };
            };
            (host, path) = split(&location, &host);
        }
        panic!("too many redirects, the last one to {host}{path}")
    }

    async fn asks(&self, host: &str, path: &str, form: Option<&str>) -> String {
        let jar = self.cookies.get(host).into_iter().flatten();
        let cookies: Vec<_> = jar.map(|(name, value)| format!("{name}={value}")).collect();
        let method = if form.is_some() { "POST" } else { "GET" };
        let body = form.unwrap_or_default();
        let request = format!(
            "{method} {path} HTTP/1.1\r\nHost: {host}\r\nOrigin: {SCHEME}{host}\r\nCookie: {}\r\n\
             Content-Type: application/x-www-form-urlencoded\r\nContent-Length: {}\r\n\
             Connection: close\r\n\r\n{body}",
            cookies.join("; "),
            body.len()
        );
        let mut browser = TcpStream::connect(self.address).await.unwrap();
        browser.write_all(request.as_bytes()).await.unwrap();
        let mut answer = String::new();
        browser.read_to_string(&mut answer).await.unwrap();
        answer
    }

    fn keeps(&mut self, host: &str, cookie: &str) {
        let mut parts = cookie.split(';').map(str::trim);
        let (name, value) = parts.next().unwrap().split_once('=').unwrap();
        let jar = self.cookies.entry(host.to_owned()).or_default();
        if parts.any(|part| part.eq_ignore_ascii_case("max-age=0")) {
            jar.remove(name);
        } else {
            jar.insert(name.to_owned(), value.to_owned());
        }
    }
}
