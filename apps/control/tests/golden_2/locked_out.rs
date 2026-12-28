//! A switch that is not over holds everybody's pages. Once everything answers again, people have to get in soon, however
//! long the update had waited before.

use crate::by_itself::{is_in, starts};
use crate::shell::status;
use crate::town::{Town, VISITOR};
use std::time::Duration;
use tokio::time::{Instant, sleep};
use yours_core::version::UpdateState;
use yours_testkit::build::release;
use yours_testkit::fleet::{FleetCall, FleetFault};
use yours_testkit::live::{LiveCall, LiveFault};

const A_SECOND: Duration = Duration::from_secs(1);
/// The first pause of the update is 5 seconds, and the router holds a page for 10.
const SOON: u64 = 30;

/// For so many seconds nobody can open the app, although the database answers again.
async fn locked_out_after(tries_without_room: usize) -> u64 {
    let town = Town::new().await;
    let clock = town.clock.clone();
    let time = tokio::spawn(async move {
        loop {
            sleep(A_SECOND).await;
            clock.pass(1);
        }
    });
    let (work, _background) = starts(&town);
    work.begin(&release("release-2")).await.unwrap();
    is_in(&town, UpdateState::Ready).await;
    // So often there is no room for the new main app. Nobody's page is held for that.
    for _ in 0..tries_without_room {
        town.fleet.faults.next(FleetCall::Lease, FleetFault::Full);
    }
    // Then there is. While the switch holds the pages, the database gives no answer three times.
    town.live.faults.next(LiveCall::CloseGate, LiveFault::Fails);
    for _ in 0..2 {
        town.live.faults.next(LiveCall::OpenGate, LiveFault::Fails);
    }
    while town.live.faults.left() > 0 {
        sleep(A_SECOND).await;
    }
    assert_eq!(town.fleet.faults.left(), 0);
    let answers_again = Instant::now();
    while status(&town.page(VISITOR).await) != "200" {
        sleep(A_SECOND / 10).await;
    }
    time.abort();
    answers_again.elapsed().as_secs()
}

#[tokio::test(start_paused = true)]
async fn everybody_gets_in_soon_after_the_database_answers_again() {
    for tries_without_room in [0, 1, 6] {
        let seconds = locked_out_after(tries_without_room).await;
        println!("SAYS {tries_without_room} tries without room, then locked out for {seconds} s");
        assert!(
            seconds <= SOON,
            "after {tries_without_room} tries without room, everybody was locked out for {seconds} s"
        );
    }
}
