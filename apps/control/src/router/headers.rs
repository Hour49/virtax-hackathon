//! Rebuild both header lists. Nothing supplied by a guest can replace our browser protection.

use super::{OurPage, Router, Show, TO_THE_APP, TO_THE_BROWSER, Typed};
use http::{HeaderMap, HeaderValue, Request, Response, StatusCode, Uri};
use yours_core::ports::guest::{APP_HOST, Page};

pub(super) const HEADER_BYTES: usize = 32 * 1024;
/// The seconds before our page about slow data loads again (starting value). Without an address after it, the
/// browser loads the same page.
const LOADS_AGAIN_AFTER: &str = "2";
/// Room for our own markup around a thousand fields.
const MARKUP_BYTES: usize = 256 * 1024;

#[derive(Debug, thiserror::Error)]
pub(crate) enum Invalid {
    #[error("a required header is missing, repeated or invalid")]
    Header,
    #[error("the request target is invalid")]
    Target,
    #[error("the guest answer is invalid")]
    Answer,
    #[error("a redirect leaves this view")]
    Redirect,
}

pub(crate) fn single<'a>(headers: &'a HeaderMap, name: &str) -> Result<&'a str, Invalid> {
    let mut values = headers.get_all(name).iter();
    let value = values.next().ok_or(Invalid::Header)?;
    if values.next().is_some() {
        return Err(Invalid::Header);
    }
    value.to_str().map_err(|_| Invalid::Header)
}

pub(crate) fn address<B>(request: &Request<B>) -> Result<&str, Invalid> {
    let host = single(request.headers(), "host")?;
    // Only origin-form targets are accepted; proxies cannot introduce a second authority.
    if !is_a_path(request.uri()) {
        return Err(Invalid::Target);
    }
    Ok(host)
}

pub(crate) fn is_a_path(uri: &Uri) -> bool {
    uri.scheme().is_none()
        && uri.authority().is_none()
        && uri.path().starts_with('/')
        && !uri.path().starts_with("//")
}

pub(crate) fn bounded(headers: &HeaderMap) -> bool {
    headers.len() <= 64
        && headers
            .iter()
            .try_fold(0_usize, |size, (name, value)| {
                size.checked_add(name.as_str().len())?
                    .checked_add(value.len())
            })
            .is_some_and(|size| size <= HEADER_BYTES)
}

pub(crate) fn to_app(headers: &HeaderMap) -> Result<Vec<(String, String)>, Invalid> {
    let mut allowed = Vec::new();
    for name in TO_THE_APP {
        if headers.contains_key(name) {
            allowed.push((name.to_owned(), single(headers, name)?.to_owned()));
        }
    }
    Ok(allowed)
}

/// The only kind of body that an app gets.
pub(crate) fn has_a_form(headers: &HeaderMap) -> bool {
    single(headers, "content-type").is_ok_and(|kind| {
        kind.split(';').next().is_some_and(|mime| {
            mime.trim()
                .eq_ignore_ascii_case("application/x-www-form-urlencoded")
        })
    })
}

/// Does the browser want this for a page that it already shows? A page itself has another name here,
/// or none in old browsers.
pub(crate) fn is_part_of_a_page(headers: &HeaderMap) -> bool {
    const PARTS: [&str; 8] = [
        "audio", "font", "image", "manifest", "script", "style", "track", "video",
    ];
    single(headers, "sec-fetch-dest").is_ok_and(|part| PARTS.contains(&part))
}

/// Is this the page in our frame, and not something that a page asks for? A script's own request is none.
/// Old browsers don't say it, and then it counts as the page.
pub(crate) fn is_the_page(headers: &HeaderMap) -> bool {
    !headers.contains_key("sec-fetch-dest")
        || single(headers, "sec-fetch-dest").ok() == Some("iframe")
}

/// Where a redirect goes, as a path on the same address. `from` is what was asked for. Dots stay in
/// the path: the browser takes them out, and cannot leave the address with them.
pub(super) fn same_origin_location(
    value: &str,
    origin: &str,
    from: &Uri,
) -> Result<String, Invalid> {
    // Browsers read a backslash as a slash, and drop tabs and line ends.
    if value.is_empty() || value.bytes().any(|b| b <= b' ' || b == 127 || b == b'\\') {
        return Err(Invalid::Redirect);
    }
    let before_path = value.split(['/', '?', '#']).next().unwrap_or_default();
    let whole = if before_path.contains(':') {
        // Anything with a scheme has to be our own origin, or the name that the app has for itself.
        let own_name = format!("http://{APP_HOST}");
        let rest = [origin, &own_name]
            .into_iter()
            .find_map(|own| value.strip_prefix(own));
        match rest.ok_or(Invalid::Redirect)? {
            "" => "/".to_owned(),
            rest => rest.to_owned(),
        }
    } else if value.starts_with('/') {
        value.to_owned()
    } else if value.starts_with('#') {
        let query = from.query().map(|query| format!("?{query}"));
        format!("{}{}{value}", from.path(), query.unwrap_or_default())
    } else if value.starts_with('?') {
        format!("{}{value}", from.path())
    } else {
        let folder = from
            .path()
            .rsplit_once('/')
            .map_or("", |(folder, _)| folder);
        format!("{folder}/{value}")
    };
    if !whole.starts_with('/') || whole.starts_with("//") {
        return Err(Invalid::Redirect);
    }
    Ok(whole)
}

/// An error of the app is not shown to a person: they get our own page.
pub(super) fn from_app(
    page: Page,
    origin: &str,
    from: &Uri,
    limit: usize,
) -> Result<Response<Vec<u8>>, Invalid> {
    if page.status >= 500 {
        return Err(Invalid::Answer);
    }
    with_errors(page, origin, from, limit)
}

/// The same rules, and an error of the app stays as it is. For a check, which may expect one.
pub(crate) fn with_errors(
    page: Page,
    origin: &str,
    from: &Uri,
    limit: usize,
) -> Result<Response<Vec<u8>>, Invalid> {
    let status = StatusCode::from_u16(page.status).map_err(|_| Invalid::Answer)?;
    if !(200..600).contains(&page.status) || page.body.len() > limit {
        return Err(Invalid::Answer);
    }
    let mut response = Response::new(page.body);
    *response.status_mut() = status;
    let mut size = 0_usize;
    for (name, value) in page.headers {
        size = size.saturating_add(name.len()).saturating_add(value.len());
        if size > HEADER_BYTES {
            return Err(Invalid::Header);
        }
        let name = name.to_ascii_lowercase();
        if !TO_THE_BROWSER.contains(&name.as_str()) {
            continue;
        }
        if response.headers().contains_key(&name) {
            return Err(Invalid::Header);
        }
        let value = if name == "location" {
            same_origin_location(&value, origin, from)?
        } else {
            value
        };
        let value = HeaderValue::from_str(&value).map_err(|_| Invalid::Header)?;
        let name =
            http::header::HeaderName::from_bytes(name.as_bytes()).map_err(|_| Invalid::Header)?;
        response.headers_mut().insert(name, value);
    }
    if status.is_redirection() && !response.headers().contains_key("location") {
        return Err(Invalid::Redirect);
    }
    Ok(response)
}

impl Router {
    pub(super) fn outer_origin(&self, show: Show) -> String {
        let label = match show {
            Show::Current | Show::NormalApp => "app",
            Show::Trial => "try",
        };
        format!("{}://{label}.{}", self.settings.scheme, self.settings.host)
    }

    pub(super) fn protect(
        &self,
        mut response: Response<Vec<u8>>,
        show: Option<Show>,
    ) -> Response<Vec<u8>> {
        // Without a known view, either of our outer pages may be the one around this frame.
        let parent = show.map_or_else(
            || {
                let (app, trial) = (Show::Current, Show::Trial);
                format!("{} {}", self.outer_origin(app), self.outer_origin(trial))
            },
            |show| self.outer_origin(show),
        );
        // Also without the frame around it, for example in a tab of its own.
        let scripts = if self.settings.app_has_scripts {
            "'self' 'unsafe-inline'"
        } else {
            "'none'"
        };
        let policy = format!(
            "default-src 'self'; script-src {scripts}; style-src 'self' 'unsafe-inline'; form-action 'self'; base-uri 'none'; frame-src 'none'; object-src 'none'; worker-src 'none'; frame-ancestors {parent}"
        );
        let policy = HeaderValue::from_str(&policy).unwrap_or_else(|_| HeaderValue::from_static(
            "default-src 'none'; form-action 'none'; base-uri 'none'; worker-src 'none'; frame-ancestors 'none'"));
        let headers = response.headers_mut();
        headers.insert("content-security-policy", policy);
        for (name, value) in [
            ("connection-allowlist", "(response-origin); redirects=allow"),
            // Not `no-referrer`: with that, browsers send `Origin: null` with our own forms too.
            ("referrer-policy", "same-origin"),
            ("cache-control", "no-store"),
            ("x-content-type-options", "nosniff"),
        ] {
            headers.insert(name, HeaderValue::from_static(value));
        }
        response
    }

    /// A form that a browser made becomes at most twice as long when it is escaped. One that becomes much
    /// longer was made to use up our memory while somebody doesn't take the answer.
    pub(super) fn our_page(&self, mut page: OurPage) -> Response<Vec<u8>> {
        let mut html = self.outside.pages.html(&page);
        if html.len() > 2 * self.settings.request_bytes + MARKUP_BYTES {
            page = match page {
                OurPage::SaveUnknown { .. } => OurPage::SaveUnknown {
                    typed: Typed(Vec::new()),
                },
                OurPage::TooManySaves { .. } => OurPage::TooManySaves {
                    typed: Typed(Vec::new()),
                },
                OurPage::NotInATrial { .. } => OurPage::NotInATrial {
                    typed: Typed(Vec::new()),
                },
                OurPage::Refused
                | OurPage::TooLarge
                | OurPage::TooSlow
                | OurPage::NotOpen
                | OurPage::SignedOut { .. }
                | OurPage::Moved
                | OurPage::AfterUpdate { .. }
                | OurPage::Starting { .. }
                | OurPage::Updating { .. }
                | OurPage::Failed { .. }
                | OurPage::SlowData { .. }
                | OurPage::NoSuchPlace
                | OurPage::GivenBack { .. } => OurPage::TooLarge,
            };
            html = self.outside.pages.html(&page);
        }
        let mut response = Response::new(html);
        *response.status_mut() =
            StatusCode::from_u16(page.status()).unwrap_or(StatusCode::BAD_GATEWAY);
        response.headers_mut().insert(
            "content-type",
            HeaderValue::from_static("text/html; charset=utf-8"),
        );
        if page == (OurPage::SlowData { loads_again: true }) {
            let after = HeaderValue::from_static(LOADS_AGAIN_AFTER);
            response.headers_mut().insert("refresh", after);
        }
        response
    }

    pub(super) fn redirect(&self, location: &str) -> Response<Vec<u8>> {
        let Ok(value) = HeaderValue::from_str(location) else {
            return self.our_page(OurPage::Refused);
        };
        let mut response = Response::new(Vec::new());
        *response.status_mut() = StatusCode::SEE_OTHER;
        response.headers_mut().insert("location", value);
        response
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redirects_compare_the_whole_origin_and_reject_browser_normalization() {
        let origin = "https://view.test";
        let from = Uri::from_static("/");
        for bad in [
            "//evil.test",
            "/\\evil.test",
            " /ok",
            "/\t/evil.test",
            "https://view.test.evil/",
            "https://view.test:81/",
            "https://view.test@evil/",
        ] {
            assert!(same_origin_location(bad, origin, &from).is_err(), "{bad}");
        }
        assert_eq!(
            same_origin_location("https://view.test/ok?x=//y#z", origin, &from).unwrap(),
            "/ok?x=//y#z"
        );
        assert_eq!(same_origin_location(origin, origin, &from).unwrap(), "/");
    }

    #[test]
    fn duplicate_allowed_headers_are_ambiguous() {
        let mut headers = HeaderMap::new();
        headers.append("accept", HeaderValue::from_static("text/html"));
        headers.append("accept", HeaderValue::from_static("text/plain"));
        assert!(to_app(&headers).is_err());
    }
}
