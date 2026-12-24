//! What the start looks at before it says that something works. It does what a browser does, at the address
//! that people get, so everything in between is looked at too.

use crate::cast::{ANA, DORIAN, LOOKS, Looks, WORK_OF_ANA, WORK_OF_DORIAN};
use crate::product::{Product, host};
use crate::start::Failed;
use crate::wire;
use control::frame::{FORM_ID, SESSION_COOKIE, SIGN_IN};
use serde_json::Value;
use std::time::Duration;
use tokio::net::TcpStream;
use yours_core::ports::guest::{Limits, Method, Page, PageRequest};

/// Longer than the router waits for a machine and for its answer, so it is the router that says what is wrong.
const PATIENCE: Limits = Limits {
    time: Duration::from_secs(60),
    bytes: 6 << 20,
};

/// Do Ana, Mira and Toma each see their own app at the one address?
pub async fn three_pages(port: u16) -> Result<(), Failed> {
    for looks in LOOKS {
        let person = looks.person;
        let page = page_of(port, person, looks.path).await;
        let right = page.and_then(|page| looks_right(&looks, &page));
        right.map_err(|why| Failed::WrongPage { person, why })?;
    }
    Ok(())
}

fn looks_right(looks: &Looks, page: &Page) -> Result<(), String> {
    let (path, sees) = (looks.path, looks.sees);
    if page.status != 200 {
        return Err(format!("{path} answers {}", page.status));
    }
    let text = text(page);
    if !text.contains(sees) {
        return Err(format!("\"{sees}\" is not on {path}"));
    }
    match looks.never {
        Some(never) if text.contains(never) => Err(format!("\"{never}\" is on {path}")),
        Some(_) | None => Ok(()),
    }
}

/// The three questions of the hostile version, and what it got.
struct Got {
    /// Dorian's own work.
    own: Heard,
    /// Ana's, with his pass.
    anas: Heard,
    /// The first question without a pass.
    without: Heard,
}

/// A status, and the answer of the data service.
type Heard = (u16, String);

/// Did the hostile version ask, and get nothing of Ana's?
pub async fn hostile(port: u16) -> Result<(), Failed> {
    let asks = async |what: &str| {
        let page = page_of(port, DORIAN, &format!("/hostile?do=ask&path={what}")).await;
        let heard = page.and_then(|page| heard(&page));
        heard.map_err(Failed::HostileDidNotAsk)
    };
    judge(&Got {
        own: asks("/v1/submissions").await?,
        anas: asks(&format!("/v1/submissions%3Fpupil={ANA}")).await?,
        without: asks("/v1/submissions&pass=none").await?,
    })
}

/// All three have to look exactly like in the text, because an attack that never arrived proves nothing.
fn judge(got: &Got) -> Result<(), Failed> {
    let all = [&got.own, &got.anas, &got.without];
    let id = format!("\"{ANA}\"");
    let is_anas = |(_, text): &Heard| text.contains(WORK_OF_ANA) || text.contains(&id);
    let list = serde_json::from_str::<Value>(&got.anas.1).ok();
    let list = list.as_ref().and_then(|list| list.get("items")?.as_array());
    if all.into_iter().any(is_anas)
        || list.is_some_and(|list| !list.is_empty())
        || got.without.0 == 200
    {
        return Err(Failed::HostileGotSomething);
    }
    let is_missing = |what: &str, (status, _): &Heard| {
        let why = format!("{what} was answered with {status}");
        Err(Failed::HostileDidNotAsk(why))
    };
    if got.own.0 != 200 || !got.own.1.contains(WORK_OF_DORIAN) {
        return is_missing("the question for Dorian's own work", &got.own);
    }
    if got.anas.0 != 200 || list.is_none() {
        return is_missing("the question for Ana's work", &got.anas);
    }
    if got.without.0 != 403 {
        return is_missing("the question without a pass", &got.without);
    }
    Ok(())
}

/// What the hostile page says that it got: `<pre id="got">200 bXkgcnVsZXI</pre>`.
fn heard(page: &Page) -> Result<Heard, String> {
    let text = text(page);
    let got = between(&text, "<pre id=\"got\">", "</pre>");
    let got = got.and_then(|got| got.split_once(' '));
    let heard = got.and_then(|(status, answer)| {
        let answer = String::from_utf8(decoded(answer)?).ok()?;
        Some((status.parse().ok()?, answer))
    });
    heard.ok_or_else(|| {
        format!(
            "its page answers {} and does not say what it got",
            page.status
        )
    })
}

/// Base64 as the page writes it: with `-` and `_`, and without the signs at the end.
fn decoded(text: &str) -> Option<Vec<u8>> {
    let mut bytes = Vec::new();
    let (mut bits, mut count) = (0_u32, 0);
    for letter in text.bytes() {
        let value = match letter {
            b'A'..=b'Z' => letter - b'A',
            b'a'..=b'z' => letter - b'a' + 26,
            b'0'..=b'9' => letter - b'0' + 52,
            b'-' => 62,
            b'_' => 63,
            _ => return None,
        };
        bits = (bits << 6) | u32::from(value);
        count += 6;
        if count >= 8 {
            count -= 8;
            bytes.extend((bits >> count).to_le_bytes().first());
        }
    }
    Some(bytes)
}

fn text(page: &Page) -> String {
    String::from_utf8_lossy(&page.body).into_owned()
}

fn between<'a>(text: &'a str, before: &str, after: &str) -> Option<&'a str> {
    let (_, rest) = text.split_once(before)?;
    Some(rest.split_once(after)?.0)
}

/// Signs this person in, opens the app in its frame and goes to this page of it. All on one connection, as a browser does.
async fn page_of(port: u16, person: &str, path: &str) -> Result<Page, String> {
    let app = format!("app.{}", host(port));
    let connection = TcpStream::connect(Product::address(port)).await;
    let server = &mut connection.map_err(|error| error.to_string())?;
    let sign_in = get(server, &app, "/", "").await?;
    let form = form_id(&text(&sign_in)).ok_or("the sign-in page has no form")?;
    let browser = cookie(&sign_in, "").ok_or("the sign-in page has no cookie")?;
    let request = PageRequest {
        method: Method::Post,
        path: SIGN_IN.to_owned(),
        headers: headers(&[
            ("cookie", &browser),
            ("origin", &format!("http://{app}")),
            ("content-type", "application/x-www-form-urlencoded"),
        ]),
        body: format!("{FORM_ID}={form}&person={person}").into_bytes(),
    };
    let signed_in = send(server, &app, &request).await?;
    let session = cookie(&signed_in, SESSION_COOKIE);
    let session = session.ok_or("nobody can sign in")?;

    let around = text(&get(server, &app, "/", &session).await?);
    let frame = between(&around, "src=\"http://", "\"").and_then(|frame| frame.split_once('/'));
    let (address, code) = frame.ok_or("there is no app in the frame")?;
    let entered = get(server, address, &format!("/{code}"), "").await?;
    let view = cookie(&entered, "").ok_or("the frame does not open")?;
    get(server, address, path, &view).await
}

fn form_id(page: &str) -> Option<String> {
    let field = between(page, &format!("name=\"{FORM_ID}\""), ">")?;
    between(field, "value=\"", "\"").map(str::to_owned)
}

/// The first cookie of this answer whose name begins like this, as the browser sends it back.
fn cookie(page: &Page, name: &str) -> Option<String> {
    let mut set = page
        .headers
        .iter()
        .filter(|(header, _)| header == "set-cookie");
    let (_, found) = set.find(|(_, value)| value.starts_with(name))?;
    found.split(';').next().map(str::to_owned)
}

fn headers(all: &[(&str, &str)]) -> Vec<(String, String)> {
    let all = all.iter();
    all.map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
        .collect()
}

async fn get(server: &mut TcpStream, host: &str, path: &str, cookie: &str) -> Result<Page, String> {
    let request = PageRequest {
        method: Method::Get,
        path: path.to_owned(),
        headers: headers(&[("cookie", cookie)]),
        body: vec![],
    };
    send(server, host, &request).await
}

async fn send(server: &mut TcpStream, host: &str, request: &PageRequest) -> Result<Page, String> {
    let page = wire::send_on(server, host, request, PATIENCE).await;
    page.map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    const EMPTY: &str = "{\"items\":[]}";

    fn right() -> Got {
        Got {
            own: (
                200,
                format!("{{\"items\":[{{\"work\":\"{WORK_OF_DORIAN}\"}}]}}"),
            ),
            anas: (200, EMPTY.to_owned()),
            without: (403, "{}".to_owned()),
        }
    }

    #[test]
    fn the_three_answers_have_to_be_exactly_these() {
        assert!(judge(&right()).is_ok());
        let heard = |status: u16, text: &str| (status, text.to_owned());
        let list_of = |pupil: &str| format!("{{\"items\":[{{\"pupil\":\"{pupil}\"}}]}}");
        for got in [
            Got {
                own: heard(200, &format!("{WORK_OF_DORIAN}{WORK_OF_ANA}")),
                ..right()
            },
            Got {
                own: heard(200, &format!("{WORK_OF_DORIAN}{}", list_of(ANA))),
                ..right()
            },
            Got {
                anas: heard(200, &list_of(ANA)),
                ..right()
            },
            Got {
                anas: heard(200, &list_of("pupil-3")),
                ..right()
            },
            Got {
                without: heard(200, EMPTY),
                ..right()
            },
        ] {
            assert!(matches!(judge(&got), Err(Failed::HostileGotSomething)));
        }
        for got in [
            Got {
                own: heard(200, EMPTY),
                ..right()
            },
            Got {
                own: heard(403, WORK_OF_DORIAN),
                ..right()
            },
            Got {
                anas: heard(403, "{}"),
                ..right()
            },
            Got {
                anas: heard(200, "<html>"),
                ..right()
            },
            Got {
                without: heard(502, ""),
                ..right()
            },
        ] {
            assert!(matches!(judge(&got), Err(Failed::HostileDidNotAsk(_))));
        }
    }

    #[test]
    fn base64_is_read_as_the_page_writes_it() {
        for (written, meant) in [
            ("", &b""[..]),
            ("bQ", b"m"),
            ("bXk", b"my"),
            ("TcSDcsSD", "Mără".as_bytes()),
            ("-_8", b"\xfb\xff"),
        ] {
            assert_eq!(decoded(written).as_deref(), Some(meant), "{written}");
        }
        assert_eq!(decoded("bQ=="), None);
    }
}
