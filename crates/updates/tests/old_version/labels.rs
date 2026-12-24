//! An update before this one has given labels another text. An old version still runs in the app of its own release.

use crate::stage::Stage;
use yours_core::version::OldVersionSafety::Safe;

/// With the frozen text, a version that works would count as unsafe, and its people would lose it.
#[test]
fn each_version_is_asked_with_the_labels_of_its_own_app() {
    let stage = Stage::new(|_| {});
    // Another text in each, so nobody can take the one for the other.
    stage.renames("steps", "Message", "Text");
    stage.renames("words", "Message", "Letter");
    assert_eq!(stage.answer(), Ok(Some(Safe)));
    for id in ["steps", "words"] {
        let check = stage.version(id).build.unwrap().check;
        let asked = stage.asked(id);
        assert_eq!(asked.len(), 2, "{id}: once in each half");
        for one in &asked {
            assert_eq!(one, check.to_run(), "{id}");
        }
    }
}
