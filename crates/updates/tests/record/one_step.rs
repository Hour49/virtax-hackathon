//! The check of the old build and the one of the new build have the same steps, and only their labels differ. If more
//! differs, we have taken a wrong one.

use crate::site::*;
use serde_json::json;
use yours_core::ports::versions::CheckError;

/// With the same people and as many steps, the keys of the steps say nothing.
#[test]
fn two_checks_that_do_something_else_are_not_played() {
    let open = |path: &str| json!({"open": path});
    let submit = |label: &str, value: &str| {
        let field = json!({"label": label, "value": value});
        json!({"submit": {"form": {"label": "Save"}, "fields": [field]}})
    };
    for new in [
        json!([open("/other"), submit("Shade", "green")]),
        json!([open("/"), submit("Shade", "red")]),
        json!([open("/"), open("/")]),
    ] {
        let mut stage = stage(json!([open("/"), submit("Colour", "green")]));
        stage.new_check = Some(check(&[("pupil-1", new)]));
        assert!(matches!(stage.tries(), Err(CheckError::BadCheck { .. })));
        assert_eq!(stage.seen(), []);
    }
}
