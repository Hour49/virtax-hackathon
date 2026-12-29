//! Two rules of the copy that `point` leaves open. (Found by vx-read: nothing was red without them.)

use yours_pages::point::{Pointed, point};

fn read(html: &str) -> Pointed {
    let Ok(pointed) = point(html.as_bytes(), &["Assignments", "Deadline"]) else {
        panic!("it can't be read: {html}")
    };
    pointed
}

/// Red when it is off: we ask the version for each file, and a page can name a thousand.
#[test]
fn a_page_has_four_style_files_at_most() {
    let links = |count: usize| -> String {
        let links = (0..count).map(|n| format!("<link rel='stylesheet' href='/{n}.css'>"));
        links.collect()
    };
    let first = ["/0.css", "/1.css", "/2.css", "/3.css"];
    assert_eq!(read(&links(3)).styles(), &first[..3]);
    for count in [4, 5, 1000] {
        assert_eq!(read(&links(count)).styles(), first, "{count}");
    }
}

/// Red when it is off: a text that nobody saw on the page stands in the copy, and somebody points at it.
#[test]
fn what_the_page_hides_is_not_in_the_copy() {
    for hides in [
        "<p hidden>Deadline: out of sight</p>",
        "<div hidden><h2>Deadline</h2><p>out of sight</p></div>",
        "<dialog><h2>Deadline</h2><p>out of sight</p></dialog>",
        "<div popover><h2>Deadline</h2><p>out of sight</p></div>",
        "<input type='HIDDEN' name='_form_id' value='out of sight'>",
    ] {
        let pointed = read(&format!("<h1>Assignments</h1>{hides}"));
        assert_eq!(pointed.places(), ["Assignments"], "{hides}");
        let copy = pointed.copy(&[], None);
        assert!(!copy.contains("out of sight"), "{copy}");
        assert_eq!(copy.matches("class=\"place-field\"").count(), 0, "{copy}");
    }
    // What the page shows is there.
    let shown = "<dialog open><h2>Deadline</h2></dialog><input name='text'>";
    let pointed = read(&format!("<h1>Assignments</h1>{shown}"));
    assert_eq!(pointed.places(), ["Assignments", "Deadline"]);
    let copy = pointed.copy(&[], None);
    assert_eq!(copy.matches("class=\"place-field\"").count(), 1, "{copy}");
}
