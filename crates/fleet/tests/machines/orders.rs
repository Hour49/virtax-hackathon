//! Plays several people at once, in every order that the test allows.
//!
//! Every call to the platform and to the ledger is held back. When everybody waits, the test lets
//! exactly one call go on, and looks again. Then it starts from the beginning and picks another one.
//! The first order lets the call go that waited longest. The next ones differ from that in one place,
//! then in two, and so on.

use crate::stage::{Stage, play, settle};
use actors::Actor;
use std::time::Duration;

/// All orders with up to so many differences are always played.
const FEWEST_DIFFERENCES: usize = 2;
/// Beyond that we stop after so many orders, also in the middle.
const ENOUGH: usize = 1500;

pub mod actors {
    use std::future::Future;
    use std::pin::Pin;

    /// Somebody who does something at the same time as the others.
    pub struct Actor {
        pub name: &'static str,
        pub does: Pin<Box<dyn Future<Output = ()> + Send>>,
    }

    pub fn actor(name: &'static str, does: impl Future<Output = ()> + Send + 'static) -> Actor {
        let does = Box::pin(does);
        Actor { name, does }
    }
}

/// Which waiting call goes next, each time that there was a choice.
#[derive(Default)]
pub struct Order {
    /// What was picked, and out of how many.
    picked: Vec<(usize, usize)>,
    next: usize,
    log: Vec<String>,
}

impl Order {
    fn pick(&mut self, waiting: &[String]) -> usize {
        if self.next == self.picked.len() {
            self.picked.push((0, waiting.len()));
        }
        let (number, of) = self.picked[self.next];
        assert_eq!(of, waiting.len(), "the same order must play the same way");
        self.next += 1;
        self.log.push(waiting[number].clone());
        number
    }

    /// The next order with at most this many differences. `None`: there is none. The other answer
    /// says if there are more orders with more differences.
    fn after(mut self, most: usize) -> (Option<Self>, bool) {
        let mut is_cut = false;
        while let Some((number, of)) = self.picked.pop() {
            let before = self.picked.iter().filter(|(number, _)| *number > 0).count();
            if number + 1 < of {
                if before < most {
                    self.picked.push((number + 1, of));
                    let picked = std::mem::take(&mut self.picked);
                    let mut next = Self::default();
                    next.picked = picked;
                    return (Some(next), is_cut);
                }
                is_cut = true;
            }
        }
        (None, is_cut)
    }
}

impl Drop for Order {
    fn drop(&mut self) {
        if std::thread::panicking() {
            eprintln!("in this order:\n  {}", self.log.join("\n  "));
        }
    }
}

/// Plays the scene again and again, each time in another order.
pub fn in_every_order(scene: impl AsyncFn(&mut Order)) {
    let mut played = 0;
    for most in 0.. {
        let mut is_cut = false;
        let mut next = Some(Order::default());
        while let Some(mut order) = next {
            if most > FEWEST_DIFFERENCES && played >= ENOUGH {
                eprintln!("{played} orders: all with up to {} differences", most - 1);
                return;
            }
            play(scene(&mut order));
            played += 1;
            let (after, more) = order.after(most);
            is_cut |= more;
            next = after;
        }
        if !is_cut {
            eprintln!("{played} orders: all there are");
            return;
        }
    }
}

impl Order {
    /// Everybody begins and ends in this order. The calls after that are not held back.
    pub async fn play(&mut self, stage: &Stage, actors: Vec<Actor>) {
        stage.watch.hold(true);
        let mut running = Vec::new();
        for Actor { name, does } in actors {
            let watch = stage.watch.clone();
            running.push(tokio::spawn(async move {
                watch.turn(format!("{name} begins")).await;
                does.await;
            }));
        }
        let mut waited = 0;
        loop {
            settle().await;
            if running.iter().all(tokio::task::JoinHandle::is_finished) {
                break;
            }
            let waiting = stage.watch.waiting();
            if waiting.is_empty() {
                // They wait for a time limit.
                waited += 1;
                assert!(waited < 200, "nobody goes on");
                tokio::time::sleep(Duration::from_secs(1)).await;
            } else {
                stage.watch.let_go(self.pick(&waiting));
            }
        }
        stage.watch.hold(false);
        for actor in running {
            if let Err(error) = actor.await {
                std::panic::resume_unwind(error.into_panic());
            }
        }
        settle().await;
        stage.assert_clean();
    }
}

/// The explorer itself: with two people who make two calls each, there are six orders.
#[test]
fn every_order_is_played_once() {
    use std::sync::Mutex;
    let seen = Mutex::new(Vec::new());
    in_every_order(async |order| {
        let stage = Stage::empty();
        let actors = ["a", "b"].map(|name| {
            let watch = stage.watch.clone();
            actors::actor(name, async move {
                watch.turn(format!("{name} goes on")).await;
            })
        });
        order.play(&stage, actors.into()).await;
        seen.lock().unwrap().push(order.log.clone());
    });
    let mut seen = seen.into_inner().unwrap();
    seen.sort();
    seen.dedup();
    assert_eq!(seen.len(), 6);
}
