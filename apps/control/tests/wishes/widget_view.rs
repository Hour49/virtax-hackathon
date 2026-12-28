//! **Nobody keeps what they have not tried** (spec 12, "A panel belongs to its page"). What stands in the panel fits the page
//! around it: this person in this session, and on `try` the version that the frame shows.

use crate::browser::{APP, Shown, TRY, header, split};
use crate::stage::{ANA, BEN, play};
use crate::town::{CLOCK, Person, STEPS, Town, fields, in_view, shown, typed};
use control::manage::wishes::words::WORDS;
use http::{Request, Response};
use yours_core::ids::VersionId;
use yours_core::serves::AppVersion;
use yours_testkit::fleet::{FleetCall, FleetFault};

const WISH: &str = "/wish";
const YES: &str = "/trial/yes";
const NO: &str = "/trial/no";
const VIEW: &str = "view";

async fn answer(town: &Town, request: Request<Vec<u8>>) -> Response<Vec<u8>> {
    let is_app = request.headers()["host"] == APP;
    let site = town.program(|program| {
        if is_app {
            program.sites.app.clone()
        } else {
            program.sites.trial.clone()
        }
    });
    site.answer(request).await
}

/// A tab that stays open: our page on `app` or `try`, and what our script knows about its frame.
struct Tab {
    host: &'static str,
    view: String,
}

impl Tab {
    async fn new(town: &Town, who: &Person, host: &'static str) -> Self {
        let view = town.opens_a_tab(who, host).await.unwrap();
        Self { host, view }
    }

    async fn looks(&self, town: &Town, who: &Person, path: &str) -> Shown {
        let path = in_view(path, &self.view);
        shown(answer(town, who.browser.get(self.host, &path)).await)
    }

    /// The form of this piece, with these values in place of its own or besides them. An empty view: without that field.
    async fn sends(
        &self,
        town: &Town,
        who: &Person,
        (page, action): (&Shown, &str),
        change: &[(&str, &str)],
    ) -> Shown {
        let mut fields = fields(page, action, None);
        fields.retain(|(name, _)| !change.iter().any(|(known, _)| known == name));
        let all = fields.iter().map(|(a, b)| (a.as_str(), b.as_str()));
        let change = change.iter().copied().filter(|one| *one != (VIEW, ""));
        let all: Vec<_> = all.chain(change).collect();
        shown(answer(town, who.browser.post(self.host, action, &all)).await)
    }
}

fn said(page: &Shown, name: &str) -> String {
    let mut found = page.all("section.wish", name);
    assert_eq!(found.len(), 1, "{}", page.html);
    found.remove(0)
}

/// They can open the page anew, and nothing else: there is no button for any deed.
#[track_caller]
fn is_stale(page: &Shown, at: &str) {
    assert_eq!(said(page, "data-state"), "stale", "{at}: {}", page.text());
    assert_eq!(said(page, "data-button"), "Open again", "{at}");
    assert_eq!(said(page, "data-again"), "", "{at}");
    assert_eq!(page.all("form", "action"), Vec::<String>::new(), "{at}");
    let links = page.all("section.wish a", "href");
    assert_eq!(links, ["/"], "{at}");
}

/// Ben wishes for this in the panel, and can try it.
async fn wishes(town: &Town, ben: &Person, words: &str) -> VersionId {
    let tab = Tab::new(town, ben, APP).await;
    let page = tab.looks(town, ben, WISH).await;
    tab.sends(town, ben, (&page, WISH), &[(WORDS, words)]).await;
    town.builds().await;
    let made = town.made().await;
    made.last().unwrap().id.clone()
}

/// Ben's first tab shows `STEPS`. In another one they removed it, and now they try `CLOCK`.
struct Two {
    town: Town,
    ben: Person,
    old: Tab,
    strip: Shown,
    why: Shown,
    clock: VersionId,
}

async fn two() -> Two {
    let town = Town::new().await;
    let ben = town.signs_in(BEN).await;
    wishes(&town, &ben, STEPS).await;
    let old = Tab::new(&town, &ben, TRY).await;
    let strip = old.looks(&town, &ben, WISH).await;
    let why = old.looks(&town, &ben, "/wish?no").await;
    let other = Tab::new(&town, &ben, TRY).await;
    let page = other.looks(&town, &ben, "/wish?no").await;
    let remove = [("then", "remove")];
    other.sends(&town, &ben, (&page, NO), &remove).await;
    let clock = wishes(&town, &ben, CLOCK).await;
    Two {
        town,
        ben,
        old,
        strip,
        why,
        clock,
    }
}

/// The app with the steps stands in the frame. The clock isn't there, so nothing there asks about it, and the script opens the
/// page anew. (Found by vx-read: the first press answered with "Keep it" for the clock, and the second one kept it.)
#[test]
fn an_old_strip_offers_nothing_that_its_page_does_not_show() {
    play(async {
        let Two {
            town,
            ben,
            old,
            strip,
            why,
            ..
        } = &two().await;
        let before = town.rows().await;
        let yes = old.sends(town, ben, (strip, YES), &[]).await;
        let removes = [("then", "remove")];
        let no = old.sends(town, ben, (why, NO), &removes).await;
        let looks = old.looks(town, ben, WISH).await;
        // "Try some more" is the same address as the look, and this is the link "No".
        let asks = old.looks(town, ben, "/wish?no").await;
        for (at, page) in [("yes", yes), ("no", no), ("look", looks), ("?no", asks)] {
            is_stale(&page, at);
            assert_eq!(said(&page, "data-goes"), "try", "{at}");
            assert!(!page.html.contains(CLOCK), "{at}: {}", page.html);
        }
        assert_eq!(town.rows().await, before);
        // The page of now shows the clock, and there it can be kept.
        let tab = Tab::new(town, ben, TRY).await;
        let page = tab.looks(town, ben, WISH).await;
        assert_eq!(said(&page, "data-state"), "trying");
        assert_eq!(said(&page, "data-goes"), "");
        let page = tab.sends(town, ben, (&page, YES), &[]).await;
        assert_eq!(said(&page, "data-state"), "kept");
    });
}

/// **Red without the rule.** The ID is right, and so is the version. Only the page around it shows something else, or nobody
/// knows what it shows.
#[test]
fn a_yes_needs_a_page_that_shows_this_version() {
    play(async {
        let Two {
            town,
            ben,
            old,
            clock,
            ..
        } = &two().await;
        let tab = Tab::new(town, ben, TRY).await;
        let strip = tab.looks(town, ben, WISH).await;
        let app = Tab::new(town, ben, APP).await;
        let before = town.rows().await;
        for (at, view) in [
            ("the page of the steps", old.view.as_str()),
            ("the normal app", &app.view),
            (
                "a page that nobody made",
                "0123456789abcdef0123456789abcdef",
            ),
            ("a wrong address", "../wish"),
            ("no page", ""),
        ] {
            let page = tab.sends(town, ben, (&strip, YES), &[(VIEW, view)]).await;
            assert_eq!(page.status, 409, "{at}: {}", page.text());
            is_stale(&page, at);
            assert_eq!(town.rows().await, before, "{at}");
        }
        tab.sends(town, ben, (&strip, YES), &[]).await;
        let now = town.row(BEN).await;
        assert_eq!(*now.version(), AppVersion::Wish(clock.clone()));
    });
}

/// Then the normal app stands in the frame. Nobody has seen the change, so nobody can keep it. The page is the right one, and
/// opening it anew would show the same: the script would do that for ever.
#[test]
fn a_change_that_could_not_start_is_not_kept() {
    play(async {
        let town = Town::new().await;
        let ben = town.signs_in(BEN).await;
        let wish = wishes(&town, &ben, STEPS).await;
        let before = Tab::new(&town, &ben, TRY).await;
        let strip = before.looks(&town, &ben, WISH).await;
        let stage = town.stage();
        stage
            .change_version(wish.as_str(), |row| row.cannot_start = true)
            .await;

        let tab = Tab::new(&town, &ben, TRY).await;
        let page = tab.looks(&town, &ben, WISH).await;
        assert_eq!(said(&page, "data-state"), "trying");
        assert_eq!(said(&page, "data-goes"), "");
        let yes = page.all(&format!("form[action=\"{YES}\"]"), "action");
        assert!(yes.is_empty(), "{}", page.html);
        let rows = town.rows().await;
        let view = [(VIEW, tab.view.as_str())];
        tab.sends(&town, &ben, (&strip, YES), &view).await;
        assert_eq!(town.rows().await, rows);
        // They can still say no to it.
        let why = tab.looks(&town, &ben, "/wish?no").await;
        let remove = [("then", "remove")];
        let page = tab.sends(&town, &ben, (&why, NO), &remove).await;
        assert_eq!(said(&page, "data-state"), "over");
    });
}

/// What our page on `try` has in its frame, as a browser loads it.
struct InTheFrame {
    tab: Tab,
    address: String,
    cookie: String,
}

impl InTheFrame {
    async fn new(town: &Town, who: &Person) -> Self {
        let page = shown(answer(town, who.browser.get(TRY, "/")).await);
        let (address, path) = split(&page.all("iframe", "src").remove(0));
        let view = address.split('.').next().unwrap().to_owned();
        let mut frame = Self {
            tab: Tab { host: TRY, view },
            address,
            cookie: String::new(),
        };
        let enters = frame.loads(town, &path).await;
        assert_eq!(enters.status(), 303);
        let cookie = header(&enters, "set-cookie");
        cookie
            .split(';')
            .next()
            .unwrap()
            .clone_into(&mut frame.cookie);
        frame
    }

    async fn loads(&self, town: &Town, path: &str) -> Response<Vec<u8>> {
        let request = Request::get(path)
            .header("host", &self.address)
            .header("cookie", &self.cookie)
            .header("sec-fetch-dest", "iframe");
        let site = town.program(|program| program.sites.views.clone());
        site.answer(request.body(vec![]).unwrap()).await
    }
}

/// Nothing is kept, and the panel says why. It doesn't open the page anew: that could go on for ever.
#[track_caller]
fn has_not_been_seen(page: &Shown, at: &str) {
    assert_eq!(page.status, 409, "{at}: {}", page.text());
    assert_eq!(said(page, "data-state"), "trying", "{at}");
    assert_eq!(said(page, "data-goes"), "", "{at}");
    let text = page.text();
    assert!(
        text.contains("You can't keep what you haven't seen."),
        "{at}: {text}"
    );
}

/// The frame was meant to show the change, and shows our own page, because its machine isn't there. As soon as the change is
/// there, the same button counts. (Found by vx-read.)
#[test]
fn a_change_whose_machine_did_not_start_is_not_kept() {
    play(async {
        for fault in [FleetFault::StillStarting, FleetFault::CannotStart] {
            let at = format!("{fault:?}");
            let town = Town::new().await;
            let ben = town.signs_in(BEN).await;
            let wish = wishes(&town, &ben, STEPS).await;
            let frame = InTheFrame::new(&town, &ben).await;
            let strip = frame.tab.looks(&town, &ben, WISH).await;
            town.stage().fleet.faults.next(FleetCall::Lease, fault);
            assert_ne!(frame.loads(&town, "/").await.status(), 200, "{at}");
            assert_eq!(town.stage().fleet.faults.left(), 0, "{at}");
            let before = town.rows().await;
            let page = frame.tab.sends(&town, &ben, (&strip, YES), &[]).await;
            has_not_been_seen(&page, &at);
            assert_eq!(town.rows().await, before, "{at}");

            assert_eq!(frame.loads(&town, "/").await.status(), 200, "{at}");
            let page = frame.tab.sends(&town, &ben, (&strip, YES), &[]).await;
            assert_eq!(said(&page, "data-state"), "kept", "{at}");
            let now = town.row(BEN).await;
            assert_eq!(*now.version(), AppVersion::Wish(wish), "{at}");
        }
    });
}

/// The page is from before the ledger said it. (Found by vx-read: the yes was a 200, and the version was theirs.)
#[test]
fn a_change_that_cannot_start_any_more_is_not_kept_by_an_open_page() {
    play(async {
        let town = Town::new().await;
        let ben = town.signs_in(BEN).await;
        let wish = wishes(&town, &ben, STEPS).await;
        let frame = InTheFrame::new(&town, &ben).await;
        assert_eq!(frame.loads(&town, "/").await.status(), 200);
        let strip = frame.tab.looks(&town, &ben, WISH).await;
        let stage = town.stage();
        stage
            .change_version(wish.as_str(), |row| row.cannot_start = true)
            .await;
        let before = town.rows().await;
        let page = frame.tab.sends(&town, &ben, (&strip, YES), &[]).await;
        has_not_been_seen(&page, "a yes");
        assert_eq!(town.rows().await, before);
    });
}

/// A browser has one cookie for all tabs. Ben's page still says "You are Ben", and then Ana signs in beside it. The last one is
/// Ben again, in another session: our page can't tell the difference, and it doesn't have to.
#[test]
fn the_tab_of_one_person_has_nothing_of_another() {
    play(async {
        for name in [ANA, BEN] {
            let town = Town::new().await;
            let mut ben = town.signs_in(BEN).await;
            let app = Tab::new(&town, &ben, APP).await;
            let write = app.looks(&town, &ben, WISH).await;
            assert_eq!(said(&write, "data-state"), "write");

            // They have a wish of their own, and it is being tried.
            let other = town.signs_in(name).await;
            let wish = wishes(&town, &other, STEPS).await;
            let own = Tab::new(&town, &other, APP).await;
            let ready = own.looks(&town, &other, WISH).await;
            assert_eq!(said(&ready, "data-state"), "ready");
            ben.browser.cookies = other.browser.cookies.clone();

            let before = town.rows().await;
            for path in [WISH, "/wish?read", "/wish?kept", "/wish?no"] {
                let request = ben.browser.get(APP, &in_view(path, &app.view));
                let answer = answer(&town, request).await;
                assert_eq!(answer.status(), 200, "{name}: {path}");
                assert_eq!(header(&answer, "set-cookie"), "", "{name}: {path}");
                let page = shown(answer);
                is_stale(&page, path);
                assert_eq!(said(&page, "data-goes"), "", "{name}: {path}");
                for secret in [STEPS, wish.as_str()] {
                    assert!(!page.html.contains(secret), "{name}: {secret} at {path}");
                }
            }
            // What Ben typed comes back, and it is a wish of nobody.
            let words = [(WORDS, CLOCK)];
            let page = app.sends(&town, &ben, (&write, WISH), &words).await;
            gives_back(&page, CLOCK);
            assert!(!page.html.contains(STEPS), "{name}: {}", page.html);
            assert_eq!(town.rows().await, before, "{name}");
        }
    });
}

/// The text is there to copy. It is no field that could be sent in somebody else's name.
#[track_caller]
fn gives_back(page: &Shown, words: &str) {
    assert_eq!(page.status, 409, "{}", page.text());
    is_stale(page, "sent");
    assert_eq!(typed(page), words);
    assert_eq!(page.all("textarea[readonly]", "name").len(), 1);
}

/// **Red without the rule.** The ID is the right one of the session of now. Only the page is of somebody else.
#[test]
fn a_right_form_on_the_page_of_somebody_else_does_nothing() {
    play(async {
        let town = Town::new().await;
        let (ana, ben) = (town.signs_in(ANA).await, town.signs_in(BEN).await);
        let of_ana = Tab::new(&town, &ana, APP).await.view;
        let tab = Tab::new(&town, &ben, APP).await;
        let write = tab.looks(&town, &ben, WISH).await;
        let before = town.rows().await;
        let foreign = [(WORDS, STEPS), (VIEW, of_ana.as_str())];
        let page = tab.sends(&town, &ben, (&write, WISH), &foreign).await;
        gives_back(&page, STEPS);
        assert_eq!(town.rows().await, before);

        wishes(&town, &ben, STEPS).await;
        wishes(&town, &ana, CLOCK).await;
        let of_ana = Tab::new(&town, &ana, TRY).await.view;
        let tab = Tab::new(&town, &ben, TRY).await;
        let strip = tab.looks(&town, &ben, WISH).await;
        let why = tab.looks(&town, &ben, "/wish?no").await;
        let before = town.rows().await;
        let foreign = (VIEW, of_ana.as_str());
        let page = tab.sends(&town, &ben, (&strip, YES), &[foreign]).await;
        is_stale(&page, "yes");
        let bigger = [("because", "Bigger."), ("then", "again"), foreign];
        let page = tab.sends(&town, &ben, (&why, NO), &bigger).await;
        gives_back(&page, "Bigger.");
        assert_eq!(town.rows().await, before);
    });
}

/// **Red without the rule.** Both pages are Ben's. But `app` answers only for a page on `app`, and `try` for one on `try`.
#[test]
fn a_page_of_one_address_is_none_on_the_other() {
    play(async {
        let town = Town::new().await;
        let ben = town.signs_in(BEN).await;
        let app = Tab::new(&town, &ben, APP).await;
        let write = app.looks(&town, &ben, WISH).await;
        wishes(&town, &ben, STEPS).await;
        let tab = Tab::new(&town, &ben, TRY).await;
        let why = tab.looks(&town, &ben, "/wish?no").await;
        let before = town.rows().await;
        for (on, view) in [(&app, tab.view.as_str()), (&tab, app.view.as_str())] {
            for path in [WISH, "/wish?no"] {
                let request = ben.browser.get(on.host, &in_view(path, view));
                is_stale(&shown(answer(&town, request).await), on.host);
            }
        }
        let foreign = [(WORDS, CLOCK), (VIEW, tab.view.as_str())];
        let page = app.sends(&town, &ben, (&write, WISH), &foreign).await;
        gives_back(&page, CLOCK);
        let remove = [("then", "remove"), (VIEW, app.view.as_str())];
        let page = tab.sends(&town, &ben, (&why, NO), &remove).await;
        is_stale(&page, "no");
        assert_eq!(town.rows().await, before);
        // Each on its own page works.
        let page = tab.sends(&town, &ben, (&why, NO), &remove[..1]).await;
        assert_eq!(said(&page, "data-state"), "over");
    });
}

/// A person has 32 open pages at most, and the 33rd ends the oldest. The app in that one answers nothing any more, so its panel
/// doesn't either. **Red without the rule.**
#[test]
fn a_page_that_has_ended_has_to_be_opened_again() {
    play(async {
        let town = Town::new().await;
        let ben = town.signs_in(BEN).await;
        let first = Tab::new(&town, &ben, APP).await;
        let write = first.looks(&town, &ben, WISH).await;
        let second = Tab::new(&town, &ben, APP).await;
        for _ in 0..31 {
            Tab::new(&town, &ben, APP).await;
        }
        let page = first.looks(&town, &ben, WISH).await;
        is_stale(&page, "the first page");
        let words = [(WORDS, STEPS)];
        let page = first.sends(&town, &ben, (&write, WISH), &words).await;
        gives_back(&page, STEPS);
        assert_eq!(town.made().await, []);
        let page = second.looks(&town, &ben, WISH).await;
        assert_eq!(said(&page, "data-state"), "write", "only the oldest ends");
    });
}

/// The router keeps its views in memory. So nobody knows any more what an open page shows, and it doesn't guess.
#[test]
fn after_a_restart_an_open_page_has_to_be_opened_again() {
    play(async {
        let town = Town::new().await;
        let ben = town.signs_in(BEN).await;
        let app = Tab::new(&town, &ben, APP).await;
        let write = app.looks(&town, &ben, WISH).await;
        town.starts_with(|_| {}).await;
        let page = app.looks(&town, &ben, WISH).await;
        is_stale(&page, "app");
        // Or an address that nobody knows would be loaded for ever.
        assert_eq!(said(&page, "data-goes"), "");
        let words = [(WORDS, STEPS)];
        let page = app.sends(&town, &ben, (&write, WISH), &words).await;
        gives_back(&page, STEPS);
        assert_eq!(town.made().await, []);

        wishes(&town, &ben, STEPS).await;
        let tab = Tab::new(&town, &ben, TRY).await;
        let strip = tab.looks(&town, &ben, WISH).await;
        town.starts_with(|_| {}).await;
        let before = town.rows().await;
        let page = tab.sends(&town, &ben, (&strip, YES), &[]).await;
        is_stale(&page, "try");
        assert_eq!(town.rows().await, before);
        let tab = Tab::new(&town, &ben, TRY).await;
        let strip = tab.looks(&town, &ben, WISH).await;
        let page = tab.sends(&town, &ben, (&strip, YES), &[]).await;
        assert_eq!(said(&page, "data-state"), "kept");
    });
}
