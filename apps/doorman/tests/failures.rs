use std::io::Write;
use std::sync::{Arc, Mutex};

use tokio::io::AsyncWriteExt;
use yours_core::ports::guest::IdentityError;

use super::support::backend::Mode;
use super::support::*;

async fn unfinished_request(prefix: &[u8]) {
    let mut f = Fixture::new(Mode::Ok).await;
    let mut slow = f.connect().await;
    f.identify("fork-a").await;
    drive(slow.write_all(prefix)).await.unwrap();
    settle().await;
    assert!(f.calls.try_recv().is_err());
    f.no_forward().await;
    let mut other = f.connect_from("127.0.0.2").await;
    f.identify("fork-b").await;
    drive(other.write_all(&get())).await.unwrap();
    f.identify("fork-b").await;
    assert_eq!(status(&read_all(&mut other).await), Some(200));
    tokio::time::advance(DEADLINE + std::time::Duration::from_millis(1)).await;
    refused(&read_all(&mut slow).await);
    assert_eq!(
        f.control.requests().len(),
        1,
        "incomplete request reached control"
    );
    assert_eq!(f.control.connections(), 1);
}

#[tokio::test(start_paused = true)]
async fn incomplete_content_length_body_expires_while_others_work() {
    unfinished_request(
        b"POST /v1/messages HTTP/1.1\r\nHost: guest\r\nContent-Length: 8\r\n\r\nabc",
    )
    .await;
}

#[tokio::test(start_paused = true)]
async fn chunked_body_without_terminator_expires_while_others_work() {
    unfinished_request(b"POST /v1/messages HTTP/1.1\r\nHost: guest\r\nTransfer-Encoding: chunked\r\n\r\n3\r\nabc\r\n").await;
}

#[tokio::test(start_paused = true)]
async fn incomplete_headers_expire_while_others_work() {
    unfinished_request(b"GET /v1/me HTTP/1.1\r\nHost:").await;
}

#[tokio::test(start_paused = true)]
async fn silent_connections_are_bounded_and_do_not_starve_another_address() {
    let mut f = Fixture::new(Mode::Ok).await;
    let (_, empty) = tokio::sync::mpsc::unbounded_channel();
    let mut calls = std::mem::replace(&mut f.calls, empty);
    let responder = tokio::spawn(async move {
        while let Some(call) = calls.recv().await {
            let _ = call.answer.send(Ok(machine("fork-a")));
        }
    });
    let mut silent = Vec::new();
    for _ in 0..8 {
        silent.push(f.connect().await);
    }
    let mut other = f.connect_from("127.0.0.2").await;
    drive(other.write_all(&get())).await.unwrap();
    assert_eq!(status(&read_all(&mut other).await), Some(200));
    // At most two silent sockets from one address survive admission.
    let mut closed = [false; 8];
    drive(async {
        while closed.iter().filter(|done| **done).count() < 6 {
            for (stream, done) in silent.iter_mut().zip(closed.iter_mut()) {
                let mut bytes = [0; 1024];
                match stream.try_read(&mut bytes) {
                    Ok(0) => *done = true,
                    Ok(size) => refused(&bytes[..size]),
                    Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {}
                    Err(error) => {
                        assert_eq!(error.kind(), std::io::ErrorKind::ConnectionReset);
                        *done = true;
                    }
                }
            }
            tokio::task::yield_now().await;
        }
    })
    .await;
    tokio::time::advance(DEADLINE + std::time::Duration::from_millis(1)).await;
    for stream in &mut silent {
        refused(&read_all(stream).await);
    }
    let mut recovered = f.connect().await;
    drive(recovered.write_all(&get())).await.unwrap();
    assert_eq!(status(&read_all(&mut recovered).await), Some(200));
    assert_eq!(f.control.requests().len(), 2);
    responder.abort();
}

async fn failed_save(mode: Mode, advance: bool) {
    let mut f = Fixture::new(mode).await;
    let mut client = f.connect().await;
    f.identify("fork-a").await;
    drive(client.write_all(&post("", PERSONAL))).await.unwrap();
    f.identify("fork-a").await;
    if !matches!(mode, Mode::Down) {
        f.control.received(1).await;
    }
    if advance {
        settle().await;
        tokio::time::advance(DEADLINE + std::time::Duration::from_millis(1)).await;
    }
    let response = read_all(&mut client).await;
    assert!(
        matches!(status(&response), Some(502..=504)),
        "must return an honest upstream failure: {}",
        String::from_utf8_lossy(&response)
    );
    assert!(!String::from_utf8_lossy(&response).contains("200 "));
    settle().await;
    assert!(f.control.connections() <= 1, "upstream was retried");
    let requests = f.control.requests();
    if matches!(mode, Mode::Down) {
        assert!(requests.is_empty());
    } else {
        assert_eq!(requests.len(), 1, "save was sent twice");
        assert_eq!(requests[0].body, PERSONAL.as_bytes());
        assert_eq!(requests[0].values("x-app-step"), ["1"]);
    }
}

#[tokio::test(start_paused = true)]
async fn control_down_returns_failure() {
    failed_save(Mode::Down, false).await;
}

#[tokio::test(start_paused = true)]
async fn control_slow_headers_return_failure_without_retrying_save() {
    failed_save(Mode::Slow, true).await;
}

#[tokio::test(start_paused = true)]
async fn control_disconnect_after_save_returns_failure_without_retry() {
    failed_save(Mode::Disconnect, false).await;
}

#[tokio::test(start_paused = true)]
async fn control_truncated_body_never_leaks_a_success_status() {
    failed_save(Mode::Truncate, false).await;
}

#[tokio::test(start_paused = true)]
async fn control_slow_body_never_leaks_a_success_status() {
    failed_save(Mode::SlowBody, true).await;
}

#[tokio::test(start_paused = true)]
async fn control_oversized_body_returns_failure() {
    failed_save(Mode::Oversized, false).await;
}

#[tokio::test(start_paused = true)]
async fn control_refusal_is_preserved_and_not_retried() {
    for code in [403, 409, 500, 503] {
        let mut f = Fixture::new(Mode::Status(code)).await;
        let response = f.request(&post("", PERSONAL)).await;
        assert_eq!(status(&response), Some(code));
        assert_eq!(f.control.requests().len(), 1);
        assert_eq!(f.control.connections(), 1);
    }
}

#[derive(Clone, Default)]
pub struct Log(pub Arc<Mutex<Vec<u8>>>);

impl Write for Log {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(bytes);
        Ok(bytes.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl Log {
    pub fn text(&self) -> String {
        String::from_utf8(self.0.lock().unwrap().clone()).unwrap()
    }

    pub fn subscriber(&self) -> impl tracing::Subscriber + Send + Sync + 'static {
        let writer = self.clone();
        tracing_subscriber::fmt()
            .without_time()
            .with_ansi(false)
            .with_max_level(tracing::Level::TRACE)
            .with_writer(move || writer.clone())
            .finish()
    }
}

#[tokio::test(start_paused = true)]
async fn logs_never_contain_keys_passes_headers_paths_bodies_or_worker_errors() {
    let log = Log::default();
    // With one subscriber only, tracing asks whichever test comes to a line first whether anybody
    // wants it, and keeps that test's "no" for all.
    let _second = tracing::Dispatch::new(tracing::subscriber::NoSubscriber::default());
    let _guard = tracing::subscriber::set_default(log.subscriber());
    let mut f = Fixture::new(Mode::Ok).await;
    let body = format!("{{\"text\":\"{PERSONAL}\"}}");
    let request = String::from_utf8(post("", &body))
        .unwrap()
        .replace("/v1/messages", &format!("/v1/messages?private={PERSONAL}"));
    assert_eq!(status(&f.request(request.as_bytes()).await), Some(200));
    let mut client = f.connect().await;
    drive(client.write_all(&post("", &body))).await.unwrap();
    let why = format!("{KEY} {PASS} {PERSONAL}");
    f.lookup()
        .await
        .answer
        .send(Err(IdentityError::NoAnswer { why }))
        .unwrap();
    refused(&read_all(&mut client).await);
    drop(f);
    settle().await;
    let output = log.text();
    assert!(
        !output.is_empty(),
        "a refusal must emit a safe diagnostic; log check is not vacuous"
    );
    for secret in [KEY, PASS, FORM, PERSONAL, &body] {
        assert!(
            !output.contains(secret),
            "private content appeared in diagnostics"
        );
    }
}
