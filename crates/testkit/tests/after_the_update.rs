//! Who is told that the update brought them to the main app.
#![allow(clippy::unwrap_used)]

use yours_core::access::PersonAccess;
use yours_core::choice::{Notice, after_the_update};
use yours_core::serves::AppVersion;
use yours_core::version::{UpdateRecord, UpdateState, UsedBefore};
use yours_testkit::build::{person, release, school_time, update, version, wish};

fn the_update(before: &PersonAccess) -> UpdateRecord {
    let used = UsedBefore {
        version: version("steps"),
        last_epoch: before.last_epoch(),
    };
    UpdateRecord {
        id: update("update-1"),
        from: release("release-1"),
        to: release("release-2"),
        state: UpdateState::Done,
        switch: None,
        versions: [].into(),
        used_before: [(person("ana"), used)].into(),
        why_stopped: None,
        cleared_up: false,
    }
}

#[test]
fn only_whom_this_update_brought_to_the_main_app_is_told() {
    let before = PersonAccess::new_person().move_to(wish("steps")).unwrap();
    let ours = the_update(&before);
    let told = |name: &str, access: &PersonAccess, live: &str, update: &UpdateRecord| {
        after_the_update(
            &person(name),
            access,
            &release(live),
            std::slice::from_ref(update),
        )
    };
    let main = before.move_to(AppVersion::Main).unwrap();
    let yes = Some(Notice::VersionLeftBehind);
    assert_eq!(told("ana", &main, "release-2", &ours), yes);
    // A trial later on does not change where they are.
    let tries = main
        .start_trial(version("next"), None, school_time().plus(60), school_time())
        .unwrap();
    assert_eq!(told("ana", &tries, "release-2", &ours), yes);

    assert_eq!(told("ben", &main, "release-2", &ours), None);
    // The next update made another release live.
    assert_eq!(told("ana", &main, "release-3", &ours), None);
    let stopped = UpdateRecord {
        state: UpdateState::Stopped,
        ..ours.clone()
    };
    assert_eq!(told("ana", &main, "release-2", &stopped), None);
    // They came along, and chose the main app themselves later.
    let carried = before.move_to(wish("steps-2")).unwrap();
    assert_eq!(told("ana", &carried, "release-2", &ours), None);
    let chose = carried.move_to(AppVersion::Main).unwrap();
    assert_eq!(told("ana", &chose, "release-2", &ours), None);
}
