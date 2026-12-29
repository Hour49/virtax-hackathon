//! Others use Ana's change without leaving the app: the two places in the widget, and the strip on `try` (spec 12 and 13). The
//! owner reads the code on `manage`, as in `pages.rs`.

use crate::browser::{APP, MANAGE, Shown, TRY, all};
use crate::stage::{ANA, BEN, ZOE, play};
use crate::town::{CLOCK, Person, STEPS, Town, with_check};
use crate::widget_view::{Tab, is_stale, said, wishes};
use control::frame::{FORM_ID, Place};
use control::manage::shared::{
    Deed, EPOCH, OPEN, SHARE, SHARING, STOP, TAKE_BACK, TRY as TRY_IT, VERSION,
};
use serde_json::json;
use std::sync::Arc;
use yours_core::ids::VersionId;
use yours_core::ports::updates::{NewRelease, Releases};
use yours_core::serves::AppVersion;
use yours_testkit::build::release;
use yours_testkit::updates::FakeReleases;

const OWNER: &str = "teacher-1";
const WISH: &str = "/wish";
const YES: &str = "/trial/yes";
const NO: &str = "/trial/no";

fn uses(version: &VersionId) -> AppVersion {
    AppVersion::Wish(version.clone())
}

fn has_form(page: &Shown, action: &str) -> bool {
    let form = format!("form[action=\"{action}\"][method=\"post\"]");
    !page.all(&form, "action").is_empty()
}

/// Ana keeps `STEPS`, all of it in the panel.
async fn kept(town: Town) -> (Town, Person, VersionId) {
    let ana = town.signs_in(ANA).await;
    let version = wishes(&town, &ana, STEPS).await;
    let tab = Tab::new(&town, &ana, TRY).await;
    let strip = tab.looks(&town, &ana, WISH).await;
    tab.sends(&town, &ana, (&strip, YES), &[]).await;
    assert_eq!(*town.row(ANA).await.version(), uses(&version));
    (town, ana, version)
}

/// Ana offers it from the link in the panel, and the owner opens it.
async fn opened() -> (Town, Person, VersionId) {
    opened_in(Town::owned_by(&[OWNER], |_| {}).await).await
}

async fn opened_in(town: Town) -> (Town, Person, VersionId) {
    let (town, mut ana, version) = kept(town).await;
    let tab = Tab::new(&town, &ana, APP).await;
    let page = tab.looks(&town, &ana, WISH).await;
    let links = page.all("section.wish a", "href");
    let link = links.iter().find_map(|link| link.split_once(MANAGE));
    let (_, question) = link.unwrap_or_else(|| panic!("no way to share in {links:?}"));
    assert_eq!(question, format!("{SHARE}?{VERSION}={version}"));
    let question = ana.opens(question).await;
    ana.presses(&question, SHARE).await;
    let mut owner = town.signs_in(OWNER).await;
    let page = owner.opens(SHARING).await;
    owner.presses(&page, OPEN).await;
    (town, ana, version)
}

/// Ben presses "Try it" in the panel, and goes to `try`.
async fn tries(town: &Town, ben: &Person) -> (Tab, Shown) {
    let app = Tab::new(town, ben, APP).await;
    let page = app.looks(town, ben, WISH).await;
    let page = app.sends(town, ben, (&page, TRY_IT), &[]).await;
    assert_eq!(said(&page, "data-state"), "ready", "{}", page.html);
    let tab = Tab::new(town, ben, TRY).await;
    let strip = tab.looks(town, ben, WISH).await;
    assert_eq!(said(&strip, "data-state"), "trying", "{}", strip.html);
    (tab, strip)
}

/// Not for whoever tries it. Where the change is, only the AI's test says.
const FOR_THE_AUTHOR: [&str; 4] = [
    "Your wish",
    "Not like this",
    "New on the first page",
    "Look around",
];

#[test]
fn the_whole_way_stays_in_the_panel() {
    play(async {
        let (town, ana, version) = opened().await;
        let ben = town.signs_in(BEN).await;
        let app = Tab::new(&town, &ben, APP).await;
        let page = app.looks(&town, &ben, WISH).await;
        assert_eq!(said(&page, "data-state"), "write");
        let text = page.text();
        for part in ["Use it too?", "Ana Mără made this:", STEPS] {
            assert!(text.contains(part), "{part} in {text}");
        }
        // Below the form for a wish, and not in its place.
        let form = page.html.find(&format!("action=\"{WISH}\"")).unwrap();
        assert!(form < page.html.find("Use it too?").unwrap());

        let page = app.sends(&town, &ben, (&page, TRY_IT), &[]).await;
        for page in [page, app.looks(&town, &ben, WISH).await] {
            assert_eq!(said(&page, "data-state"), "ready");
            assert_eq!(said(&page, "data-button"), "Ready: try it");
            assert!(page.text().contains("Ana Mără wished for:"));
            assert!(page.text().contains("It sees what you see here."));
            assert!(!has_form(&page, WISH), "a wish would have to wait");
            assert!(!has_form(&page, TRY_IT));
        }

        let tab = Tab::new(&town, &ben, TRY).await;
        let strip = tab.looks(&town, &ben, WISH).await;
        assert_eq!(said(&strip, "data-state"), "trying");
        let text = strip.text();
        for part in [
            "It sees what you see here.",
            "from then on it can save and send in your name.",
            "Ana Mără wished for:",
            STEPS,
        ] {
            assert!(text.contains(part), "{part} in {text}");
        }
        for part in FOR_THE_AUTHOR {
            assert!(!strip.html.contains(part), "{part} in {}", strip.html);
        }
        assert_eq!(*town.row(BEN).await.version(), AppVersion::Main);
        let page = tab.sends(&town, &ben, (&strip, YES), &[]).await;
        assert_eq!(said(&page, "data-state"), "kept");
        assert_eq!(said(&page, "data-goes"), "app");
        assert_eq!(*town.row(BEN).await.version(), uses(&version));

        // It is in the list, it is not Ben's to share, and nobody builds on it.
        let app = Tab::new(&town, &ben, APP).await;
        let page = app.looks(&town, &ben, "/wish?kept").await;
        assert_eq!(said(&page, "data-state"), "kept");
        let page = app.looks(&town, &ben, WISH).await;
        assert!(page.text().contains(STEPS), "{}", page.text());
        assert!(!page.text().contains("Use it too?"), "{}", page.text());
        assert!(!page.html.contains(SHARE) && !has_form(&page, STOP));
        assert!(!has_form(&page, WISH));

        // Ana stops it in the panel. Ben keeps it, and nobody new gets it.
        let app = Tab::new(&town, &ana, APP).await;
        let page = app.looks(&town, &ana, WISH).await;
        assert!(page.text().contains("Others can use it"), "{}", page.text());
        let page = app.sends(&town, &ana, (&page, STOP), &[]).await;
        assert!(page.html.contains(SHARE) && !has_form(&page, STOP));
        assert_eq!(*town.row(BEN).await.version(), uses(&version));
        let zoe = town.signs_in("pupil-3").await;
        let app = Tab::new(&town, &zoe, APP).await;
        let page = app.looks(&town, &zoe, WISH).await;
        assert!(!page.html.contains(TRY_IT), "{}", page.html);
    });
}

/// The line below our bar, for whoever has no scripts. It is nobody's own wish.
#[test]
fn the_line_below_the_bar_says_whose_change_it_is() {
    play(async {
        let (town, ..) = opened().await;
        let mut ben = town.signs_in(BEN).await;
        tries(&town, &ben).await;
        let page = ben.browser.open(APP, "/").await.text();
        assert!(!page.contains("Your wish is ready"), "{page}");
        assert!(
            page.contains("that somebody else has made. Try it"),
            "{page}"
        );
    });
}

/// **Rule 1, on this address too.** The field is right, because it follows from the teacher's own session.
#[test]
fn a_teacher_gets_nothing_of_it_in_the_panel() {
    play(async {
        let (town, _, version) = opened().await;
        let teacher = town.signs_in(OWNER).await;
        let app = Tab::new(&town, &teacher, APP).await;
        let page = app.looks(&town, &teacher, WISH).await;
        for secret in [STEPS, version.as_str(), TRY_IT] {
            assert!(!page.html.contains(secret), "{secret} in {}", page.html);
        }
        let session = teacher.browser.session(APP).await.unwrap();
        let before = town.rows().await;
        let mut answers = Vec::new();
        for version in [&version, &VersionId::new("nobodys").unwrap()] {
            let deed = Deed::Try(version).to_string();
            let field = town.ours.frame.deed_field_at(Place::App, &session, &deed);
            let id = all(&field, "input", "value").remove(0);
            let form = [
                (FORM_ID, id.as_str()),
                (VERSION, version.as_str()),
                ("view", app.view.as_str()),
            ];
            let site = town.program(|program| program.sites.app.clone());
            let request = teacher.browser.post(APP, TRY_IT, &form);
            let answer = crate::town::shown(site.answer(request).await);
            answers.push((answer.status, answer.text()));
        }
        assert_eq!(answers[0].0, 404);
        assert_eq!(answers[0], answers[1]);
        assert_eq!(town.rows().await, before);
    });
}

/// **Nobody keeps what they have not tried,** also if somebody else has made it.
#[test]
fn a_strip_keeps_only_the_trial_beside_it() {
    play(async {
        let (town, _, version) = opened().await;
        let ben = town.signs_in(BEN).await;
        let (old, strip) = tries(&town, &ben).await;
        let of_the_app = Tab::new(&town, &ben, APP).await.view;
        let before = town.rows().await;
        for view in [of_the_app.as_str(), "", "nobodys"] {
            let change = [("view", view)];
            let page = old.sends(&town, &ben, (&strip, YES), &change).await;
            is_stale(&page, view);
        }
        // The ID is for this trial and for a yes.
        let epoch = [(EPOCH, "77")];
        let page = old.sends(&town, &ben, (&strip, YES), &epoch).await;
        assert_eq!(page.status, 403, "{}", page.html);
        assert_eq!(town.rows().await, before);

        // Ben removes it in another tab, and then tries it once more. The old strip is about the first trial.
        let no = old.looks(&town, &ben, "/wish?no").await;
        assert_eq!(said(&no, "data-state"), "why");
        assert_eq!(
            no.all("section.wish textarea", "name"),
            Vec::<String>::new()
        );
        let page = old.sends(&town, &ben, (&no, NO), &[]).await;
        assert_eq!(said(&page, "data-state"), "over");
        assert_eq!(said(&page, "data-goes"), "app");
        assert_eq!(town.row(BEN).await.stored_trial(), None);
        tries(&town, &ben).await;
        let before = town.rows().await;
        old.sends(&town, &ben, (&strip, YES), &[]).await;
        old.sends(&town, &ben, (&no, NO), &[]).await;
        assert_eq!(town.rows().await, before, "the second trial goes on");
        assert_eq!(*town.row(BEN).await.version(), AppVersion::Main);
        let trial = town.row(BEN).await.stored_trial().cloned().unwrap();
        assert_eq!(trial.version, version);
    });
}

/// Then the normal app stands in the frame, and Ben has not seen the change. The button of an earlier strip is right in everything
/// but what its page shows.
#[test]
fn a_change_of_others_that_could_not_start_is_not_kept() {
    play(async {
        let (town, _, version) = opened().await;
        let ben = town.signs_in(BEN).await;
        let (_, strip) = tries(&town, &ben).await;
        let stage = town.stage();
        stage
            .change_version(version.as_str(), |row| row.cannot_start = true)
            .await;
        let tab = Tab::new(&town, &ben, TRY).await;
        let page = tab.looks(&town, &ben, WISH).await;
        assert_eq!(said(&page, "data-state"), "trying");
        assert!(!has_form(&page, YES), "{}", page.html);
        let before = town.rows().await;
        let view = [("view", tab.view.as_str())];
        let page = tab.sends(&town, &ben, (&strip, YES), &view).await;
        is_stale(&page, "the normal app");
        assert_eq!(town.rows().await, before);
        // They can still say no to it.
        let no = tab.looks(&town, &ben, "/wish?no").await;
        let page = tab.sends(&town, &ben, (&no, NO), &[]).await;
        assert_eq!(said(&page, "data-state"), "over");
    });
}

/// Ben sees the change, and the owner takes it back at that moment. The page is still open, and its button does nothing.
#[test]
fn what_an_owner_took_back_is_kept_by_nobody() {
    play(async {
        let (town, _, version) = opened().await;
        let ben = town.signs_in(BEN).await;
        let (tab, strip) = tries(&town, &ben).await;
        let mut owner = town.signs_in(OWNER).await;
        let page = owner.opens(SHARING).await;
        owner.presses(&page, TAKE_BACK).await;
        let page = tab.sends(&town, &ben, (&strip, YES), &[]).await;
        assert_eq!(page.status, 409, "{}", page.html);
        let text = page.text();
        assert!(text.contains("not open to others any more"), "{text}");
        assert_eq!(*town.row(BEN).await.version(), AppVersion::Main);
        // They can still end it.
        let no = tab.looks(&town, &ben, "/wish?no").await;
        let page = tab.sends(&town, &ben, (&no, NO), &[]).await;
        assert_eq!(said(&page, "data-state"), "over");
        let app = Tab::new(&town, &ben, APP).await;
        let page = app.looks(&town, &ben, WISH).await;
        assert!(!page.html.contains(version.as_str()), "{}", page.html);
    });
}

/// Nobody can try a second change, so nothing is offered. A form of before says why.
#[test]
fn nothing_is_offered_while_a_wish_is_open() {
    play(async {
        let (town, ..) = opened().await;
        let ben = town.signs_in(BEN).await;
        let app = Tab::new(&town, &ben, APP).await;
        let page = app.looks(&town, &ben, WISH).await;
        assert!(has_form(&page, TRY_IT));
        wishes(&town, &ben, CLOCK).await;
        let now = app.looks(&town, &ben, WISH).await;
        assert_eq!(said(&now, "data-state"), "ready");
        assert!(!now.text().contains("Use it too?"), "{}", now.text());
        let before = town.rows().await;
        let page = app.sends(&town, &ben, (&page, TRY_IT), &[]).await;
        assert_eq!(page.status, 409, "{}", page.html);
        let text = page.text();
        assert!(text.contains("a wish of your own"), "{text}");
        assert_eq!(town.rows().await, before);
    });
}

/// The rule of `widget_view` for somebody else's change: the machine is not there yet, or did not start, so nobody has seen it.
/// The form is the right one, from a tab that shows the change.
#[test]
fn a_change_of_others_that_ben_has_not_seen_yet_is_not_kept() {
    play(async {
        let (town, _, version) = opened().await;
        let ben = town.signs_in(BEN).await;
        let (_, strip) = tries(&town, &ben).await;
        let frame = town.opens_a_frame(&ben, TRY).await.unwrap();
        let tab = Tab {
            host: TRY,
            view: frame.view.clone(),
        };
        let page = tab.looks(&town, &ben, WISH).await;
        assert_eq!(said(&page, "data-state"), "trying");
        assert!(!has_form(&page, YES), "{}", page.html);
        let before = town.rows().await;
        let view = [("view", tab.view.as_str())];
        let page = tab.sends(&town, &ben, (&strip, YES), &view).await;
        assert_eq!(page.status, 409, "{}", page.text());
        is_stale(&page, "not seen yet");
        assert_eq!(town.rows().await, before);

        // As soon as it is there, the same page has the button.
        assert_eq!(frame.loads(&town, "/").await.status(), 200);
        let strip = tab.looks(&town, &ben, WISH).await;
        let page = tab.sends(&town, &ben, (&strip, YES), &[]).await;
        assert_eq!(said(&page, "data-state"), "kept", "{}", page.html);
        assert_eq!(*town.row(BEN).await.version(), uses(&version));
    });
}

/// The release has given a known name to the heading of the start page, so there is a place to show.
async fn with_a_known_name() -> FakeReleases {
    let check = json!([{ "open": "/" }, { "expect_text": { "target": { "page": true }, "contains": "Home" } }]);
    let plain = with_check(&check).release(&release("release-1")).await;
    let renamed = json!({
        "from": "Deadline", "to": "Home",
        "reviewed_by": "owner-1", "reviewed_at": "2026-12-28T12:00:00Z",
    });
    let named = NewRelease {
        label_renames: vec![serde_json::from_value(renamed).unwrap()],
        ..plain.unwrap()
    };
    let releases = FakeReleases::default();
    releases.add(named);
    releases
}

/// While Ben tries Ana's change, there is no form for a wish, so there is nothing to show a place for either.
#[test]
fn nobody_shows_a_place_while_they_try_the_change_of_somebody_else() {
    play(async {
        let releases = Arc::new(with_a_known_name().await);
        let town = Town::owned_by(&[OWNER], |ports| ports.releases = releases).await;
        let (town, _, _) = opened_in(town).await;
        let ben = town.signs_in(BEN).await;
        let app = Tab::new(&town, &ben, APP).await;
        for (path, state) in [("/wish?list", "list"), ("/wish?point", "point")] {
            let page = app.looks(&town, &ben, path).await;
            assert_eq!(said(&page, "data-state"), state, "{path}: {}", page.html);
        }
        tries(&town, &ben).await;
        let app = Tab::new(&town, &ben, APP).await;
        for path in ["/wish?list", "/wish?point", "/wish?pointed"] {
            let page = app.looks(&town, &ben, path).await;
            assert_eq!(said(&page, "data-state"), "ready", "{path}: {}", page.html);
        }
    });
}

/// **In the class app only** (rule 3). The program starts as the one of an app package, and all else would say yes: the change is
/// open, the roles are right, and the forms are from before. The pages on `manage` are in `shell/package.rs`.
#[test]
fn in_an_app_package_the_panel_has_nothing_of_others() {
    play(async {
        let (town, ana, _) = opened().await;
        let (ben, zoe) = (town.signs_in(BEN).await, town.signs_in(ZOE).await);
        let mut forms = vec![];
        for (who, action) in [(&ben, TRY_IT), (&ana, STOP)] {
            let tab = Tab::new(&town, who, APP).await;
            let page = tab.looks(&town, who, WISH).await;
            assert!(has_form(&page, action), "{}", page.html);
            forms.push((who, action, page));
        }
        // Zoe tries it already.
        tries(&town, &zoe).await;

        town.starts_with_a_package().await;
        let before = town.rows().await;
        for (who, action, page) in &forms {
            let tab = Tab::new(&town, who, APP).await;
            let now = tab.looks(&town, who, WISH).await;
            assert!(has_form(&now, WISH), "{action}: {}", now.html);
            for (place, name) in [("form", "action"), ("a", "href")] {
                let all = now.all(&format!("section.wish {place}"), name);
                let of_others = all.iter().find(|to| to.contains("/others"));
                assert_eq!(of_others, None, "{action}");
            }
            let view = [("view", tab.view.as_str())];
            let answer = tab.sends(&town, who, (page, action), &view).await;
            assert_eq!(answer.status, 404, "{action}: {}", answer.html);
        }
        let tab = Tab::new(&town, &zoe, TRY).await;
        let strip = tab.looks(&town, &zoe, WISH).await;
        assert_ne!(said(&strip, "data-state"), "trying", "{}", strip.html);
        assert_eq!(town.rows().await, before);

        // The forms were right: in the class app they count.
        town.starts_with(|_| {}).await;
        for ((who, action, page), state) in forms.iter().zip(["ready", "mine"]) {
            let tab = Tab::new(&town, who, APP).await;
            let view = [("view", tab.view.as_str())];
            let answer = tab.sends(&town, who, (page, action), &view).await;
            assert_eq!(said(&answer, "data-state"), state, "{action}");
        }
    });
}
