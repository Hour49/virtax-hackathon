//! One request and the whole answer: to a container on a connection of its own, and for the checks to our own server on
//! one that stays open.

use control::shell::serve::Connection;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::time::timeout;
use yours_core::ports::guest::{DialError, Limits, Method, Page, PageRequest};

/// Of the head of an answer. The limit of the caller is for the page alone.
const HEAD: usize = 64 << 10;
const LENGTH: &str = "content-length";

const LATE: &str = "it takes too long";
const CUT_OFF: &str = "it is not a whole page";

/// `host` is the name that the browser would have typed.
pub async fn send(
    connection: impl Connection,
    host: &str,
    request: &PageRequest,
    limits: Limits,
) -> Result<Page, DialError> {
    // The old version of HTTP, because its answers come in one piece and end with the connection.
    let request = written("1.0", host, request);
    let exchange = exchange(connection, request, limits.bytes + HEAD);
    let whole = timeout(limits.time, exchange).await;
    let whole = whole.map_err(|_| no_answer(LATE))??;
    read(&whole).ok_or_else(|| no_answer(CUT_OFF))
}

/// The same, and then the connection is there for the next request. So the answer has to say how long it is.
pub async fn send_on(
    connection: &mut impl Connection,
    host: &str,
    request: &PageRequest,
    limits: Limits,
) -> Result<Page, DialError> {
    let request = written("1.1", host, request);
    let exchange = async {
        connection.write_all(&request).await.map_err(no_answer)?;
        let mut whole = Vec::new();
        loop {
            if let Some(page) = read(&whole)
                && page.headers.iter().any(|(name, _)| name == LENGTH)
            {
                return Ok(page);
            }
            if whole.len() > limits.bytes + HEAD {
                return Err(DialError::TooLarge);
            }
            let read = connection.read_buf(&mut whole).await;
            if read.map_err(no_answer)? == 0 {
                return Err(no_answer(CUT_OFF));
            }
        }
    };
    let page = timeout(limits.time, exchange).await;
    page.map_err(|_| no_answer(LATE))?
}

fn no_answer(why: impl ToString) -> DialError {
    let why = why.to_string();
    DialError::NoAnswer { why }
}

fn written(version: &str, host: &str, request: &PageRequest) -> Vec<u8> {
    let method = match request.method {
        Method::Get => "GET",
        Method::Post => "POST",
    };
    let mut head = format!(
        "{method} {} HTTP/{version}\r\nHost: {host}\r\n",
        request.path
    );
    for (name, value) in &request.headers {
        head += &format!("{name}: {value}\r\n");
    }
    head += &format!("Content-Length: {}\r\n\r\n", request.body.len());
    [head.as_bytes(), &request.body].concat()
}

async fn exchange(
    mut connection: impl Connection,
    request: Vec<u8>,
    most: usize,
) -> Result<Vec<u8>, DialError> {
    connection.write_all(&request).await.map_err(no_answer)?;
    let mut whole = Vec::new();
    // One byte more than allowed is enough to know that it is too much.
    let mut answer = connection.take(most as u64 + 1);
    answer.read_to_end(&mut whole).await.map_err(no_answer)?;
    if whole.len() > most {
        return Err(DialError::TooLarge);
    }
    Ok(whole)
}

/// `None`: that is not HTTP, or its end is missing.
fn read(whole: &[u8]) -> Option<Page> {
    let end = whole.windows(4).position(|four| four == b"\r\n\r\n")?;
    let head = std::str::from_utf8(whole.get(..end)?).ok()?;
    let body = whole.get(end + 4..)?;
    let mut lines = head.split("\r\n");
    let status = lines.next()?.strip_prefix("HTTP/1.")?.split(' ').nth(1)?;
    let headers: Option<Vec<_>> = lines
        .map(|line| {
            let (name, value) = line.split_once(':')?;
            Some((name.to_ascii_lowercase(), value.trim().to_owned()))
        })
        .collect();
    let headers = headers?;
    let length = headers.iter().find(|(name, _)| name == LENGTH);
    if length.is_some_and(|(_, length)| length.parse() != Ok(body.len())) {
        return None;
    }
    Some(Page {
        status: status.parse().ok()?,
        headers,
        body: body.to_vec(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_that_was_cut_off_is_no_page() {
        let whole = b"HTTP/1.1 303 See Other\r\nLocation: /a:b\r\nContent-Length: 4\r\n\r\npage";
        let page = read(whole).unwrap();
        assert_eq!((page.status, page.body.as_slice()), (303, &b"page"[..]));
        let location = ("location".to_owned(), "/a:b".to_owned());
        assert_eq!(page.headers.first(), Some(&location));
        for cut in 0..whole.len() {
            assert!(read(&whole[..cut]).is_none(), "{cut}");
        }
        assert!(read(b"HTTP/1.0 200 OK\r\n\r\nwithout a length").is_some());
        assert!(read(b"SSH-2.0-OpenSSH_9.2\r\n\r\n").is_none());
    }

    /// Two answers come on one connection, in pieces, and the third one is cut off.
    #[tokio::test]
    async fn on_a_connection_that_stays_open_each_answer_ends_with_its_length() {
        let (mut ours, mut its) = tokio::io::duplex(1 << 10);
        let request = PageRequest {
            method: Method::Get,
            path: "/".to_owned(),
            headers: vec![],
            body: vec![],
        };
        let limits = Limits {
            time: std::time::Duration::from_secs(60),
            bytes: 1 << 10,
        };
        let server = async {
            let mut asked = vec![0; written("1.1", "app", &request).len()];
            for piece in ["one", "two"] {
                its.read_exact(&mut asked).await.unwrap();
                its.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 3\r\n\r\n")
                    .await
                    .unwrap();
                tokio::task::yield_now().await;
                its.write_all(piece.as_bytes()).await.unwrap();
            }
            its.read_exact(&mut asked).await.unwrap();
            its.write_all(b"HTTP/1.1 200 OK\r\n\r\nno length")
                .await
                .unwrap();
            drop(its);
        };
        let visitor = async {
            for piece in ["one", "two"] {
                let page = send_on(&mut ours, "app", &request, limits).await.unwrap();
                assert_eq!(page.body, piece.as_bytes());
            }
            let last = send_on(&mut ours, "app", &request, limits).await;
            assert!(matches!(last, Err(DialError::NoAnswer { .. })), "{last:?}");
        };
        tokio::join!(server, visitor);
    }
}
