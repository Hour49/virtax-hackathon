//! X11c on real Postgres, with the doorman's real time limits: does an honest person only wait while other
//! machines flood the database, or do their requests fail? `../run.sh` starts the database.
//!
//! The times are of a busy desktop and not for publishing.

use crate::room::{ANA, BEN, CEM, Room, WORK_OF_BEN, doorman_limits};
use crate::{Attack, Defence};
use serde_json::{Value, json};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::{Duration, Instant};
use tokio::sync::Semaphore;
use tokio::task::JoinSet;
use yours_adapter_postgres::v1::Postgres;
use yours_core::secret::Secret;
use yours_core::serves::World;

const FLOOD: Duration = Duration::from_secs(6);
/// The longest text of a message in plain letters, and how many of them fit into a list: 400 KiB.
const LONGEST: usize = 8192;
const IN_A_LIST: usize = 50;

/// As in `apps/doorman/src/settings.rs`.
fn real_limits() -> doorman::Limits {
    doorman::Limits {
        identity_timeout: Duration::from_millis(1500),
        request_timeout: Duration::from_secs(5),
        control_timeout: Duration::from_secs(2),
        ..doorman_limits()
    }
}

struct Ben {
    milliseconds: Vec<u128>,
    failed: usize,
}

impl Ben {
    /// He asks for his work again and again, one request after another.
    async fn asks(room: &Room, pass: &str, how_long: Duration) -> Self {
        let headers = format!("X-App-Pass: {pass}\r\n");
        let mut ben = Self {
            milliseconds: vec![],
            failed: 0,
        };
        let end = Instant::now() + how_long;
        while Instant::now() < end {
            let start = Instant::now();
            let got = room.asks(BEN, "/v1/submissions", &headers).await;
            ben.milliseconds.push(start.elapsed().as_millis());
            if !got.is_some_and(|got| got.status == 200 && got.body.contains(WORK_OF_BEN)) {
                ben.failed += 1;
            }
        }
        ben.milliseconds.sort_unstable();
        ben
    }

    fn says(&self, what: &str, attackers: usize, answered: usize) {
        let asked = self.milliseconds.len();
        let line = json!({
            "attack": "X11c on Postgres", "what": what, "hostile_machines": attackers,
            "their_answers": answered, "honest_requests": asked, "failed": self.failed,
            "middle_ms": self.milliseconds[asked / 2], "longest_ms": self.milliseconds[asked - 1],
        });
        println!("measured {line}");
    }
}

/// Every machine keeps 8 requests running, on two pages.
async fn floods(
    room: &Arc<Room>,
    attackers: &'static [&'static str],
    path: &'static str,
    ben: &str,
) -> (Ben, usize) {
    static ROUND: AtomicUsize = AtomicUsize::new(0);
    let round = ROUND.fetch_add(1, Ordering::Relaxed);
    let (over, answered) = (
        Arc::new(AtomicBool::new(false)),
        Arc::new(AtomicUsize::new(0)),
    );
    let mut flood = JoinSet::new();
    for name in attackers {
        for page in 0..2 {
            let pass = room.opens(name, &format!("{name}-{round}-{page}"));
            for _ in 0..4 {
                let headers = format!("X-App-Pass: {pass}\r\n");
                let (room, over, answered) = (room.clone(), over.clone(), answered.clone());
                flood.spawn(async move {
                    while !over.load(Ordering::Relaxed) {
                        // Too long an answer is refused after the database did its work.
                        if room.asks(name, path, &headers).await.is_some() {
                            answered.fetch_add(1, Ordering::Relaxed);
                        }
                    }
                });
            }
        }
    }
    let seen = Ben::asks(room, ben, FLOOD).await;
    over.store(true, Ordering::Relaxed);
    flood.join_all().await;
    (seen, answered.load(Ordering::Relaxed))
}

async fn fills_the_list(room: Arc<Room>, name: &'static str) {
    let text = "x".repeat(LONGEST);
    let pass = room.opens(name, &format!("{name}-writes"));
    for step in 1..=IN_A_LIST {
        assert_eq!(room.sends_a_message(name, &pass, step, &text).await, 201);
    }
    let list = room.messages(name).await.unwrap();
    assert!(list.iter().all(|row| row["text"] == text.as_str()));
    assert_eq!(list.len(), IN_A_LIST);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "needs the database of evidence/attacks/run.sh"]
async fn an_honest_person_during_a_flood() {
    let url = Secret::new(std::env::var("ATTACKS_DATABASE_URL").unwrap());
    let live = Postgres::connect(vec![(World::Live, url)]).await.unwrap();
    // The pool of the adapter has the limit here, so the wrapper has none.
    let room = Room::with(Arc::new(live), Semaphore::MAX_PERMITS, real_limits(), &[]).await;
    let room = Arc::new(room);
    let pass = room.opens(BEN, "page-of-ben");
    let mut failed = 0;

    let alone = Ben::asks(&room, &pass, Duration::from_secs(2)).await;
    alone.says("nobody else", 0, 0);
    failed += alone.failed;
    const TWO: &[&str] = &[ANA, CEM];
    const FIVE: &[&str] = &[ANA, CEM, "pupil-4", "pupil-5", "pupil-6"];
    let (ben, answered) = floods(&room, TWO, "/v1/submissions", &pass).await;
    ben.says("short lists", TWO.len(), answered);
    failed += ben.failed;

    let before = room.messages("teacher-1").await.unwrap();
    let pass_of_ana = room.opens(ANA, "ana-attacks");
    for step in 1..=60 {
        let status = room.sends_a_message(ANA, &pass_of_ana, step, "x").await;
        assert_eq!(status, if step <= 50 { 201 } else { 403 }, "message {step}");
    }
    pushes_messages_out(&room, &before, &[&[]]).await;

    // The longest lists that people can have. Nobody could fill them in one day.
    room.store.limits_senders.store(false, Ordering::Relaxed);
    let mut writing = JoinSet::new();
    for name in FIVE {
        writing.spawn(fills_the_list(room.clone(), name));
    }
    writing.join_all().await;
    for attackers in [TWO, FIVE] {
        let (ben, answered) = floods(&room, attackers, "/v1/messages", &pass).await;
        ben.says("lists of 400 KiB", attackers.len(), answered);
        failed += ben.failed;
    }
    assert_eq!(failed, 0, "honest requests that failed");

    // All these messages went to one teacher.
    pushes_messages_out(&room, &before, &[&[Defence::LimitForEachSender]]).await;
}

/// The teacher's list can be read in any case. Are the messages from before the attack still there?
async fn pushes_messages_out(
    room: &Room,
    before: &[Value],
    without: &'static [&'static [Defence]],
) {
    let attack = Attack {
        name: "X11d",
        what: "on real Postgres: messages from pupils' machines, so that the teacher's older ones are gone from the list",
        without,
        works: |without| !without.is_empty(),
    };
    let after = room.messages("teacher-1").await.unwrap();
    attack
        .runs(async |_| before.iter().any(|row| !after.contains(row)))
        .await;
}
