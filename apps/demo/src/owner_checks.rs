//! The owner's checks of release 1. The builder runs them on each wish too, and the page before the yes tells of one that
//! fails (spec 04, "What the owner's checks say about it").

use yours_core::formats::check::Check;

/// In the order of its `release.json`.
const OF_RELEASE_1: [&str; 3] = [
    include_str!("../../../releases/release-1/checks/pages.json"),
    include_str!("../../../releases/release-1/checks/work.json"),
    include_str!("../../../releases/release-1/checks/messages.json"),
];

/// As they are. They look for texts of the invented school, and every test world has that one (`FakeLive`), and not the
/// school of the demo with its other words.
pub fn owner_checks() -> Result<Vec<Check>, serde_json::Error> {
    OF_RELEASE_1.into_iter().map(serde_json::from_str).collect()
}
