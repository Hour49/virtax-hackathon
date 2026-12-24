use tokio::io::AsyncWriteExt;
use yours_core::ports::guest::IdentityError;

use super::support::backend::Mode;
use super::support::*;

#[tokio::test(start_paused = true)]
async fn acceptance_lookup_precedes_even_the_first_header() {
    let mut f = Fixture::new(Mode::Ok).await;
    let mut client = f.connect().await;
    let first = f.lookup().await;
    assert_eq!(first.address, client.local_addr().unwrap().ip());
    drive(client.write_all(&get())).await.unwrap();
    settle().await;
    f.no_forward().await;
    assert!(
        f.calls.try_recv().is_err(),
        "dispatch lookup raced acceptance"
    );
    first.answer.send(Ok(machine("fork-a"))).unwrap();
    let second = f.lookup().await;
    assert_eq!(second.address, first.address);
    f.no_forward().await;
    second.answer.send(Ok(machine("fork-a"))).unwrap();
    assert_eq!(status(&read_all(&mut client).await), Some(200));
    assert_eq!(f.control.requests().len(), 1);
}

#[tokio::test(start_paused = true)]
async fn different_second_identity_refuses_without_contacting_control() {
    let mut f = Fixture::new(Mode::Ok).await;
    let mut client = f.connect().await;
    f.identify("fork-a").await;
    drive(client.write_all(&get())).await.unwrap();
    f.identify("fork-b").await;
    assert_eq!(status(&read_all(&mut client).await), Some(403));
    f.no_forward().await;
}

#[tokio::test(start_paused = true)]
async fn first_lookup_failure_refuses_without_contacting_control() {
    for error in [
        IdentityError::Nobody,
        IdentityError::NoAnswer {
            why: "worker down".into(),
        },
    ] {
        let mut f = Fixture::new(Mode::Ok).await;
        let mut client = f.connect().await;
        drive(client.write_all(&get())).await.unwrap();
        f.lookup().await.answer.send(Err(error)).unwrap();
        assert_eq!(status(&read_all(&mut client).await), Some(403));
        f.no_forward().await;
        assert_eq!(f.identity.addresses.lock().unwrap().len(), 1);
    }
}

#[tokio::test(start_paused = true)]
async fn second_lookup_failure_refuses_without_contacting_control() {
    for error in [
        IdentityError::Nobody,
        IdentityError::NoAnswer {
            why: "worker down".into(),
        },
    ] {
        let mut f = Fixture::new(Mode::Ok).await;
        let mut client = f.connect().await;
        f.identify("fork-a").await;
        drive(client.write_all(&get())).await.unwrap();
        f.lookup().await.answer.send(Err(error)).unwrap();
        assert_eq!(status(&read_all(&mut client).await), Some(403));
        f.no_forward().await;
        assert_eq!(f.identity.addresses.lock().unwrap().len(), 2);
    }
}

/// Nobody said no, so the app must not read "refused".
async fn identity_deadline(second: bool) {
    let mut f = Fixture::new(Mode::Ok).await;
    let mut client = f.connect().await;
    if second {
        f.identify("fork-a").await;
    }
    drive(client.write_all(&get())).await.unwrap();
    let held = f.lookup().await;
    settle().await;
    tokio::time::advance(DEADLINE + std::time::Duration::from_millis(1)).await;
    let answer = read_all(&mut client).await;
    assert_eq!(status(&answer), Some(504));
    assert!(answer.ends_with(b"\r\n\r\n"), "it has a body");
    f.no_forward().await;
    assert!(
        held.answer.is_closed(),
        "timed-out lookup was not cancelled"
    );
}

#[tokio::test(start_paused = true)]
async fn acceptance_lookup_has_a_deadline() {
    identity_deadline(false).await;
}

#[tokio::test(start_paused = true)]
async fn dispatch_lookup_has_a_deadline() {
    identity_deadline(true).await;
}

#[tokio::test(start_paused = true)]
async fn removed_machine_with_half_headers_cannot_become_its_replacement() {
    let mut f = Fixture::new(Mode::Ok).await;
    let mut client = f.connect().await;
    f.identify("removed-fork").await;
    drive(client.write_all(b"GET /v1/me HTTP/1.1\r\nHost: guest\r\nx-app-pass: old-"))
        .await
        .unwrap();
    settle().await;
    assert!(
        f.calls.try_recv().is_err(),
        "second lookup preceded complete headers"
    );
    f.no_forward().await;
    // The test changes the address owner before allowing the request to finish.
    drive(client.write_all(b"pass\r\n\r\n")).await.unwrap();
    f.identify("replacement-fork").await;
    refused(&read_all(&mut client).await);
    f.no_forward().await;
}

#[tokio::test(start_paused = true)]
async fn dispatch_lookup_waits_for_the_complete_body() {
    let mut f = Fixture::new(Mode::Ok).await;
    let mut client = f.connect().await;
    f.identify("removed-fork").await;
    let request = post("", "abcdef");
    drive(client.write_all(&request[..request.len() - 3]))
        .await
        .unwrap();
    settle().await;
    assert!(
        f.calls.try_recv().is_err(),
        "second lookup preceded the complete body"
    );
    f.no_forward().await;
    drive(client.write_all(b"def")).await.unwrap();
    f.identify("replacement-fork").await;
    refused(&read_all(&mut client).await);
    f.no_forward().await;
}

#[tokio::test(start_paused = true)]
async fn two_connections_same_address_make_four_fresh_lookups() {
    let mut f = Fixture::new(Mode::Ok).await;
    for name in ["fork-a", "fork-b"] {
        let mut client = f.connect().await;
        f.identify(name).await;
        drive(client.write_all(&get())).await.unwrap();
        f.identify(name).await;
        assert_eq!(status(&read_all(&mut client).await), Some(200));
    }
    let calls = f.identity.addresses.lock().unwrap();
    assert_eq!(calls.len(), 4);
    assert!(
        calls
            .iter()
            .all(|address| *address == "127.0.0.1".parse::<std::net::IpAddr>().unwrap())
    );
    let sent = f.control.requests();
    assert_eq!(sent.len(), 2);
    assert_eq!(sent[0].values("x-vm-id"), ["fork-a"]);
    assert_eq!(sent[1].values("x-vm-id"), ["fork-b"]);
}

#[tokio::test(start_paused = true)]
async fn socket_peer_not_forwarded_headers_is_looked_up() {
    let mut f = Fixture::new(Mode::Ok).await;
    let mut client = f.connect_from("127.0.0.2").await;
    let first = f.lookup().await;
    assert_eq!(
        first.address,
        "127.0.0.2".parse::<std::net::IpAddr>().unwrap()
    );
    first.answer.send(Ok(machine("fork-b"))).unwrap();
    drive(client.write_all(b"GET /v1/me HTTP/1.1\r\nHost: guest\r\nForwarded: for=192.0.2.9\r\nX-Forwarded-For: 192.0.2.9\r\nx-vm-id: fork-a\r\n\r\n")).await.unwrap();
    let second = f.lookup().await;
    assert_eq!(second.address, first.address);
    second.answer.send(Ok(machine("fork-b"))).unwrap();
    assert_eq!(status(&read_all(&mut client).await), Some(200));
    assert_eq!(f.control.requests()[0].values("x-vm-id"), ["fork-b"]);
}
