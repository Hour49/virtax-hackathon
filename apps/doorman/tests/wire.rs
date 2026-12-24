use tokio::io::AsyncWriteExt;

use super::support::backend::Mode;
use super::support::*;

#[tokio::test(start_paused = true)]
async fn identity_and_hop_headers_are_replaced_without_losing_app_headers() {
    let mut f = Fixture::new(Mode::Ok).await;
    let extra = concat!(
        "X-Vm-Id: impostor\r\nx-VM-ID: second-impostor\r\n",
        "X-DoOrMaN-KeY: attacker-key\r\nx-doorman-key: second-key\r\n",
        "FoRwArDeD: for=192.0.2.4\r\nX-FoRwArDeD-FoR: 192.0.2.5\r\n",
        "X-Forwarded-Host: evil\r\nX-Forwarded-Proto: https\r\nX-Forwarded-Custom: evil\r\n",
        "ViA: proxy\r\nConnection: keep-alive, X-Hop, x-vm-id, X-Doorman-Key\r\n",
        "X-Hop: private-hop\r\nKeep-Alive: timeout=50\r\nProxy-Connection: keep-alive\r\n",
        "TE: trailers\r\nTrailer: x-leak\r\nUpgrade: websocket\r\n",
        "Proxy-Authorization: Basic private\r\nProxy-Authenticate: Basic realm=private\r\n"
    );
    let response = f.request(&post(extra, PERSONAL)).await;
    assert_eq!(status(&response), Some(200));
    let requests = f.control.requests();
    assert_eq!(requests.len(), 1);
    let request = &requests[0];
    assert_eq!(request.values("x-vm-id"), ["fork-a"]);
    assert_eq!(request.values("x-doorman-key"), [KEY]);
    assert_eq!(request.values("x-app-pass"), [PASS]);
    assert_eq!(request.values("x-app-form-id"), [FORM]);
    assert_eq!(request.values("x-app-step"), ["1"]);
    assert_eq!(request.body, PERSONAL.as_bytes());
    for name in [
        "forwarded",
        "via",
        "x-hop",
        "keep-alive",
        "proxy-connection",
        "te",
        "trailer",
        "upgrade",
        "proxy-authorization",
        "proxy-authenticate",
    ] {
        assert!(request.values(name).is_empty(), "leaked {name}");
    }
    assert!(
        !request
            .headers
            .iter()
            .any(|(name, _)| name.starts_with("x-forwarded-"))
    );
    // A proxy may generate its own Connection: close; no caller tokens survive.
    assert!(
        request
            .values("connection")
            .iter()
            .all(|value| value.eq_ignore_ascii_case("close"))
    );
}

#[tokio::test(start_paused = true)]
async fn mixed_case_app_headers_are_preserved_exactly_once() {
    let mut f = Fixture::new(Mode::Ok).await;
    let request = String::from_utf8(post("", PERSONAL))
        .unwrap()
        .replace("x-app-pass:", "X-aPp-PaSs:")
        .replace("x-app-form-id:", "X-APP-Form-ID:")
        .replace("x-app-step:", "x-App-STEP:");
    assert_eq!(status(&f.request(request.as_bytes()).await), Some(200));
    let saved = f.control.requests();
    assert_eq!(saved[0].values("x-app-pass"), [PASS]);
    assert_eq!(saved[0].values("x-app-form-id"), [FORM]);
    assert_eq!(saved[0].values("x-app-step"), ["1"]);
}

/// A malformed request may be rejected before or after the second lookup.
async fn rejected(bytes: &[u8]) {
    let mut f = Fixture::new(Mode::Ok).await;
    let mut client = f.connect().await;
    f.identify("fork-a").await;
    drive(client.write_all(bytes)).await.unwrap();
    let received = drive(async {
        tokio::select! {
            bytes = read_all(&mut client) => bytes,
            second = f.calls.recv() => {
                second.unwrap().answer.send(Ok(machine("fork-a"))).unwrap();
                read_all(&mut client).await
            }
        }
    })
    .await;
    refused(&received);
    f.no_forward().await;
}

#[tokio::test(start_paused = true)]
async fn duplicate_app_pass_is_refused_even_with_mixed_case() {
    rejected(&post(&format!("X-App-Pass: {PASS}\r\n"), "{}")).await;
}

#[tokio::test(start_paused = true)]
async fn duplicate_form_id_is_refused_even_with_identical_values() {
    rejected(&post(&format!("X-App-Form-ID: {FORM}\r\n"), "{}")).await;
}

#[tokio::test(start_paused = true)]
async fn duplicate_step_is_refused_even_with_mixed_case() {
    rejected(&post("X-App-Step: 1\r\n", "{}")).await;
}

#[tokio::test(start_paused = true)]
async fn different_content_lengths_are_refused() {
    rejected(&post("cOnTeNt-LeNgTh: 7\r\n", "{}")).await;
}

#[tokio::test(start_paused = true)]
async fn equal_duplicate_content_lengths_are_refused() {
    rejected(&post("cOnTeNt-LeNgTh: 2\r\n", "{}")).await;
}

#[tokio::test(start_paused = true)]
async fn chunked_and_content_length_are_refused() {
    rejected(&post("Transfer-Encoding: chunked\r\n", "0\r\n\r\n")).await;
}

#[tokio::test(start_paused = true)]
async fn connection_nominated_app_headers_cannot_silently_disappear() {
    // Rejecting is necessary: both stripping and forwarding would violate a fixed rule.
    for name in ["X-App-Pass", "X-App-Form-ID", "X-App-Step"] {
        rejected(&post(&format!("Connection: {name}\r\n"), "{}")).await;
    }
}

#[tokio::test(start_paused = true)]
async fn pipelined_second_save_never_reaches_control() {
    let mut f = Fixture::new(Mode::Ok).await;
    let mut bytes = get();
    bytes.extend(post("", "smuggled-second-save"));
    let response = f.request(&bytes).await;
    assert_eq!(status(&response), Some(200));
    assert_eq!(
        String::from_utf8_lossy(&response)
            .matches("HTTP/1.1")
            .count(),
        1
    );
    settle().await;
    let sent = f.control.requests();
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].target, "GET /v1/me HTTP/1.1");
    assert_eq!(f.identity.addresses.lock().unwrap().len(), 2);
    assert!(f.calls.try_recv().is_err());
}

#[tokio::test(start_paused = true)]
async fn header_block_over_limit_is_refused() {
    rejected(&post(&format!("x-padding: {}\r\n", "a".repeat(4097)), "{}")).await;
}

#[tokio::test(start_paused = true)]
async fn declared_body_over_limit_is_refused_without_waiting_for_it() {
    rejected(b"POST /v1/messages HTTP/1.1\r\nHost: guest\r\nContent-Length: 1025\r\n\r\n").await;
}

#[tokio::test(start_paused = true)]
async fn streamed_chunked_body_over_limit_is_refused() {
    let bytes = format!(
        "POST /v1/messages HTTP/1.1\r\nHost: guest\r\nTransfer-Encoding: chunked\r\n\r\n401\r\n{}\r\n0\r\n\r\n",
        "b".repeat(1025)
    );
    rejected(bytes.as_bytes()).await;
}

#[tokio::test(start_paused = true)]
async fn body_at_limit_is_forwarded_without_truncation() {
    let mut f = Fixture::new(Mode::Ok).await;
    let body = "z".repeat(1024);
    assert_eq!(status(&f.request(&post("", &body)).await), Some(200));
    assert_eq!(f.control.requests()[0].body, body.as_bytes());
}

#[tokio::test(start_paused = true)]
async fn valid_chunked_body_is_forwarded_without_transfer_encoding() {
    let mut f = Fixture::new(Mode::Ok).await;
    let bytes = format!(
        "POST /v1/messages HTTP/1.1\r\nHost: guest\r\nx-app-pass: {PASS}\r\nx-app-form-id: {FORM}\r\nx-app-step: 1\r\nTransfer-Encoding: chunked\r\n\r\n2\r\n{{}}\r\n0\r\n\r\n"
    );
    assert_eq!(status(&f.request(bytes.as_bytes()).await), Some(200));
    let sent = f.control.requests();
    assert_eq!(sent[0].body, b"{}");
    assert!(sent[0].values("transfer-encoding").is_empty());
}

#[tokio::test(start_paused = true)]
async fn request_target_query_and_control_response_are_preserved() {
    let mut f = Fixture::new(Mode::Status(201)).await;
    let request = String::from_utf8(post("", PERSONAL))
        .unwrap()
        .replace("/v1/messages", "/v1/messages?topic=lesson%2Fone");
    let response = f.request(request.as_bytes()).await;
    assert_eq!(status(&response), Some(201));
    let text = String::from_utf8(response).unwrap();
    assert_eq!(text.split_once("\r\n\r\n").unwrap().1, PERSONAL);
    assert_eq!(
        f.control.requests()[0].target,
        "POST /v1/messages?topic=lesson%2Fone HTTP/1.1"
    );
}
