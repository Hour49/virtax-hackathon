use super::*;
use hyper::{Method, Uri};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

/// A control that sends these bytes and hangs up.
async fn answered(bytes: &'static str) -> Result<Answered, Failure> {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let control = listener.local_addr().unwrap();
    let stand_in = async {
        let (mut stream, _) = listener.accept().await.unwrap();
        let mut request = Vec::new();
        while !request.ends_with(b"\r\n\r\n") {
            request.push(stream.read_u8().await.unwrap());
        }
        stream.write_all(bytes.as_bytes()).await.unwrap();
    };
    let mut request = Request::new(Full::default());
    *request.uri_mut() = Uri::from_static("/v1/me");
    tokio::join!(send(control, request, 100), stand_in).0
}

#[tokio::test]
async fn an_answer_without_a_clear_end_is_no_answer() {
    let cut = answered("HTTP/1.1 200 OK\r\n\r\n{\"items\":[").await;
    assert!(matches!(cut, Err(Failure::NoAnswer(_))));
    let cut = answered("HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n2\r\n{}\r\n").await;
    assert!(matches!(cut, Err(Failure::NoAnswer(_))));
}

#[tokio::test]
async fn an_answer_loses_only_what_belongs_to_its_connection() {
    let answer = answered("HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\nConnection: X-Hop\r\nX-Hop: a\r\nContent-Type: application/json\r\n\r\n2\r\n{}\r\n0\r\n\r\n").await.unwrap();
    assert_eq!(answer.body, "{}");
    let names: Vec<_> = answer.headers.keys().map(HeaderName::as_str).collect();
    assert_eq!(names, ["content-type"]);
    // A delete.
    let answer = answered("HTTP/1.1 204 No Content\r\n\r\n").await.unwrap();
    assert_eq!(answer.status, StatusCode::NO_CONTENT);
}

#[test]
fn control_gets_our_host_and_no_wait_for_a_go_on() {
    let mut headers = HeaderMap::new();
    headers.append(HOST, HeaderValue::from_static("control-of-somebody-else"));
    headers.append(HOST, HeaderValue::from_static("another"));
    headers.append(EXPECT, HeaderValue::from_static("100-continue"));
    let received = Received {
        method: Method::GET,
        target: Uri::from_static("/v1/me"),
        headers,
        body: Bytes::new(),
    };
    let machine = MachineId::new("fork-a").unwrap();
    let key = HeaderValue::from_static("key");
    let control = "127.0.0.1:9000".parse().unwrap();
    let request = prepare(received, &machine, &key, control).unwrap();
    let hosts: Vec<_> = request.headers().get_all(HOST).iter().collect();
    assert_eq!(hosts, ["127.0.0.1:9000"]);
    assert!(!request.headers().contains_key(EXPECT));
}
