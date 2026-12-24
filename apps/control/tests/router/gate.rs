//! The gate during the switch of an update (spec 03, "The gate"; spec 05, "Switch").

use crate::forms::given_back;
use crate::stage::{ANA, BEN, Plan, Stage, Tab, hello, play, settle, text};
use control::router::{GivenBack, OurPage, Show};
use http::Response;
use std::future::Future;
use std::pin::Pin;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::task::JoinHandle;
use tokio::time::Instant;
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

fn updated() -> OurPage {
    given_back(GivenBack::AppUpdated, &[("text", "hello")])
}

/// Running pages finish, and so do their saves. New ones wait, and nobody waits for ever.
#[test]
fn closing_waits_for_running_pages_and_holds_new_ones() {
    play(async {
        let stage = Stage::new().await;
        let tab = stage.opens(ANA, Show::Current).await;
        stage.watch.plan("/page", Plan::Saves);
        stage.turns.hold(true);
        let running = gets(&tab, "/page");
        // Whatever the router reads first, it goes on until the page is on its way to a machine.
        settle().await;
        while stage.turns.waiting() != ["send /page"] {
            stage.turns.let_go(0);
            settle().await;
        }
        let router = stage.router.clone();
        let closes = tokio::spawn(async move { router.close().await });
        settle().await;
        let held = gets(&tab, "/");
        settle().await;
        assert!(!closes.is_finished(), "a page is still running");
        assert_eq!(stage.turns.waiting(), ["send /page"]);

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

/// Also when the page fails, or the visitor leaves.
#[test]
fn a_running_page_that_ends_badly_does_not_keep_the_gate() {
    play(async {
        let stage = Stage::new().await;
        let tab = stage.opens(ANA, Show::Current).await;
        stage.watch.plan("/never", Plan::Never);
        let leaves = gets(&tab, "/never");
        let fails = gets(&tab, "/never");
        settle().await;
        leaves.abort();
        let begin = Instant::now();
        stage.router.close().await;
        assert!(begin.elapsed() < Duration::from_secs(MAX_LIFE));
        assert_eq!(stage.watch.sent().len(), 2);
        assert_eq!(fails.await.unwrap().status(), 502);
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
            assert_eq!(stage.ours(&page.await.unwrap()), OurPage::Moved);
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

/// Pages that stay in their machine until the suite lets them go.
struct People {
    tab: Tab,
}

impl Visitors for People {
    fn one_comes(&self) {
        gets(&self.tab, "/stays");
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
        stage.watch.plan("/stays", Plan::Stays);
        let tab = stage.opens(ANA, Show::Current).await;
        Setup {
            gate: stage.router.clone(),
            visitors: Arc::new(People { tab }),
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

/// A page that saves while it runs, a save, and a switch. The watch says if somebody is in a machine
/// while the gate is closed, if the page cannot save, or if a pass is not for the live release.
#[test]
fn a_page_a_save_and_a_switch_in_every_order() {
    in_every_order(|order| {
        play(async {
            let stage = Stage::new().await;
            stage.moves_to(ANA, "steps").await;
            let ana = stage.opens(ANA, Show::Current).await;
            let ben = stage.opens(BEN, Show::Current).await;
            let form = ben.form().await;
            stage.watch.plan("/page", Plan::Saves);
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
                assert_eq!(count(path), usize::from(is_shown), "{who}");
                if !is_shown {
                    let over = [OurPage::Moved, updated()];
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
            assert_eq!(stage.watch.sent().len(), 2);
            stage.watch.assert_clean();
        });
    });
}
