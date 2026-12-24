use super::*;
use std::time::Duration;

const LIMITS: Limits = Limits {
    header_bytes: 200,
    body_bytes: 8,
    response_bytes: 0,
    per_address_connections: 0,
    total_connections: 0,
    identity_timeout: Duration::ZERO,
    request_timeout: Duration::ZERO,
    control_timeout: Duration::ZERO,
};

#[tokio::test]
async fn a_whole_request_is_read_and_what_follows_is_left_alone() {
    let bytes = b"PUT /v1/extras/f/k?a=b%2Fc HTTP/1.1\r\nHost: x\r\nX-App-Step: \t1 \r\nContent-Length: 2\r\n\r\n{}GET / HTTP/1.1\r\n\r\n";
    let mut rest = bytes.as_slice();
    let read = read(&mut rest, &LIMITS).await.unwrap();
    assert_eq!(read.method, Method::PUT);
    assert_eq!(read.target, "/v1/extras/f/k?a=b%2Fc");
    assert_eq!(read.headers.get("x-app-step").unwrap(), "1");
    assert_eq!(read.body, "{}");
    assert_eq!(rest, b"GET / HTTP/1.1\r\n\r\n");
}

#[tokio::test]
async fn chunks_are_put_together() {
    let bytes = b"POST /a HTTP/1.1\r\nTransfer-Encoding: Chunked\r\n\r\n3\r\nabc\r\n0A\r\n";
    assert!(
        read(bytes.as_slice(), &LIMITS).await.is_err(),
        "over the limit"
    );
    let bytes = b"POST /a HTTP/1.1\r\nTransfer-Encoding: Chunked\r\n\r\n3\r\nabc\r\n05\r\ndefgh\r\n0\r\n\r\n";
    let read = read(bytes.as_slice(), &LIMITS).await.unwrap();
    assert_eq!(read.body, "abcdefgh");
}

/// Each of these is read differently by different programs, or has no place in our API.
const REFUSED: &[(&str, &str)] = &[
    ("only a line feed", "GET /a HTTP/1.1\nHost: x\r\n\r\n"),
    (
        "a carriage return alone",
        "GET /a HTTP/1.1\r\nA: b\rC: d\r\n\r\n",
    ),
    ("a folded header", "GET /a HTTP/1.1\r\nA: b\r\n c\r\n\r\n"),
    (
        "a space before the colon",
        "GET /a HTTP/1.1\r\nA : b\r\n\r\n",
    ),
    ("a header without a colon", "GET /a HTTP/1.1\r\nA\r\n\r\n"),
    ("a zero byte", "GET /a HTTP/1.1\r\nA: b\0c\r\n\r\n"),
    ("two spaces", "GET  /a HTTP/1.1\r\n\r\n"),
    ("an old version", "GET /a HTTP/1.0\r\n\r\n"),
    ("no version", "GET /a\r\n\r\n"),
    ("a whole address", "GET http://control/a HTTP/1.1\r\n\r\n"),
    ("no path", "OPTIONS * HTTP/1.1\r\n\r\n"),
    ("a fragment", "GET /a#b HTTP/1.1\r\n\r\n"),
    ("a head only", "HEAD /a HTTP/1.1\r\n\r\n"),
    ("a tunnel", "CONNECT /a HTTP/1.1\r\n\r\n"),
    (
        "a signed length",
        "POST /a HTTP/1.1\r\nContent-Length: +2\r\n\r\n{}",
    ),
    (
        "an empty length",
        "POST /a HTTP/1.1\r\nContent-Length:\r\n\r\n{}",
    ),
    (
        "a list of lengths",
        "POST /a HTTP/1.1\r\nContent-Length: 2, 2\r\n\r\n{}",
    ),
    (
        "a huge length",
        "POST /a HTTP/1.1\r\nContent-Length: 99999999999999999999\r\n\r\n{}",
    ),
    (
        "two codings",
        "POST /a HTTP/1.1\r\nTransfer-Encoding: gzip, chunked\r\n\r\n0\r\n\r\n",
    ),
    (
        "chunked twice",
        "POST /a HTTP/1.1\r\nTransfer-Encoding: chunked\r\nTransfer-Encoding: chunked\r\n\r\n0\r\n\r\n",
    ),
    (
        "a chunk extension",
        "POST /a HTTP/1.1\r\nTransfer-Encoding: chunked\r\n\r\n2;a=b\r\n{}\r\n0\r\n\r\n",
    ),
    (
        "a signed chunk",
        "POST /a HTTP/1.1\r\nTransfer-Encoding: chunked\r\n\r\n+2\r\n{}\r\n0\r\n\r\n",
    ),
    (
        "a chunk that is longer than it says",
        "POST /a HTTP/1.1\r\nTransfer-Encoding: chunked\r\n\r\n2\r\n{}}\r\n0\r\n\r\n",
    ),
    (
        "a header after the chunks",
        "POST /a HTTP/1.1\r\nTransfer-Encoding: chunked\r\n\r\n0\r\nX-Vm-Id: a\r\n\r\n",
    ),
    (
        "a body that was cut off",
        "POST /a HTTP/1.1\r\nContent-Length: 3\r\n\r\n{}",
    ),
];

#[tokio::test]
async fn what_could_be_read_in_two_ways_is_refused() {
    for (what, request) in REFUSED {
        let read = read(request.as_bytes(), &LIMITS).await;
        assert!(matches!(read, Err(Failure::Refused(_))), "accepted: {what}");
    }
}
