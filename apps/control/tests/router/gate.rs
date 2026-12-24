//! The gate during an update (spec 03, "The gate"; spec 05, "Copy" and "Switch").

use crate::forms::given_back;
use crate::stage::{ANA, BEN, Plan, Stage, Tab, enter, hello, html, play, settle, text};
use control::router::{GivenBack, OurPage, Saves, Show};
use http::Response;
use std::future::Future;
use std::pin::Pin;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::task::JoinHandle;
use tokio::time::Instant;
use yours_core::choice::Notice;
use yours_core::formats::pass::MAX_LIFE;
use yours_core::ports::live::{Gate, ReleaseState};
use yours_core::ports::router::PageGate;
use yours_core::serves::World;
use yours_testkit::live::{LiveCall, LiveFault};
use yours_testkit::orders::{Order, in_every_order};
use yours_testkit::suite;
use yours_testkit::suite::gate::{Setup, Visitors};

type Asks = JoinHandle<Response<Vec<u8>>>;

fn gets(tab: &Tab, path: &'static str) -> Asks {
    let tab = tab.clone();
    tokio::spawn(async move { tab.get(path).await })
}

fn posts(tab: &Tab, form: &str) -> Asks {
    let (tab, body) = (tab.clone(), format!("_form_id={form}&text=hello"));
    tokio::spawn(async move { tab.post("/steps", &body).await })
}

/// A page view after `Stage::switch`. The ledger knows nothing of that one, so there is no more to say.
fn after_update() -> OurPage {
    let notice = Notice::AppUpdated;
    OurPage::AfterUpdate { notice }
}

fn updated() -> OurPage {
    given_back(GivenBack::AppUpdated, &[("text", "hello")])
}

/// Running saves finish. New requests wait, and nobody waits for ever.
#[test]
fn closing_waits_for_running_saves_and_holds_new_requests() {
    play(async {
        let stage = Stage::new().await;
        let tab = stage.opens(ANA, Show::Current).await;
        let form = tab.form().await;
        stage.watch.plan("/steps", Plan::Saves);
        stage.turns.hold(true);
        let running = posts(&tab, &form);
        // Whatever the router reads first, it goes on until the page is on its way to a machine.
        settle().await;
        while stage.turns.waiting() != ["send /steps"] {
            stage.turns.let_go(0);
            settle().await;
        }
        let router = stage.router.clone();
        let closes = tokio::spawn(async move { router.close().await });
        settle().await;
        let held = gets(&tab, "/");
        settle().await;
        assert!(!closes.is_finished(), "a save is still running");
        assert_eq!(stage.turns.waiting(), ["send /steps"]);

        stage.turns.hold(false);
        closes.await.unwrap();
        stage.watch.machines_must_be_empty(true);
        assert_eq!(running.await.unwrap().status(), 200);
        settle().await;
        assert!(!held.is_finished());
        stage.watch.machines_must_be_empty(false);
        stage.router.open();
        assert_eq!(held.await.unwrap().status(), 200);
        stage.watch.assert_clean();
    });
}

/// Also when the visitor leaves, or the app never answers. The pass ends while the request may still run
/// in the machine, and only then the save counts as gone.
#[test]
fn a_running_save_gets_five_seconds() {
    play(async {
        let stage = Stage::new().await;
        let tab = stage.opens(ANA, Show::Current).await;
        let form = tab.form().await;
        stage.watch.plan("/steps", Plan::Never);
        for saves in [Saves::Known, Saves::Uncertain] {
            stage.watch.saves_are(saves);
            let leaves = posts(&tab, &form);
            let hangs = posts(&tab, &form);
            settle().await;
            leaves.abort();
            settle().await;
            let begin = Instant::now();
            stage.router.close().await;
            assert_eq!(begin.elapsed(), Duration::from_secs(5));
            stage.watch.assert_clean();
            assert_eq!(stage.watch.in_machines(), 0);
            assert_eq!(stage.watch.closed_with().last(), Some(&1));
            let answer = hangs.await.unwrap();
            let typed = hello().unwrap();
            assert_eq!(stage.ours(&answer), OurPage::SaveUnknown { typed });
            stage.router.open();
        }
        // Nobody sent it again.
        assert_eq!(stage.watch.sent().len(), 1 + 4);
        stage.watch.assert_clean();
    });
}

/// It waits for a machine and was not sent yet. So the person hears that, and has the text back.
#[test]
fn a_save_without_a_machine_is_given_back_after_five_seconds() {
    play(async {
        let stage = Stage::new().await;
        let tab = stage.opens(ANA, Show::Current).await;
        let form = tab.form().await;
        stage.watch.machines_take(Duration::from_secs(9));
        let save = posts(&tab, &form);
        settle().await;
        let begin = Instant::now();
        stage.router.close().await;
        assert_eq!(begin.elapsed(), Duration::from_secs(5));
        let updating = OurPage::Updating { typed: hello() };
        assert_eq!(stage.ours(&save.await.unwrap()), updating);
        assert_eq!(stage.watch.sent().len(), 1);
        stage.watch.assert_clean();
    });
}

/// A hostile version needs only one page that never ends to make everybody miss a switch.
#[test]
fn a_page_view_that_hangs_ends_at_once_and_asks_again() {
    play(async {
        let stage = Stage::new().await;
        let tab = stage.opens(ANA, Show::Current).await;
        let other = stage.opens(BEN, Show::Current).await;
        stage.watch.plan("/never", Plan::Never);
        let hangs = gets(&tab, "/never");
        settle().await;
        assert_eq!(stage.watch.in_machines(), 1);
        let begin = Instant::now();
        stage.router.close().await;
        assert!(begin.elapsed().is_zero());
        stage.watch.machines_must_be_empty(true);
        stage.watch.assert_clean();
        let waits = gets(&other, "/");
        settle().await;
        assert!(!hangs.is_finished() && !waits.is_finished());
        stage.watch.machines_must_be_empty(false);
        // The app is well again after the switch.
        stage.watch.plan("/never", Plan::Page(html(200, "again")));
        stage.router.open();
        assert_eq!(text(&hangs.await.unwrap()), "again");
        assert_eq!(waits.await.unwrap().status(), 200);
        stage.watch.assert_clean();
    });
}

/// It has waited at the gate for ten seconds, like a new one.
#[test]
fn a_page_view_that_was_ended_hears_that_we_are_updating() {
    play(async {
        let stage = Stage::new().await;
        let tab = stage.opens(ANA, Show::Current).await;
        stage.watch.plan("/never", Plan::Never);
        let hangs = gets(&tab, "/never");
        settle().await;
        stage.router.close().await;
        let answer = hangs.await.unwrap();
        assert_eq!(stage.ours(&answer), OurPage::Updating { typed: None });
    });
}

/// While a switch goes back, the database may be away. That is no reason to say that a page failed.
#[test]
fn whoever_cannot_be_looked_up_waits_at_a_closed_gate() {
    play(async {
        let stage = Stage::new().await;
        let tab = stage.opens(ANA, Show::Current).await;
        let form = tab.form().await;
        let view = stage.view(BEN, Show::Current).await.unwrap();
        stage.router.close().await;
        let faults = &stage.live.faults;
        let mut waiting = vec![];
        for asks in 0..3 {
            faults.next(LiveCall::Session, LiveFault::Fails);
            let (tab, form, view) = (tab.clone(), form.clone(), view.clone());
            waiting.push(tokio::spawn(async move {
                match asks {
                    0 => tab.get("/").await,
                    1 => tab.post("/", &format!("_form_id={form}")).await,
                    _ => tab.stage.ask(enter(&view)).await,
                }
            }));
            settle().await;
        }
        assert_eq!(faults.left(), 0);
        assert!(waiting.iter().all(|one| !one.is_finished()));
        stage.router.open();
        for (one, status) in waiting.into_iter().zip([200, 200, 303]) {
            assert_eq!(one.await.unwrap().status(), status);
        }
        // With an open gate, it is a failure.
        faults.next(LiveCall::Session, LiveFault::Fails);
        assert_eq!(tab.get("/").await.status(), 502);
        stage.watch.assert_clean();
    });
}

#[test]
fn whoever_waits_ten_seconds_sees_that_we_are_updating() {
    play(async {
        let stage = Stage::new().await;
        let tab = stage.opens(ANA, Show::Current).await;
        let form = tab.form().await;
        stage.router.close().await;
        let begin = Instant::now();
        let asks = [(gets(&tab, "/"), None), (posts(&tab, &form), hello())];
        for (asks, typed) in asks {
            let answer = asks.await.unwrap();
            assert_eq!(stage.ours(&answer), OurPage::Updating { typed });
        }
        // Both waited at the same time.
        assert_eq!(begin.elapsed().as_secs(), 10);
        assert_eq!(stage.watch.sent().len(), 1);
        stage.watch.assert_clean();
    });
}

/// 200 may wait. The next one hears it at once, until somebody goes.
#[test]
fn the_gate_has_two_hundred_places() {
    play(async {
        let stage = Stage::new().await;
        let tab = stage.opens(ANA, Show::Current).await;
        let form = tab.form().await;
        // One session may only have 16 requests at once.
        let mut others = vec![];
        for number in 0..13 {
            let key = stage.signs_in(ANA, &format!("session {number}")).await;
            let view = stage.router.view(&key, Show::Current).await.unwrap();
            others.push(stage.enter(view).await);
        }
        let before = stage.watch.leases().len();
        stage.router.close().await;
        let waiting: Vec<_> = (0..200).map(|i| gets(&others[i / 16], "/")).collect();
        settle().await;
        let begin = Instant::now();
        let answer = tab.get("/").await;
        assert_eq!(stage.ours(&answer), OurPage::Updating { typed: None });
        let answer = posts(&tab, &form).await.unwrap();
        let updating = OurPage::Updating { typed: hello() };
        assert_eq!(stage.ours(&answer), updating);
        assert!(begin.elapsed().is_zero());

        waiting[0].abort();
        settle().await;
        let last = gets(&tab, "/");
        settle().await;
        assert!(!last.is_finished());
        assert_eq!(stage.watch.leases().len(), before);
        stage.router.open();
        assert_eq!(last.await.unwrap().status(), 200);
        for asks in waiting.into_iter().skip(1) {
            assert_eq!(asks.await.unwrap().status(), 200);
        }
        stage.watch.assert_clean();
    });
}

/// The update was called off, so the person and the release are the same. The pass is made after
/// the wait, or the watch complains.
#[test]
fn a_held_save_goes_on_when_nothing_was_switched() {
    play(async {
        let stage = Stage::new().await;
        let tab = stage.opens(ANA, Show::Current).await;
        let form = tab.form().await;
        stage.router.close().await;
        let save = posts(&tab, &form);
        settle().await;
        stage.clock.pass(MAX_LIFE);
        stage.router.open();
        assert_eq!(save.await.unwrap().status(), 200);
        assert_eq!(stage.watch.sent().len(), 2);
        stage.watch.assert_clean();
    });
}

/// Everybody has a new epoch after a switch, so a held page opens a new view, and a held save is
/// given back. That is so with a version and without one.
#[test]
fn after_a_switch_a_held_page_moves_and_a_held_save_is_given_back() {
    play(async {
        let stage = Stage::new().await;
        stage.moves_to(ANA, "steps").await;
        let mut held = vec![];
        for name in [ANA, BEN] {
            let tab = stage.opens(name, Show::Current).await;
            let form = tab.form().await;
            held.push((tab, form));
        }
        stage.router.close().await;
        let asks: Vec<_> = held
            .iter()
            .map(|(tab, form)| (gets(tab, "/"), posts(tab, form)))
            .collect();
        settle().await;
        stage.switch().await;
        stage.router.open();
        for (page, save) in asks {
            assert_eq!(stage.ours(&page.await.unwrap()), after_update());
            assert_eq!(stage.ours(&save.await.unwrap()), updated());
        }
        assert_eq!(stage.watch.sent().len(), 2);
        for (name, shows) in [(ANA, "steps"), (BEN, "the main app of release-2")] {
            let tab = stage.opens(name, Show::Current).await;
            assert_eq!(tab.shows("/").await, shows);
        }
        stage.watch.assert_clean();
    });
}

/// After a crash during a switch. If the database doesn't say, we don't guess.
#[test]
fn the_gate_starts_as_the_database_says() {
    for fault in [None, Some(LiveFault::Fails), Some(LiveFault::Lost)] {
        play(async {
            let mut stage = Stage::new().await;
            let live = &stage.live;
            match fault {
                None => live.close_gate(&World::Live).await.unwrap(),
                Some(fault) => live.faults.next(LiveCall::Gate, fault),
            }
            stage.restart().await;
            let tab = stage.opens(ANA, Show::Current).await;
            let held = gets(&tab, "/");
            settle().await;
            assert!(!held.is_finished(), "{fault:?}");
            assert!(stage.watch.leases().is_empty());
            stage.live.open_gate(&World::Live).await.unwrap();
            stage.router.open();
            assert_eq!(held.await.unwrap().status(), 200);
            stage.watch.assert_clean();
        });
    }
}

/// Closing twice, or opening an open gate, is what a repeated step of the switch does.
#[test]
fn the_gate_can_be_closed_and_opened_again() {
    play(async {
        let stage = Stage::new().await;
        let tab = stage.opens(ANA, Show::Current).await;
        for _ in 0..2 {
            stage.router.close().await;
            stage.router.close().await;
            let held = gets(&tab, "/");
            settle().await;
            assert!(!held.is_finished());
            stage.router.open();
            stage.router.open();
            assert_eq!(held.await.unwrap().status(), 200);
        }
        assert_eq!(tab.get("/").await.status(), 200);
        stage.watch.assert_clean();
    });
}

/// Pages are shown while a copy is taken. The save goes to the app afterwards, once, with a pass that is
/// made only then, or the watch complains.
#[test]
fn a_copy_holds_a_save_and_no_page() {
    play(async {
        let stage = Stage::new().await;
        let tab = stage.opens(ANA, Show::Current).await;
        let form = tab.form().await;
        stage.router.hold_saves().await;
        let save = posts(&tab, &form);
        settle().await;
        let begin = Instant::now();
        assert_eq!(tab.get("/").await.status(), 200);
        assert!(begin.elapsed().is_zero());
        assert!(!save.is_finished(), "it did not wait");
        assert_eq!(stage.watch.sent().len(), 2);
        stage.clock.pass(MAX_LIFE);
        stage.router.let_saves_go();
        assert_eq!(save.await.unwrap().status(), 200);
        assert_eq!(stage.watch.sent().len(), 3);
        stage.watch.assert_clean();
    });
}

/// A hostile version can have saves that never end. They cost each copy one second and not more. An
/// honest one that is slow keeps its pass and its answer.
#[test]
fn a_copy_gives_running_saves_one_second_and_cuts_nobody_off() {
    play(async {
        let stage = Stage::new().await;
        let tab = stage.opens(ANA, Show::Current).await;
        let form = tab.form().await;
        stage.watch.plan("/steps", Plan::Stays);
        let running = [posts(&tab, &form), posts(&tab, &form)];
        settle().await;
        assert_eq!(stage.watch.in_machines(), 2);
        let closed = stage.watch.closed_with().len();
        for _ in 0..2 {
            let begin = Instant::now();
            stage.router.hold_saves().await;
            assert_eq!(begin.elapsed(), Duration::from_secs(1));
            stage.router.let_saves_go();
            settle().await;
        }
        assert_eq!(stage.watch.in_machines(), 2);
        assert_eq!(stage.watch.closed_with().len(), closed, "a pass was ended");
        stage.watch.stays.add_permits(2);
        for save in running {
            assert_eq!(save.await.unwrap().status(), 200);
        }
        assert_eq!(stage.watch.sent().len(), 1 + 2);
        stage.watch.assert_clean();
    });
}

/// It can't save, so nobody waits for it, and nobody ends it.
#[test]
fn a_page_view_that_hangs_costs_a_copy_nothing() {
    play(async {
        let stage = Stage::new().await;
        let tab = stage.opens(ANA, Show::Current).await;
        stage.watch.plan("/stays", Plan::Stays);
        let hangs = gets(&tab, "/stays");
        settle().await;
        let begin = Instant::now();
        stage.router.hold_saves().await;
        assert!(begin.elapsed().is_zero());
        settle().await;
        assert_eq!(stage.watch.in_machines(), 1);
        stage.watch.stays.add_permits(1);
        assert_eq!(hangs.await.unwrap().status(), 200);
        assert_eq!(stage.watch.sent().len(), 1);
        stage.watch.assert_clean();
    });
}

/// Also when a switch closes the gate meanwhile: nobody waits ten seconds for each of the two.
#[test]
fn a_save_that_a_copy_holds_for_ten_seconds_is_given_back() {
    for with_a_switch in [false, true] {
        play(async {
            let stage = Stage::new().await;
            let tab = stage.opens(ANA, Show::Current).await;
            let form = tab.form().await;
            stage.router.hold_saves().await;
            let begin = Instant::now();
            let save = posts(&tab, &form);
            tokio::time::sleep(Duration::from_secs(6)).await;
            if with_a_switch {
                stage.router.close().await;
                stage.router.let_saves_go();
            }
            let answer = save.await.unwrap();
            assert_eq!(begin.elapsed().as_secs(), 10);
            let updating = OurPage::Updating { typed: hello() };
            assert_eq!(stage.ours(&answer), updating);
            assert_eq!(stage.watch.sent().len(), 1);
            stage.watch.assert_clean();
        });
    }
}

/// 200 may wait. Whoever only reads needs no place.
#[test]
fn held_saves_have_the_two_hundred_places_of_the_gate() {
    play(async {
        let stage = Stage::new().await;
        let tab = stage.opens(ANA, Show::Current).await;
        let form = tab.form().await;
        // One session may only have 16 requests at once.
        let mut others = vec![];
        for number in 0..13 {
            let key = stage.signs_in(ANA, &format!("session {number}")).await;
            let view = stage.router.view(&key, Show::Current).await.unwrap();
            let other = stage.enter(view).await;
            let form = other.form().await;
            others.push((other, form));
        }
        let before = stage.watch.sent().len();
        stage.router.hold_saves().await;
        let held = |number: usize| {
            let (other, form) = &others[number / 16];
            posts(other, form)
        };
        let waiting: Vec<_> = (0..200).map(held).collect();
        settle().await;
        let begin = Instant::now();
        let answer = posts(&tab, &form).await.unwrap();
        let updating = OurPage::Updating { typed: hello() };
        assert_eq!(stage.ours(&answer), updating);
        assert_eq!(tab.get("/").await.status(), 200);
        assert!(begin.elapsed().is_zero());
        assert_eq!(stage.watch.sent().len(), before + 1);
        stage.router.let_saves_go();
        for save in waiting {
            assert_eq!(save.await.unwrap().status(), 200);
        }
        stage.watch.assert_clean();
    });
}

/// It was written for the version that the person had before.
#[test]
fn a_held_save_is_given_back_when_the_person_has_another_version_now() {
    play(async {
        let stage = Stage::new().await;
        let tab = stage.opens(ANA, Show::Current).await;
        let form = tab.form().await;
        stage.router.hold_saves().await;
        let save = posts(&tab, &form);
        settle().await;
        stage.moves_to(ANA, "steps").await;
        stage.router.let_saves_go();
        assert_eq!(stage.ours(&save.await.unwrap()), updated());
        assert_eq!(stage.watch.sent().len(), 1);
        stage.watch.assert_clean();
    });
}

/// Pages that stay in their machine until the suite lets them go.
struct People {
    tab: Tab,
    form: String,
}

impl Visitors for People {
    fn one_comes(&self) {
        gets(&self.tab, "/stays");
    }

    fn one_saves(&self) {
        posts(&self.tab, &self.form);
    }

    fn saves_take_too_long(&self) -> Pin<Box<dyn Future<Output = ()> + Send + '_>> {
        Box::pin(tokio::time::sleep(Duration::from_secs(5)))
    }

    fn hold_takes_too_long(&self) -> Pin<Box<dyn Future<Output = ()> + Send + '_>> {
        Box::pin(tokio::time::sleep(Duration::from_secs(1)))
    }

    fn in_machines(&self) -> usize {
        self.tab.stage.watch.in_machines()
    }

    fn one_is_done(&self) {
        self.tab.stage.watch.stays.add_permits(1);
    }

    fn settle(&self) -> Pin<Box<dyn Future<Output = ()> + Send + '_>> {
        Box::pin(settle())
    }
}

#[test]
fn the_router_passes_the_suite_of_the_gate() {
    play(suite::gate::run(async || {
        let stage = Stage::new().await;
        let tab = stage.opens(ANA, Show::Current).await;
        let form = tab.form().await;
        for path in ["/stays", "/steps"] {
            stage.watch.plan(path, Plan::Stays);
        }
        Setup {
            gate: stage.router.clone(),
            visitors: Arc::new(People { tab, form }),
        }
    }));
}

/// Tasks that count themselves, so that an order knows when it is over.
#[derive(Default)]
struct Everybody {
    begun: usize,
    done: Arc<AtomicUsize>,
}

impl Everybody {
    fn begins(&mut self, task: impl Future<Output = ()> + Send + 'static) {
        self.begun += 1;
        let done = self.done.clone();
        tokio::spawn(async move {
            task.await;
            done.fetch_add(1, Ordering::SeqCst);
        });
    }

    async fn play(&self, stage: &Stage, order: &mut Order) {
        let is_over = || self.done.load(Ordering::SeqCst) == self.begun;
        let settles = async |only_time_helps: bool| {
            let time = if only_time_helps { 1000 } else { 1 };
            tokio::time::sleep(Duration::from_millis(time)).await;
        };
        order.play(&stage.turns, is_over, settles).await;
    }
}

/// The router's gate, then the database's, then the one moment that decides, and back.
async fn switches(stage: Stage) {
    let turn = async |name: &str| stage.turns.turn(format!("switch: {name}")).await;
    turn("close the router").await;
    stage.router.close().await;
    stage.watch.machines_must_be_empty(true);
    turn("in the database").await;
    stage.live.close_gate(&World::Live).await.unwrap();
    turn("in the database").await;
    stage.live.open_gate(&World::Live).await.unwrap();
    stage.switch().await;
    turn("open the router").await;
    stage.watch.machines_must_be_empty(false);
    stage.router.open();
}

/// A page view, a save that needs its machine for a while, and a switch. The watch says if somebody is in a machine
/// while the gate is closed, if the save cannot save, or if a pass is not for the live release.
#[test]
fn a_page_a_save_and_a_switch_in_every_order() {
    in_every_order(|order| {
        play(async {
            let stage = Stage::new().await;
            stage.moves_to(ANA, "steps").await;
            let ana = stage.opens(ANA, Show::Current).await;
            let ben = stage.opens(BEN, Show::Current).await;
            let form = ben.form().await;
            stage.watch.plan("/steps", Plan::Saves);
            stage.turns.hold(true);
            let answers = Arc::new(Mutex::new(Vec::<(&str, Response<Vec<u8>>)>::new()));
            let mut everybody = Everybody::default();
            let (page, seen) = (gets(&ana, "/page"), answers.clone());
            everybody.begins(async move {
                let answer = page.await.unwrap();
                seen.lock().unwrap().push(("page", answer));
            });
            let (save, seen) = (posts(&ben, &form), answers.clone());
            everybody.begins(async move {
                let answer = save.await.unwrap();
                seen.lock().unwrap().push(("save", answer));
            });
            everybody.begins(switches(stage.clone()));
            everybody.play(&stage, order).await;
            stage.turns.hold(false);

            let sent = stage.watch.sent();
            let count = |path: &str| sent.iter().filter(|one| one.request.path == path).count();
            for (who, answer) in answers.lock().unwrap().iter() {
                let is_shown = answer.status() == 200;
                let path = if *who == "page" { "/page" } else { "/steps" };
                // A page view that the gate ended was sent once more. A save never is.
                let is_view = *who == "page";
                assert!(count(path) <= 1 + usize::from(is_view), "{who}");
                assert!(count(path) > 0 || !is_shown, "{who}");
                if !is_shown {
                    let over = [after_update(), updated()];
                    let over = &over[usize::from(*who == "save")];
                    assert_eq!(stage.ours(answer), *over);
                }
            }
            assert_eq!(answers.lock().unwrap().len(), 2);
            let gate = stage.live.gate(&World::Live).await;
            assert_eq!(gate, Ok(Gate::Open));
            stage.watch.assert_clean();
            let tab = stage.opens(BEN, Show::Current).await;
            assert_eq!(text(&tab.get("/").await), "the main app of release-2");
        });
    });
}

/// The watch says if the app wants to save while the database is paused. Nobody hears of the copy: both
/// have their page, and each request was sent once.
#[test]
fn a_page_a_save_and_a_copy_in_every_order() {
    in_every_order(|order| {
        play(async {
            let stage = Stage::new().await;
            let tab = stage.opens(ANA, Show::Current).await;
            let form = tab.form().await;
            stage.watch.plan("/steps", Plan::Saves);
            stage.turns.hold(true);
            let mut everybody = Everybody::default();
            for asks in [gets(&tab, "/page"), posts(&tab, &form)] {
                everybody.begins(async move {
                    assert_eq!(asks.await.unwrap().status(), 200);
                });
            }
            let copy = stage.clone();
            everybody.begins(async move {
                let turn = async |name: &str| copy.turns.turn(format!("copy: {name}")).await;
                turn("hold saves").await;
                copy.router.hold_saves().await;
                turn("pause the database").await;
                copy.live.close_gate(&World::Live).await.unwrap();
                turn("open the database").await;
                copy.live.open_gate(&World::Live).await.unwrap();
                turn("let saves go").await;
                copy.router.let_saves_go();
            });
            everybody.play(&stage, order).await;
            assert_eq!(stage.watch.sent().len(), 1 + 2);
            stage.watch.assert_clean();
        });
    });
}

/// Two switches' worth of closing and opening while people come and go: nobody is forgotten.
#[test]
fn nobody_waits_for_ever_in_any_order() {
    in_every_order(|order| {
        play(async {
            let stage = Stage::new().await;
            let tab = stage.opens(ANA, Show::Current).await;
            stage.turns.hold(true);
            let mut everybody = Everybody::default();
            for path in ["/one", "/two"] {
                let page = gets(&tab, path);
                everybody.begins(async move {
                    assert_eq!(page.await.unwrap().status(), 200);
                });
            }
            let gate = stage.clone();
            everybody.begins(async move {
                for _ in 0..2 {
                    gate.turns.turn("close").await;
                    gate.router.close().await;
                    gate.watch.machines_must_be_empty(true);
                    gate.turns.turn("open").await;
                    gate.watch.machines_must_be_empty(false);
                    gate.router.open();
                }
            });
            everybody.play(&stage, order).await;
            // Some were ended by the gate and asked again.
            assert!(stage.watch.sent().len() >= 2);
            stage.watch.assert_clean();
        });
    });
}
