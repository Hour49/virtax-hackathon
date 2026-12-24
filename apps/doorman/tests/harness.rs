//! These must pass now. They test the observers, barriers and failure oracle,
//! independently of the unimplemented production entry points.

use tokio::io::AsyncWriteExt;
use tokio::net::{TcpStream, UnixStream};
use virtax_cluster_proto::WhoIsRequest;
use yours_core::ports::guest::Identity;

use super::failures::Log;
use super::support::backend::{Backend, Mode};
use super::support::worker::{Reply, WorkerSocket};
use super::support::*;

#[tokio::test(start_paused = true)]
async fn identity_barrier_records_address_and_waits_for_explicit_release() {
    let (identity, mut calls) = ScriptIdentity::new();
    let address = "192.0.2.7".parse().unwrap();
    let task = tokio::spawn(async move { identity.who_is(address).await });
    let call = drive(calls.recv()).await.unwrap();
    assert_eq!(call.address, address);
    assert!(!task.is_finished());
    call.answer.send(Ok(machine("fixture"))).unwrap();
    assert_eq!(drive(task).await.unwrap(), Ok(machine("fixture")));
}

#[tokio::test(start_paused = true)]
async fn control_observer_detects_a_bypassed_header_filter_and_two_saves() {
    let control = Backend::new(Mode::Ok).await;
    let mut client = drive(TcpStream::connect(control.address)).await.unwrap();
    let extra = format!(
        "x-doorman-key: {KEY}\r\nX-Vm-ID: attacker\r\nForwarded: for=attacker\r\nX-App-Step: 99\r\n"
    );
    let bytes = post(&extra, PERSONAL);
    drive(client.write_all(&bytes)).await.unwrap();
    drive(client.write_all(&bytes)).await.unwrap();
    control.received(2).await;
    let captured = control.requests();
    assert_eq!(control.connections(), 1);
    assert_eq!(captured.len(), 2);
    assert_eq!(captured[0].values("x-vm-id"), ["attacker"]);
    assert_eq!(captured[0].values("forwarded"), ["for=attacker"]);
    assert_eq!(captured[0].values("x-app-step"), ["1", "99"]);
    assert_eq!(captured[1].body, PERSONAL.as_bytes());
}

#[tokio::test(start_paused = true)]
async fn stand_in_control_requires_exactly_one_correct_key() {
    for extra in [
        String::new(),
        "x-doorman-key: wrong\r\n".into(),
        format!("x-doorman-key: {KEY}\r\nx-doorman-key: {KEY}\r\n"),
    ] {
        let control = Backend::new(Mode::Ok).await;
        let mut client = drive(TcpStream::connect(control.address)).await.unwrap();
        drive(client.write_all(&post(&extra, "{}"))).await.unwrap();
        assert_eq!(status(&read_all(&mut client).await), Some(403));
        assert_eq!(control.requests().len(), 1);
    }
}

#[tokio::test(start_paused = true)]
async fn observer_understands_chunked_body_and_preserves_its_content() {
    let control = Backend::new(Mode::Disconnect).await;
    let mut client = drive(TcpStream::connect(control.address)).await.unwrap();
    let bytes = format!(
        "POST /v1/messages HTTP/1.1\r\nHost: local\r\nx-doorman-key: {KEY}\r\nTransfer-Encoding: chunked\r\n\r\n3\r\nabc\r\n2\r\nde\r\n0\r\n\r\n"
    );
    drive(client.write_all(bytes.as_bytes())).await.unwrap();
    control.received(1).await;
    assert_eq!(control.requests()[0].body, b"abcde");
}

#[tokio::test(start_paused = true)]
async fn worker_stand_in_matches_the_official_client_and_status_decoder() {
    let worker = WorkerSocket::new(vec![
        Reply::Machine("real-shaped-id".into()),
        Reply::Status(5),
        Reply::Status(14),
    ])
    .await;
    let mut client = worker.reference_client().await;
    let ask = || WhoIsRequest {
        address: "192.0.2.9".into(),
    };
    assert_eq!(
        drive(client.who_is(ask())).await.unwrap().into_inner().id,
        "real-shaped-id"
    );
    assert_eq!(
        drive(client.who_is(ask())).await.unwrap_err().code(),
        tonic::Code::NotFound
    );
    assert_eq!(
        drive(client.who_is(ask())).await.unwrap_err().code(),
        tonic::Code::Unavailable
    );
    assert_eq!(worker.requests.lock().unwrap().len(), 3);
    assert_eq!(
        worker.requests.lock().unwrap()[0].0,
        "/virtax.cluster.Hosted/WhoIs"
    );
}

#[tokio::test(start_paused = true)]
async fn worker_stand_in_can_send_a_broken_frame_the_official_client_rejects() {
    let worker = WorkerSocket::new(vec![Reply::Malformed(vec![0, 0, 0, 0, 20, 1])]).await;
    let mut client = worker.reference_client().await;
    assert!(
        drive(client.who_is(WhoIsRequest {
            address: "192.0.2.9".into()
        }))
        .await
        .is_err()
    );
}

#[tokio::test(start_paused = true)]
async fn socket_helpers_do_not_advance_the_paused_clock() {
    let before = tokio::time::Instant::now();
    let control = Backend::new(Mode::Disconnect).await;
    let mut client = drive(TcpStream::connect(control.address)).await.unwrap();
    drive(client.write_all(&post(&format!("x-doorman-key: {KEY}\r\n"), "{}")))
        .await
        .unwrap();
    control.received(1).await;
    read_all(&mut client).await;
    assert_eq!(tokio::time::Instant::now(), before);
}

#[tokio::test(start_paused = true)]
async fn handshake_stall_fixture_accepts_bytes_without_answering() {
    let before = tokio::time::Instant::now();
    let socket = WorkerSocket::unresponsive().await;
    let mut stream = drive(UnixStream::connect(&socket.path)).await.unwrap();
    drive(stream.write_all(b"PRI * HTTP/2.0\r\n\r\nSM\r\n\r\n"))
        .await
        .unwrap();
    socket.received(1).await;
    assert_eq!(
        stream.try_read(&mut [0; 1]).unwrap_err().kind(),
        std::io::ErrorKind::WouldBlock
    );
    assert_eq!(tokio::time::Instant::now(), before);
}

#[tokio::test(start_paused = true)]
async fn truncated_control_fixture_closes_after_a_partial_success_body() {
    let control = Backend::new(Mode::Truncate).await;
    let mut client = drive(TcpStream::connect(control.address)).await.unwrap();
    drive(client.write_all(&post(&format!("x-doorman-key: {KEY}\r\n"), "{}")))
        .await
        .unwrap();
    let bytes = read_all(&mut client).await;
    assert_eq!(
        bytes,
        b"HTTP/1.1 200 OK\r\nContent-Length: 99\r\n\r\npartial"
    );
    assert_eq!(control.requests().len(), 1);
    assert!(std::panic::catch_unwind(|| refused(&bytes)).is_err());
}

#[test]
fn refusal_oracle_catches_success_empty_success_and_truncated_success() {
    for bytes in [
        b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n".as_slice(),
        b"HTTP/1.1 200 OK\r\nContent-Length: 99\r\n\r\npartial",
        b"HTTP/1.1 204 No Content\r\n\r\n",
        b"garbage 403 pretend-refusal\r\n\r\n",
        b"garbage",
    ] {
        assert!(std::panic::catch_unwind(|| refused(bytes)).is_err());
    }
    refused(b"HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\n\r\n");
    refused(b"");
}

#[test]
fn log_capture_detects_a_deliberate_secret_leak() {
    let log = Log::default();
    tracing::subscriber::with_default(log.subscriber(), || {
        tracing::error!(
            key = KEY,
            pass = PASS,
            data = PERSONAL,
            "deliberate fixture leak"
        );
    });
    let output = log.text();
    for secret in [KEY, PASS, PERSONAL] {
        assert!(output.contains(secret));
    }
}
