//! The files with the pages that the owner compares outlive the program that wrote them (spec 05, "Side by side").
#![allow(clippy::unwrap_used, clippy::panic)]

use yours_core::ports::kept_pages::Differs;

const PAGE: &str = r#"{"address":"/messages","html":"<p>a</p>","styles":{}}"#;

/// It stopped a version that reads a list in pieces, and asked nobody. So nobody hears a reason that may be wrong.
#[test]
fn what_an_older_program_kept_says_nothing_about_a_list_in_pieces() {
    let old = format!(
        r#"{{"pairs":[{{"place":"journey check, step 1","old":{PAGE},"new":{PAGE}}}],"left_out":["journey check, step 5"]}}"#
    );
    let read: Differs = serde_json::from_str(&old).unwrap();
    let [pair] = read.pairs.as_slice() else {
        panic!("one pair was stored");
    };
    assert!(!pair.in_pieces && !read.in_pieces);
    assert_eq!(serde_json::to_string(&read).unwrap(), old);
}

/// These words are in the files of an update that is going on.
#[test]
fn a_list_that_is_read_in_pieces_is_kept_under_these_names() {
    let kept = format!(
        r#"{{"pairs":[{{"place":"journey check, step 1","old":{PAGE},"new":{PAGE},"in_pieces":true}}],"left_out":[],"in_pieces":true}}"#
    );
    let read: Differs = serde_json::from_str(&kept).unwrap();
    let [pair] = read.pairs.as_slice() else {
        panic!("one pair was stored");
    };
    assert!(pair.in_pieces && read.in_pieces);
    assert_eq!(serde_json::to_string(&read).unwrap(), kept);
}
