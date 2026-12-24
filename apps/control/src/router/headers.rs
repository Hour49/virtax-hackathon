//! Rebuild both header lists. Nothing supplied by a guest can replace our browser protection.

use super::{OurPage, Router, Show, TO_THE_APP, TO_THE_BROWSER};
use http::{HeaderMap, HeaderValue, Request, Response, StatusCode};
use yours_core::ports::guest::Page;

pub(super) const HEADER_BYTES: usize = 32 * 1024;

#[derive(Debug, thiserror::Error)]
pub(super) enum Invalid {
    #[error("a required header is missing, repeated or invalid")]
    Header,
    #[error("the request target is invalid")]
    Target,
    #[error("the guest answer is invalid")]
    Answer,
    #[error("a redirect leaves this view")]
    Redirect,
}

pub(super) fn single<'a>(headers: &'a HeaderMap, name: &str) -> Result<&'a str, Invalid> {
    let mut values = headers.get_all(name).iter();
    let value = values.next().ok_or(Invalid::Header)?;
    if values.next().is_some() {
        return Err(Invalid::Header);
    }
    value.to_str().map_err(|_| Invalid::Header)
}

pub(super) fn address<B>(request: &Request<B>) -> Result<&str, Invalid> {
    let host = single(request.headers(), "host")?;
    // Only origin-form targets are accepted; proxies cannot introduce a second authority.
    let uri = request.uri();
    if uri.scheme().is_some()
        || uri.authority().is_some()
        || !uri.path().starts_with('/')
        || uri.path().starts_with("//")
    {
        return Err(Invalid::Target);
    }
    Ok(host)
}

pub(super) fn bounded(headers: &HeaderMap) -> bool {
    headers.len() <= 64
        && headers
            .iter()
            .try_fold(0_usize, |size, (name, value)| {
                size.checked_add(name.as_str().len())?
                    .checked_add(value.len())
            })
            .is_some_and(|size| size <= HEADER_BYTES)
}

pub(super) fn to_app(headers: &HeaderMap) -> Result<Vec<(String, String)>, Invalid> {
    let mut allowed = Vec::new();
    for name in TO_THE_APP {
        if headers.contains_key(name) {
            allowed.push((name.to_owned(), single(headers, name)?.to_owned()));
        }
    }
    Ok(allowed)
}

pub(super) fn same_origin_location<'a>(value: &'a str, origin: &str) -> Result<&'a str, Invalid> {
    if value.is_empty() || value.bytes().any(|b| b <= b' ' || b == 127 || b == b'\\') {
        return Err(Invalid::Redirect);
    }
    let path = if value.starts_with('/') {
        value
    } else {
        let rest = value.strip_prefix(origin).ok_or(Invalid::Redirect)?;
        if rest.is_empty() { "/" } else { rest }
    };
    if !path.starts_with('/') || path.starts_with("//") {
        return Err(Invalid::Redirect);
    }
    Ok(path)
}

pub(super) fn from_app(
    page: Page,
    origin: &str,
    limit: usize,
) -> Result<Response<Vec<u8>>, Invalid> {
    let status = StatusCode::from_u16(page.status).map_err(|_| Invalid::Answer)?;
    if !(200..500).contains(&page.status) || page.body.len() > limit {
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
            same_origin_location(&value, origin)?
        } else {
            &value
        };
        let value = HeaderValue::from_str(value).map_err(|_| Invalid::Header)?;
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
        let parent = show.map_or_else(|| "'none'".to_owned(), |show| self.outer_origin(show));
        let policy = format!(
            "default-src 'self'; script-src 'self' 'unsafe-inline'; style-src 'self' 'unsafe-inline'; form-action 'self'; base-uri 'none'; frame-src 'none'; object-src 'none'; worker-src 'none'; frame-ancestors {parent}"
        );
        let policy = HeaderValue::from_str(&policy).unwrap_or_else(|_| HeaderValue::from_static(
            "default-src 'none'; form-action 'none'; base-uri 'none'; worker-src 'none'; frame-ancestors 'none'"));
        let headers = response.headers_mut();
        headers.insert("content-security-policy", policy);
        for (name, value) in [
            ("connection-allowlist", "(response-origin); redirects=allow"),
            ("referrer-policy", "no-referrer"),
            ("cache-control", "no-store"),
            ("x-content-type-options", "nosniff"),
        ] {
            headers.insert(name, HeaderValue::from_static(value));
        }
        response
    }

    pub(super) fn our_page(&self, page: OurPage) -> Response<Vec<u8>> {
        let mut response = Response::new(self.outside.pages.html(&page));
        *response.status_mut() =
            StatusCode::from_u16(page.status()).unwrap_or(StatusCode::BAD_GATEWAY);
        response.headers_mut().insert(
            "content-type",
            HeaderValue::from_static("text/html; charset=utf-8"),
        );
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
        for bad in [
            "//evil.test",
            "/\\evil.test",
            " /ok",
            "/\t/evil.test",
            "https://view.test.evil/",
            "https://view.test:81/",
            "https://view.test@evil/",
        ] {
            assert!(same_origin_location(bad, origin).is_err(), "{bad}");
        }
        assert_eq!(
            same_origin_location("https://view.test/ok?x=//y#z", origin).unwrap(),
            "/ok?x=//y#z"
        );
        assert_eq!(same_origin_location(origin, origin).unwrap(), "/");
    }

    #[test]
    fn duplicate_allowed_headers_are_ambiguous() {
        let mut headers = HeaderMap::new();
        headers.append("accept", HeaderValue::from_static("text/html"));
        headers.append("accept", HeaderValue::from_static("text/plain"));
        assert!(to_app(&headers).is_err());
    }
}
