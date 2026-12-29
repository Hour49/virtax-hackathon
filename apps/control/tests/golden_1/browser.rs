//! A browser in front of the whole program. It keeps the cookies of each address, follows redirects, opens the
//! frame in our page, and presses only what stands on the page it was given. So no test here sends a form that
//! nobody gets.

use crate::shell::{Street, status};
use scraper::{ElementRef, Html, Selector};
use std::collections::BTreeMap;

const SCHEME: &str = "http://";

#[derive(Debug, Clone)]
pub struct Page {
    pub status: u16,
    /// Host and port.
    pub host: String,
    pub path: String,
    /// After so many seconds the browser loads it again.
    pub again_after: Option<u64>,
    pub policy: String,
    pub html: String,
}

fn select(what: &str) -> Selector {
    Selector::parse(what).unwrap()
}

/// As a person reads it.
fn text_of(element: ElementRef<'_>) -> String {
    let words: Vec<_> = element.text().flat_map(str::split_whitespace).collect();
    words.join(" ")
}

fn only<T>(mut found: Vec<T>, what: &str, page: &Page) -> T {
    assert_eq!(found.len(), 1, "{what} on {}: {}", page.path, page.text());
    found.remove(0)
}

impl Page {
    fn read(host: String, path: String, answer: &str) -> Self {
        let (head, html) = answer.split_once("\r\n\r\n").unwrap();
        let header = |name: &str| {
            let lines = head.lines().filter_map(|line| line.split_once(": "));
            let mut found = lines.filter(|(known, _)| known.eq_ignore_ascii_case(name));
            found.next().map(|(_, value)| value.to_owned())
        };
        Self {
            status: status(answer).parse().unwrap(),
            host,
            path,
            again_after: header("refresh").map(|seconds| seconds.parse().unwrap()),
            policy: header("content-security-policy").unwrap_or_default(),
            html: html.to_owned(),
        }
    }

    /// The whole page as a person reads it.
    pub fn text(&self) -> String {
        let page = Html::parse_document(&self.html);
        page.select(&select("body")).map(text_of).collect()
    }

    pub fn heading(&self) -> String {
        let page = Html::parse_document(&self.html);
        let found = page.select(&select("h1")).map(text_of).collect();
        only(found, "the heading", self)
    }

    pub fn has_link(&self, text: &str) -> bool {
        let page = Html::parse_document(&self.html);
        page.select(&select("a[href]")).any(|a| text_of(a) == text)
    }

    /// Where the links with this text lead. A page may have the same one twice, but not two different ones.
    pub fn link(&self, text: &str) -> String {
        let page = Html::parse_document(&self.html);
        let all = select("a[href]");
        let links = page.select(&all).filter(|link| text_of(*link) == text);
        let mut found: Vec<_> = links
            .map(|link| link.attr("href").unwrap().to_owned())
            .collect();
        found.dedup();
        only(found, text, self)
    }

    /// The address of the app in our page. Our own policy has to allow it, or a browser shows nothing.
    pub fn frame(&self) -> String {
        let page = Html::parse_document(&self.html);
        let all = select("iframe");
        let frames = page.select(&all);
        let found = frames.map(|frame| frame.attr("src").unwrap().to_owned());
        let source = only(found.collect(), "the frame", self);
        let (host, _) = split(&source, &self.host);
        let allowed = format!("frame-src {SCHEME}{host}");
        assert!(self.policy.contains(&allowed), "{}", self.policy);
        source
    }

    /// The form of the only button with these words on it, as the browser would send it: its action and its
    /// fields. `typed` is put into fields that the form has.
    pub fn form(&self, button: &str, typed: &[(&str, &str)]) -> (String, Vec<(String, String)>) {
        let page = Html::parse_document(&self.html);
        let (forms, buttons) = (select("form[method=\"post\"]"), select("button"));
        let inputs = select("input, textarea");
        let all = page.select(&forms).flat_map(|form| {
            let found = form.select(&buttons).filter(|b| text_of(*b) == button);
            found.map(move |button| (form, button)).collect::<Vec<_>>()
        });
        let (form, pressed) = only(all.collect(), button, self);
        let fields = form.select(&inputs);
        let mut fields: Vec<_> = fields
            .map(|field| {
                let name = field.attr("name").unwrap().to_owned();
                let value = field.attr("value").map(str::to_owned);
                (name, value.unwrap_or_else(|| field.text().collect()))
            })
            .collect();
        for (name, text) in typed {
            let field = fields.iter_mut().find(|(known, _)| known == name);
            let (_, value) = field.unwrap_or_else(|| panic!("no field {name}: {}", self.text()));
            (*text).clone_into(value);
        }
        if let Some(name) = pressed.attr("name") {
            let value = pressed.attr("value").unwrap_or_default();
            fields.push((name.to_owned(), value.to_owned()));
        }
        (form.attr("action").unwrap().to_owned(), fields)
    }
}

/// Host and path of an address, seen from a page on `here`.
fn split(address: &str, here: &str) -> (String, String) {
    let Some(rest) = address.strip_prefix(SCHEME) else {
        assert!(address.starts_with('/'), "{address}");
        return (here.to_owned(), address.to_owned());
    };
    let (host, path) = rest.split_once('/').unwrap_or((rest, ""));
    (host.to_owned(), format!("/{path}"))
}

/// Somebody's own. Two people never share one here.
pub struct Browser {
    street: Street,
    cookies: BTreeMap<String, BTreeMap<String, String>>,
}

impl Browser {
    pub fn new(street: Street) -> Self {
        let cookies = BTreeMap::new();
        Self { street, cookies }
    }

    /// Types this address, or follows it.
    pub async fn opens(&mut self, address: &str) -> Page {
        self.goes(address, "", None).await
    }

    pub async fn follows(&mut self, page: &Page, link: &str) -> Page {
        self.goes(&page.link(link), &page.host, None).await
    }

    /// What our page has in its frame.
    pub async fn looks_into(&mut self, page: &Page) -> Page {
        self.opens(&page.frame()).await
    }

    pub async fn presses(&mut self, page: &Page, button: &str, typed: &[(&str, &str)]) -> Page {
        let (action, fields) = page.form(button, typed);
        self.sends(page, &action, &fields).await
    }

    /// This form, as if it stood on this page.
    pub async fn sends(&mut self, page: &Page, action: &str, form: &[(String, String)]) -> Page {
        let sent = Some((page, form));
        self.goes(action, &page.host, sent).await
    }

    async fn goes(
        &mut self,
        to: &str,
        here: &str,
        form: Option<(&Page, &[(String, String)])>,
    ) -> Page {
        let mut form = form;
        // Our own `form-action 'self'` holds for a redirect after the form, too. A browser stops there
        // without a word.
        let stays = form.filter(|(page, _)| page.policy.contains("form-action 'self'"));
        let stays = stays.map(|(page, _)| page.host.clone());
        let (mut host, mut path) = split(to, here);
        for _ in 0..8 {
            let answer = self.asks(&host, &path, form.take()).await;
            let (head, _) = answer.split_once("\r\n\r\n").unwrap();
            let mut location = None;
            for (name, value) in head.lines().filter_map(|line| line.split_once(": ")) {
                match name {
                    "set-cookie" => self.keeps(&host, value),
                    "location" => location = Some(value.to_owned()),
                    _ => {}
                }
            }
            let Some(location) = location else {
                return Page::read(host, path, &answer);
            };
            assert_eq!(status(&answer), "303", "{answer}");
            (host, path) = split(&location, &host);
            if let Some(stays) = &stays {
                assert_eq!(*stays, host, "a browser stops before {location}");
            }
        }
        panic!("too many redirects, the last one to {host}{path}");
    }

    async fn asks(
        &self,
        host: &str,
        path: &str,
        form: Option<(&Page, &[(String, String)])>,
    ) -> String {
        let jar = self.cookies.get(host).into_iter().flatten();
        let cookies: Vec<_> = jar.map(|(name, value)| format!("{name}={value}")).collect();
        let mut head = format!("Host: {host}\r\nConnection: close\r\n");
        if !cookies.is_empty() {
            head += &format!("Cookie: {}\r\n", cookies.join("; "));
        }
        let ask = match form {
            None => format!("GET {path} HTTP/1.1\r\n{head}\r\n"),
            Some((page, fields)) => {
                let fields = fields.iter();
                let fields =
                    fields.map(|(name, value)| format!("{}={}", encoded(name), encoded(value)));
                let body = fields.collect::<Vec<_>>().join("&");
                format!(
                    "POST {path} HTTP/1.1\r\n{head}Origin: {SCHEME}{}\r\n\
                     Content-Type: application/x-www-form-urlencoded\r\nContent-Length: {}\r\n\r\n{body}",
                    page.host,
                    body.len()
                )
            }
        };
        self.street.ask(ask.as_bytes()).await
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

fn encoded(text: &str) -> String {
    text.bytes().map(|byte| format!("%{byte:02X}")).collect()
}
