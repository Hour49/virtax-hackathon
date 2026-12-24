//! What one visitor can cost the others: silent, slow and too many connections, on both listeners.

use crate::serve::{APP, Held, LIMITS, MANAGE, program};
use crate::stage::{Named, get, read_all, soon, status};
use control::shell::serve::{ANSWER_TIME, CutOff, MOST_CONNECTIONS};
use control::shell::site::{Answered, Site};
use http::{Request, Response};
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::time::{Instant, sleep};

const A_MOMENT: Duration = Duration::from_millis(1);
const LONG_PAGE: usize = 1 << 20;

/// Far more than fits between the server and a visitor who doesn't read.
struct LongPage;

impl Site for LongPage {
    fn answer<'a>(&'a self, _: Request<Vec<u8>>) -> Answered<'a> {
        Box::pin(async { Response::new(vec![b'x'; LONG_PAGE]) })
    }
}

/// Nothing at all, or one byte each second: the whole head has the same time as a body.
#[tokio::test(start_paused = true)]
async fn a_head_that_does_not_come_ends_the_connection() {
    let app = Named::new("app");
    let program = program(app.clone(), vec![]);
    for street in [&program.public, &program.data] {
        for drips in [false, true] {
            let started = Instant::now();
            let (mut answer, mut sender) = tokio::io::split(street.connect().unwrap());
            let drip = tokio::spawn(async move {
                while drips && sender.write_all(b"G").await.is_ok() {
                    sleep(Duration::from_secs(1)).await;
                }
                sender
            });
            let mut rest = Vec::new();
            let _ = soon(answer.read_to_end(&mut rest)).await;
            drip.abort();
            assert_eq!(started.elapsed(), LIMITS.request_time, "drips: {drips}");
        }
    }
    assert_eq!(app.count(), 0);
}

#[tokio::test(start_paused = true)]
async fn a_head_that_never_ends_is_cut() {
    let app = Named::new("app");
    let program = program(app.clone(), vec![]);
    let long = format!("x-long: {}\r\n", "x".repeat(200 * 1024));
    let many: String = (0..100).map(|n| format!("x-{n}: 1\r\n")).collect();
    for street in [&program.public, &program.data] {
        for headers in [&long, &many] {
            let ask = format!("GET / HTTP/1.1\r\nHost: {APP}\r\n{headers}\r\n");
            assert_eq!(status(&street.ask(ask.as_bytes()).await), "431");
        }
    }
    assert_eq!(app.count(), 0);
}

/// The next visitor waits until one of the silent ones is given up. The other listener has room of
/// its own.
#[tokio::test(start_paused = true)]
async fn silent_connections_do_not_close_the_door_for_long() {
    let program = program(Named::new("app"), vec![]);
    for (full, free) in [
        (&program.public, &program.data),
        (&program.data, &program.public),
    ] {
        let silent: Vec<_> = (0..MOST_CONNECTIONS).map(|_| full.connect()).collect();
        sleep(A_MOMENT).await;
        let asked = Instant::now();
        assert_ne!(status(&free.ask(&get(APP)).await), "no answer");
        assert_eq!(asked.elapsed(), Duration::ZERO);
        assert_ne!(status(&full.ask(&get(APP)).await), "no answer");
        assert!(asked.elapsed() <= LIMITS.request_time);
        drop(silent);
    }
}

#[tokio::test(start_paused = true)]
async fn only_so_many_requests_run_at_once() {
    let held = Arc::new(Held::default());
    let program = program(held.clone(), vec![]);
    let mut pages = Vec::new();
    for _ in 0..=MOST_CONNECTIONS {
        let mut page = program.public.connect().unwrap();
        page.write_all(&get(APP)).await.unwrap();
        pages.push(page);
    }
    sleep(A_MOMENT).await;
    assert_eq!(held.count(), MOST_CONNECTIONS);
    // One of them leaves, and the last one gets in.
    drop(pages.remove(0));
    sleep(A_MOMENT).await;
    assert_eq!(held.count(), MOST_CONNECTIONS + 1);
}

/// Otherwise a few visitors who don't read would keep their connections for ever.
#[tokio::test(start_paused = true)]
async fn an_answer_that_nobody_takes_is_given_up() {
    let program = program(Arc::new(LongPage), vec![]);
    let mut slow = program.public.connect().unwrap();
    let mut stuck = program.public.connect().unwrap();
    for page in [&mut slow, &mut stuck] {
        page.write_all(&get(APP)).await.unwrap();
    }
    // Slow, but within the time.
    sleep(ANSWER_TIME / 2).await;
    assert!(read_all(&mut slow).await.len() > LONG_PAGE);
    sleep(ANSWER_TIME / 2 + A_MOMENT).await;
    assert!(read_all(&mut stuck).await.len() < LONG_PAGE);
}

/// Every place is taken by somebody who doesn't read. The next visitor waits, and then gets in.
#[tokio::test(start_paused = true)]
async fn visitors_who_take_no_answer_give_their_places_back() {
    let program = program(Arc::new(LongPage), vec![]);
    let mut stuck = Vec::new();
    for _ in 0..MOST_CONNECTIONS {
        let mut page = program.public.connect().unwrap();
        page.write_all(&get(APP)).await.unwrap();
        stuck.push(page);
        // One after the other, so that they are not all built at once.
        sleep(A_MOMENT).await;
    }
    let asked = Instant::now();
    assert_ne!(status(&program.public.ask(&get(MANAGE)).await), "no answer");
    assert!(!asked.elapsed().is_zero() && asked.elapsed() <= ANSWER_TIME);
}

/// Somebody else's connection broke while it came in. A running request goes on.
#[tokio::test(start_paused = true)]
async fn a_failed_accept_ends_no_running_request() {
    let held = Arc::new(Held::default());
    let program = program(held.clone(), vec![]);
    let mut page = program.public.connect().unwrap();
    page.write_all(&get(APP)).await.unwrap();
    sleep(A_MOMENT).await;
    assert_eq!(held.count(), 1);
    for _ in 0..3 {
        program.public.fail();
    }
    sleep(Duration::from_secs(1)).await;
    held.let_go();
    assert_eq!(status(&read_all(&mut page).await), "200");
}

/// The page was saved and built. The stop has to wait until the visitor has it.
#[tokio::test(start_paused = true)]
async fn a_stop_waits_until_an_answer_is_sent() {
    let program = program(Arc::new(LongPage), vec![]);
    let mut page = program.public.connect().unwrap();
    page.write_all(&get(APP)).await.unwrap();
    sleep(A_MOMENT).await;
    let stop = tokio::spawn(program.shell.stop());
    sleep(A_MOMENT).await;
    assert!(read_all(&mut page).await.len() > LONG_PAGE);
    assert_eq!(soon(stop).await.unwrap(), CutOff::default());
}

#[tokio::test(start_paused = true)]
async fn an_answer_that_a_stop_cuts_off_is_counted() {
    let program = program(Arc::new(LongPage), vec![]);
    let mut page = program.public.connect().unwrap();
    page.write_all(&get(APP)).await.unwrap();
    sleep(A_MOMENT).await;
    let asked = Instant::now();
    let cut_off = soon(program.shell.stop()).await;
    assert_eq!((cut_off.requests, asked.elapsed()), (1, LIMITS.stop_time));
}

/// Half a head is no request, so a stop doesn't wait for the rest.
#[tokio::test(start_paused = true)]
async fn a_stop_does_not_wait_for_half_a_request() {
    let program = program(Named::new("app"), vec![]);
    let mut fresh = program.public.connect().unwrap();
    fresh.write_all(b"GET / HT").await.unwrap();
    let mut used = program.public.connect().unwrap();
    let first = format!("GET / HTTP/1.1\r\nHost: {MANAGE}\r\n\r\nGET / HT");
    used.write_all(first.as_bytes()).await.unwrap();
    sleep(A_MOMENT).await;
    assert_eq!(program.manage.count(), 1);
    let asked = Instant::now();
    assert_eq!(soon(program.shell.stop()).await, CutOff::default());
    assert_eq!(asked.elapsed(), Duration::ZERO);
}
