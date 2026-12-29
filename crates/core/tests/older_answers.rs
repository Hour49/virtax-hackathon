//! What an older program has stored about the owner's answer can still be read, and is written back letter by
//! letter: the ledger refuses a row that it would write in another way.
#![allow(clippy::unwrap_used)]

use yours_core::version::OwnerAnswer;

#[test]
fn an_answer_from_before_says_nothing_about_unseen_pages() {
    for is_fine in [true, false] {
        let stored = format!(r#"{{"by":"owner-1","is_fine":{is_fine}}}"#);
        let answer: OwnerAnswer = serde_json::from_str(&stored).unwrap();
        assert!(!answer.also_unseen);
        assert_eq!(serde_json::to_string(&answer).unwrap(), stored);
    }
    let answer = r#"{"by":"owner-1","is_fine":true,"also_unseen":true}"#;
    let read: OwnerAnswer = serde_json::from_str(answer).unwrap();
    assert!(read.also_unseen);
    assert_eq!(serde_json::to_string(&read).unwrap(), answer);
}
