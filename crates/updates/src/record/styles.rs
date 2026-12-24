//! Which style files a page and a style file name, as a browser finds them.

use yours_core::formats::Route;
use yours_core::ports::guest;
use yours_pages::Page;
use yours_steps::address::destination;

/// A browser uses nothing else as a style file.
pub(super) fn is_used(file: &guest::Page) -> bool {
    let mut headers = file.headers.iter();
    let kind = headers.find(|(name, _)| name.eq_ignore_ascii_case("content-type"));
    let kind = kind.and_then(|(_, kind)| kind.split(';').next());
    let is_css = kind.is_some_and(|kind| kind.trim().eq_ignore_ascii_case("text/css"));
    is_css && (200..=299).contains(&file.status)
}

/// Those that the page links, and those that its `style` elements import.
pub(super) fn of_page(page: &Page, path: &Route) -> Vec<Route> {
    // The first `base` moves all addresses. If it leads out of the app, so do they, unless the browser
    // doesn't take it. So we look at our own addresses then.
    let mut elements = page.elements().iter();
    let base = elements.find_map(|element| {
        let is_base = element.name() == "base";
        element.attribute("href").filter(|_| is_base)
    });
    let base = base.and_then(|base| beside(path, base));
    let base = base.as_ref().unwrap_or(path);
    let mut found = Vec::new();
    for element in page.elements() {
        match element.name() {
            "link" => {
                let kinds = element.attribute("rel").unwrap_or_default();
                let mut kinds = kinds.split_ascii_whitespace();
                if kinds.any(|kind| kind.eq_ignore_ascii_case("stylesheet")) {
                    let address = element.attribute("href");
                    found.extend(address.and_then(|address| beside(base, address)));
                }
            }
            "style" => found.extend(imports(page.text_of(element), base)),
            _ => {}
        }
    }
    found
}

/// Those that this file imports. `path` is where it was in the end.
pub(super) fn of_file(file: &[u8], path: &Route) -> Vec<Route> {
    imports(&String::from_utf8_lossy(file), path)
}

/// Where an address leads. Other than for a link, `..` is allowed here, and a browser resolves it before it
/// asks. `None`: nowhere, or out of the app.
fn beside(from: &Route, address: &str) -> Option<Route> {
    let address = address.trim_matches(|c| c <= ' ');
    let address = address.split('#').next()?;
    let address = address.replace(['\t', '\n', '\r'], "");
    if address.is_empty() {
        return None;
    }
    let (path, query) = address.split_at(address.find('?').unwrap_or(address.len()));
    let path = path.replace('\\', "/");
    let is_elsewhere = path.starts_with("//") || path.split('/').next()?.contains(':');
    if is_elsewhere || path.is_empty() {
        return destination(from, &address).filter(|_| !is_elsewhere);
    }
    let folder = from.as_str().split('?').next()?;
    let folder = folder.get(..folder.rfind('/')?)?;
    let whole = if path.starts_with('/') {
        path
    } else {
        format!("{folder}/{path}")
    };
    let mut parts = Vec::new();
    for part in whole.split('/').skip(1) {
        match &*part.to_ascii_lowercase().replace("%2e", ".") {
            "." => {}
            ".." => {
                parts.pop();
            }
            _ => parts.push(part),
        }
    }
    destination(from, &format!("/{}{query}", parts.join("/")))
}

/// Everything that follows an `@import`, wherever it stands. A browser uses only those at the start, and one
/// too many does no harm.
fn imports(css: &str, from: &Route) -> Vec<Route> {
    // A browser does this before it reads anything.
    let css = css.replace("\r\n", "\n").replace(['\r', '\u{c}'], "\n");
    let mut css = Css { rest: &css };
    let mut found = Vec::new();
    let mut is_import = false;
    while let Some(token) = css.next() {
        is_import = match token {
            Token::At(name) => name.eq_ignore_ascii_case("import"),
            Token::Space => is_import,
            Token::Text(address) => {
                found.extend(beside(from, &address).filter(|_| is_import));
                false
            }
            Token::Other => false,
        };
    }
    found
}

enum Token {
    /// The word after an `@`.
    At(String),
    /// Of a string, or in a `url()`.
    Text(String),
    /// Also a comment.
    Space,
    Other,
}

/// As much of the grammar of CSS as it takes to find an `@import`.
struct Css<'t> {
    rest: &'t str,
}

impl Css<'_> {
    fn next(&mut self) -> Option<Token> {
        if let Some(comment) = self.rest.strip_prefix("/*") {
            self.rest = comment.split_once("*/").map_or("", |(_, rest)| rest);
            return Some(Token::Space);
        }
        let first = self.rest.chars().next()?;
        if first == '\\' || is_of_name(first) {
            let name = self.text(|c| !is_of_name(c));
            if name.eq_ignore_ascii_case("url") && self.rest.starts_with('(') {
                self.skip();
                self.rest = self.rest.trim_start();
                if !self.rest.starts_with(['"', '\'']) {
                    let address = self.text(|c| c == ')');
                    return Some(Token::Text(address.trim_end().to_owned()));
                }
                return self.next();
            }
            return Some(Token::Other);
        }
        self.skip();
        Some(match first {
            '@' => Token::At(self.text(|c| !is_of_name(c))),
            '"' | '\'' => {
                let text = self.text(|c| c == first || c == '\n');
                self.skip();
                Token::Text(text)
            }
            space if space.is_ascii_whitespace() => Token::Space,
            _ => Token::Other,
        })
    }

    fn skip(&mut self) -> Option<char> {
        let mut rest = self.rest.chars();
        let first = rest.next();
        self.rest = rest.as_str();
        first
    }

    /// Up to a character that ends it, with escaped letters as what they mean.
    fn text(&mut self, ends: impl Fn(char) -> bool) -> String {
        let mut text = String::new();
        while let Some(next) = self.rest.chars().next() {
            if next == '\\' {
                self.skip();
                text.extend(self.escaped());
            } else if ends(next) {
                break;
            } else {
                text.push(next);
                self.skip();
            }
        }
        text
    }

    /// What stands after a `\`: up to six digits and one space, or the character itself. At the end of a line
    /// it means nothing.
    fn escaped(&mut self) -> Option<char> {
        let digits = self.rest.chars().take(6);
        let digits = digits.take_while(char::is_ascii_hexdigit).count();
        let Some((code, rest)) = self.rest.split_at_checked(digits).filter(|_| digits > 0) else {
            return self.skip().filter(|c| *c != '\n');
        };
        let space = rest.strip_prefix(|c: char| c.is_ascii_whitespace());
        self.rest = space.unwrap_or(rest);
        let code = u32::from_str_radix(code, 16).ok();
        code.and_then(char::from_u32)
            .filter(|c| *c != '\0')
            .or(Some(char::REPLACEMENT_CHARACTER))
    }
}

fn is_of_name(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '-' | '_') || !c.is_ascii()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(path: &str) -> Route {
        Route::new(path).unwrap()
    }

    /// Whoever hides a file from us could change it and nobody would hear of it.
    #[test]
    fn an_import_cannot_hide() {
        for css in [
            "@import url(/a/*b.css); @import '/two.css';",
            "@import url( /tw\\6f .css );",
            "@import '/two\\\n.css';",
            "\\\n@import '/two.css'",
            "a { b: url('x)') } @import \"/two.css\"",
            "@import '\\/two.css",
            "@import '/x/%2E%2e/two.css'",
            "@import '\\\\two.css'",
            "/**//***/@import/* ; */ '/two.css' /*",
            // Every line end of these ends a string, and none counts after a `\`.
            "@x '\n; @import \"/two.css\";",
            "@x '\r; @import \"/two.css\";",
            "@x '\u{c}; @import \"/two.css\";",
            "@import '/tw\\\r\no.css';",
        ] {
            assert!(imports(css, &at("/")).contains(&at("/two.css")), "{css}");
        }
        for css in [
            "@important '/two.css'",
            "@import ; '/two.css'",
            "/* @import '/two.css'; */",
            "'@import url(/two.css)'",
            "@import '//two.css'",
            "@import 'https:/two.css'",
            "@import ''",
        ] {
            assert_eq!(imports(css, &at("/")), [], "{css}");
        }
    }

    /// The browser asks for this file, and not for `/tw.css`.
    #[test]
    fn a_letter_that_does_not_exist_is_still_in_the_address() {
        for letter in ["0", "d800", "110000"] {
            let css = format!("@import '/tw\\{letter} .css'");
            assert_eq!(imports(&css, &at("/")), [at("/tw%EF%BF%BD.css")]);
        }
    }

    #[test]
    fn an_import_cannot_hide_in_a_style_element() {
        for end in ["\n", "\r", "\r\n", "\u{c}"] {
            let style = format!("<style>@x '{end}; @import \"/two.css\";</style>");
            for html in [format!("<svg>{style}</svg>"), style] {
                let page = yours_pages::read(html.as_bytes()).ok().unwrap();
                assert_eq!(of_page(&page, &at("/")), [at("/two.css")], "{html:?}");
            }
        }
    }

    #[test]
    fn a_base_moves_the_files_of_a_page() {
        for (base, expected) in [
            ("/files/x", "/files/one.css"),
            ("../", "/one.css"),
            ("data:,x", "/pages/one.css"),
        ] {
            let html = format!("<base href=\"{base}\"><link rel=stylesheet href=one.css>");
            let page = yours_pages::read(html.as_bytes()).ok().unwrap();
            assert_eq!(of_page(&page, &at("/pages/x")), [at(expected)], "{base}");
        }
    }
}
