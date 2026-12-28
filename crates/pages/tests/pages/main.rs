//! Pages at the limits of the reader, and pages that want to break it.
#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

mod hostile_pages;
mod point;
mod point_more;

use hostile_pages::END;

#[test]
fn hostile_pages_end() {
    for (name, html) in hostile_pages::readable() {
        let page = yours_pages::read(&html).ok();
        assert!(
            page.is_some_and(|page| page.text().ends_with(END)),
            "{name}"
        );
    }
    for (name, html) in hostile_pages::too_much() {
        assert!(yours_pages::read(&html).is_err(), "{name}");
        assert!(yours_pages::tree(&html).is_err(), "{name}");
    }
}
