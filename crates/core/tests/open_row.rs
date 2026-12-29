//! A row about sharing from before spec 13 has no word about `open`. It is read, and it is written as it was: the ledger takes
//! a row only if it would write the same one again.
#![allow(clippy::unwrap_used)]

use serde_json::json;
use yours_core::sharing::SharedWish;

#[test]
fn a_row_from_before_stays_as_it_is() {
    let old = json!({ "family": "steps", "wishes": [], "joined": ["pupil-2"], "factory": null });
    let read: SharedWish = serde_json::from_value(old.clone()).unwrap();
    assert_eq!(read.open, None);
    assert_eq!(serde_json::to_value(read).unwrap(), old);
}
