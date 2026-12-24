use std::net::IpAddr;
use yours_core::ports::guest::{Identity, IdentityError};

use super::support::worker::{Reply, WorkerSocket, envelope};
use super::support::*;

struct ClientFixture {
    socket: WorkerSocket,
    client: doorman::WorkerIdentity,
    address: IpAddr,
}

impl ClientFixture {
    async fn new(mut replies: Vec<Reply>) -> Self {
        // Every failure case first proves a real successful lookup. A client that
        // always returns NoAnswer (including the stub) cannot pass negative tests.
        replies.insert(0, Reply::Machine("baseline-fork".into()));
        let socket = WorkerSocket::new(replies).await;
        let client = doorman::WorkerIdentity::new(socket.path.clone(), DEADLINE);
        let address = "192.0.2.41".parse().unwrap();
        assert_eq!(
            drive(client.who_is(address)).await,
            Ok(machine("baseline-fork")),
            "WhoIs success path is not built yet"
        );
        Self {
            socket,
            client,
            address,
        }
    }
}

#[tokio::test(start_paused = true)]
async fn worker_uses_pinned_rpc_path_and_the_supplied_address() {
    let f = ClientFixture::new(vec![Reply::Machine("fork-a".into())]).await;
    let ipv6 = "2001:db8::17".parse().unwrap();
    assert_eq!(drive(f.client.who_is(ipv6)).await, Ok(machine("fork-a")));
    assert_eq!(
        *f.socket.requests.lock().unwrap(),
        [
            ("/virtax.cluster.Hosted/WhoIs".into(), "192.0.2.41".into()),
            ("/virtax.cluster.Hosted/WhoIs".into(), "2001:db8::17".into()),
        ]
    );
}

#[tokio::test(start_paused = true)]
async fn worker_never_caches_an_address_across_calls() {
    let f = ClientFixture::new(vec![
        Reply::Machine("fork-b".into()),
        Reply::Machine("fork-c".into()),
    ])
    .await;
    assert_eq!(
        drive(f.client.who_is(f.address)).await,
        Ok(machine("fork-b"))
    );
    assert_eq!(
        drive(f.client.who_is(f.address)).await,
        Ok(machine("fork-c"))
    );
    assert_eq!(f.socket.requests.lock().unwrap().len(), 3);
}

#[tokio::test(start_paused = true)]
async fn worker_not_found_is_nobody_without_a_stale_identity() {
    let f = ClientFixture::new(vec![Reply::Status(5)]).await;
    assert_eq!(
        drive(f.client.who_is(f.address)).await,
        Err(IdentityError::Nobody)
    );
}

#[tokio::test(start_paused = true)]
async fn worker_other_grpc_failures_are_no_answer_without_retries() {
    for code in [1, 2, 3, 4, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16] {
        let f = ClientFixture::new(vec![Reply::Status(code)]).await;
        assert!(
            matches!(
                drive(f.client.who_is(f.address)).await,
                Err(IdentityError::NoAnswer { .. })
            ),
            "gRPC code {code}"
        );
        assert_eq!(f.socket.requests.lock().unwrap().len(), 2);
    }
}

#[tokio::test(start_paused = true)]
async fn worker_rejects_empty_or_invalid_machine_identifiers() {
    for id in [
        "",
        "UPPER",
        "header\r\ninjection",
        "with spaces",
        &"a".repeat(65),
    ] {
        let f = ClientFixture::new(vec![Reply::Machine(id.into())]).await;
        assert!(matches!(
            drive(f.client.who_is(f.address)).await,
            Err(IdentityError::NoAnswer { .. })
        ));
    }
}

#[tokio::test(start_paused = true)]
async fn worker_rejects_malformed_truncated_compressed_and_oversized_envelopes() {
    let mut compressed = envelope("fork-a");
    compressed[0] = 1;
    let mut duplicate = envelope("fork-a");
    duplicate.extend(envelope("fork-b"));
    for bytes in [
        vec![],
        vec![0, 0, 0],
        vec![0, 0, 0, 0, 2, 0xff],
        vec![0, 127, 255, 255, 255],
        compressed,
        duplicate,
    ] {
        let f = ClientFixture::new(vec![Reply::Malformed(bytes)]).await;
        assert!(matches!(
            drive(f.client.who_is(f.address)).await,
            Err(IdentityError::NoAnswer { .. })
        ));
    }
}

#[tokio::test(start_paused = true)]
async fn worker_http_errors_missing_status_and_wrong_content_type_fail_closed() {
    for reply in [
        Reply::Http(404),
        Reply::Http(503),
        Reply::MissingStatus,
        Reply::WrongContentType,
    ] {
        let f = ClientFixture::new(vec![reply]).await;
        assert!(matches!(
            drive(f.client.who_is(f.address)).await,
            Err(IdentityError::NoAnswer { .. })
        ));
    }
}

#[tokio::test(start_paused = true)]
async fn worker_disconnect_is_no_answer_and_not_retried() {
    let f = ClientFixture::new(vec![Reply::Disconnect]).await;
    assert!(matches!(
        drive(f.client.who_is(f.address)).await,
        Err(IdentityError::NoAnswer { .. })
    ));
    assert_eq!(f.socket.requests.lock().unwrap().len(), 2);
}

#[tokio::test(start_paused = true)]
async fn worker_missing_socket_is_no_answer_not_the_previous_identity() {
    let f = ClientFixture::new(vec![]).await;
    drop(f.socket);
    settle().await;
    assert!(matches!(
        drive(f.client.who_is(f.address)).await,
        Err(IdentityError::NoAnswer { .. })
    ));
}

#[tokio::test(start_paused = true)]
async fn worker_stalled_reply_has_a_deadline() {
    let f = ClientFixture::new(vec![Reply::Stall]).await;
    let lookup = tokio::spawn(async move { f.client.who_is(f.address).await });
    f.socket.received(2).await;
    assert!(!lookup.is_finished());
    tokio::time::advance(DEADLINE + std::time::Duration::from_millis(1)).await;
    assert!(matches!(
        drive(lookup).await.unwrap(),
        Err(IdentityError::NoAnswer { .. })
    ));
}

#[tokio::test(start_paused = true)]
async fn worker_stalled_transport_handshake_has_a_deadline() {
    let f = ClientFixture::new(vec![]).await;
    let socket = WorkerSocket::unresponsive().await;
    let client = doorman::WorkerIdentity::new(socket.path.clone(), DEADLINE);
    let lookup = tokio::spawn(async move { client.who_is(f.address).await });
    socket.received(1).await;
    assert!(!lookup.is_finished());
    tokio::time::advance(DEADLINE + std::time::Duration::from_millis(1)).await;
    assert!(matches!(
        drive(lookup).await.unwrap(),
        Err(IdentityError::NoAnswer { .. })
    ));
}

#[tokio::test(start_paused = true)]
async fn worker_non_socket_path_is_no_answer() {
    let f = ClientFixture::new(vec![]).await;
    // This existing directory cannot be mistaken for a worker socket, and needs no cleanup.
    let client = doorman::WorkerIdentity::new(std::path::PathBuf::from("/tmp"), DEADLINE);
    assert!(matches!(
        drive(client.who_is(f.address)).await,
        Err(IdentityError::NoAnswer { .. })
    ));
}

#[tokio::test(start_paused = true)]
async fn worker_recovers_after_failure_without_reusing_an_old_answer() {
    let f = ClientFixture::new(vec![
        Reply::Status(14),
        Reply::Machine("replacement-fork".into()),
    ])
    .await;
    assert!(matches!(
        drive(f.client.who_is(f.address)).await,
        Err(IdentityError::NoAnswer { .. })
    ));
    assert_eq!(
        drive(f.client.who_is(f.address)).await,
        Ok(machine("replacement-fork"))
    );
    assert_eq!(f.socket.requests.lock().unwrap().len(), 3);
}
