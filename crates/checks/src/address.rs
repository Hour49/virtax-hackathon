//! Where an address on a page or in a redirect leads.

use yours_core::formats::Route;

/// `None` if it leads out of the app, or if a server could read it in another way than we do. `from` is
/// the address of the page that it stands on.
pub fn destination(from: &Route, address: &str) -> Option<Route> {
    // A browser cuts these off, too.
    let address = address.trim_matches(|c| c <= ' ');
    let address = address.split('#').next()?;
    let path = address.split('?').next()?;
    // `//other.test/a` names a host, and `mailto:ana` has a scheme.
    if path.starts_with("//") || path.split('/').next()?.contains(':') {
        return None;
    }
    let from = from.as_str();
    let from_path = from.split('?').next()?;
    let start = if address.is_empty() {
        from
    } else if path.is_empty() {
        from_path
    } else if path.starts_with('/') {
        ""
    } else {
        from_path.get(..=from_path.rfind('/')?)?
    };
    // In a query a plus is a space.
    let query = address.get(path.len()..)?.replace('+', "%20");
    let kept = "_/?=&.-%";
    // `Route` checks the rest: dot segments, `\`, control characters, bad escapes and the length.
    Route::new(start.to_owned() + &escape(path, kept) + &escape(&query, kept)).ok()
}

/// Writes every byte as `%XX`, except for ASCII letters, digits and what is `kept`.
pub fn escape(text: &str, kept: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for byte in text.bytes() {
        let c = char::from(byte);
        if c.is_ascii_alphanumeric() || kept.contains(c) {
            escaped.push(c);
        } else {
            escaped.push_str(&format!("%{byte:02X}"));
        }
    }
    escaped
}
