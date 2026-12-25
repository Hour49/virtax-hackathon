//! An app that hangs, and one that never starts. The clock stands still, and jumps as soon as everybody only waits. So these
//! times cost nothing, and what has passed is exactly what somebody would wait.

use super::Container;
use crate::docker::{NoWay, Pages};
use control::router::Settings;
use control::shell::serve::Connection;
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt, DuplexStream, duplex};
use tokio::sync::mpsc;
use tokio::time::{Instant, timeout};
use yours_core::Answer;
use yours_core::ids::MachineId;
use yours_core::ports::guest::{DialError, Method, PageRequest};

/// The test is the app and gets the other end of each connection. While nobody is there to get it, the app is still starting.
struct Visits(mpsc::UnboundedSender<DuplexStream>);

impl Pages for Visits {
    fn connect(&self) -> Answer<'_, Box<dyn Connection>, NoWay> {
        let (ours, its) = duplex(1 << 10);
        let taken = self.0.send(its);
        Box::pin(async {
            taken.map_err(|_| NoWay::NotTaken)?;
            Ok(Box::new(ours) as Box<dyn Connection>)
        })
    }
}

/// One page at a time comes out of a container. So everybody else who uses this version waits for the one that hangs.
#[tokio::test(start_paused = true)]
async fn an_app_that_hangs_holds_the_next_page_no_longer_than_the_router_waits() {
    let (visits, mut visitors) = mpsc::unbounded_channel();
    let container = Container::new(Arc::new(Visits(visits)), vec![]);
    let machine = MachineId::new("machine-1").unwrap();
    let request = PageRequest {
        method: Method::Get,
        path: "/".to_owned(),
        headers: vec![],
        body: vec![],
    };
    let answer = b"HTTP/1.1 200 OK\r\n\r\nhere";
    let began = Instant::now();
    let app = async {
        // It takes the first question, and never answers.
        let hangs = visitors.recv().await;
        let mut next = visitors.recv().await.unwrap();
        let waited = began.elapsed();
        let asked = next.read(&mut [0; 1 << 10]).await.unwrap();
        assert_ne!(asked, 0, "nobody asked for the next page");
        next.write_all(answer).await.unwrap();
        (waited, hangs)
    };
    let page = || container.page(&machine, &request);
    let (first, next, (waited, _hangs)) = tokio::join!(page(), page(), app);
    let why = "it takes too long".to_owned();
    assert_eq!(first.err(), Some(DialError::NoAnswer { why }));
    assert_eq!(next.map(|page| page.body), Ok(b"here".to_vec()));
    let router = Settings::new("http", "localhost").answer_time;
    assert_eq!(waited.as_secs(), router.as_secs());
}

/// The start ends with these words. A slow computer has the whole minute.
#[tokio::test(start_paused = true)]
async fn an_app_that_never_starts_is_given_up_after_a_minute() {
    let (visits, _) = mpsc::unbounded_channel();
    let container = Container::new(Arc::new(Visits(visits)), vec![]);
    let began = Instant::now();
    // The hour is only there so that a fault ends the test.
    let up = timeout(Duration::from_secs(3600), container.is_up()).await;
    let why = "it did not start within 60 s".to_owned();
    assert_eq!(up, Ok(Err(why)));
    assert_eq!(began.elapsed().as_secs(), 60);
}
