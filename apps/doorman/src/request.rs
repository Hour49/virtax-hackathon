//! Reads one HTTP/1.1 request from a machine. Every machine may be hostile, so whatever could be
//! read in two ways is refused. (hyper's server quietly drops a second equal length, and a length
//! next to chunks.)

use hyper::body::Bytes;
use hyper::header::{CONTENT_LENGTH, HeaderName, HeaderValue, TRANSFER_ENCODING};
use hyper::{HeaderMap, Method, Uri};
use tokio::io::{AsyncBufRead, AsyncBufReadExt, AsyncReadExt};

use crate::Limits;
use crate::door::Failure;

/// The digits of a chunk's length, with the line's end.
const CHUNK_LINE: usize = 18;

pub struct Received {
    pub method: Method,
    pub target: Uri,
    pub headers: HeaderMap,
    pub body: Bytes,
}

enum Framing {
    Length(usize),
    Chunked,
}

/// Returns when the whole request is here. What comes after it is never looked at.
pub async fn read(
    mut from: impl AsyncBufRead + Unpin,
    limits: &Limits,
) -> Result<Received, Failure> {
    let mut left = limits.header_bytes;
    let (method, target) = first_line(&line(&mut from, &mut left).await?)?;
    let mut headers = HeaderMap::new();
    loop {
        let line = line(&mut from, &mut left).await?;
        if line.is_empty() {
            break;
        }
        let (name, value) = header(&line)?;
        headers
            .try_append(name, value)
            .map_err(|_| Failure::Refused("too many headers"))?;
    }
    let body = match framing(&headers)? {
        Framing::Length(length) => {
            let mut body = Vec::new();
            append(&mut from, &mut body, length, limits.body_bytes).await?;
            body
        }
        Framing::Chunked => chunks(&mut from, limits.body_bytes).await?,
    };
    Ok(Received {
        method,
        target,
        headers,
        body: body.into(),
    })
}

/// One line without its end. `left` is how many bytes may still come.
async fn line(
    from: &mut (impl AsyncBufRead + Unpin),
    left: &mut usize,
) -> Result<Vec<u8>, Failure> {
    let mut line = Vec::new();
    let read = from
        .take(u64::try_from(*left).unwrap_or(u64::MAX))
        .read_until(b'\n', &mut line)
        .await
        .map_err(|_| Failure::Refused("the connection broke"))?;
    *left = left.saturating_sub(read);
    match line.strip_suffix(b"\r\n") {
        Some(whole) => Ok(whole.to_vec()),
        None if *left == 0 => Err(Failure::Refused("a line or the headers are too long")),
        None => Err(Failure::Refused("a line without a proper end")),
    }
}

fn first_line(line: &[u8]) -> Result<(Method, Uri), Failure> {
    let broken = Failure::Refused("a broken first line");
    let mut parts = line.split(|byte| *byte == b' ');
    let (Some(method), Some(target), Some(b"HTTP/1.1"), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return Err(broken);
    };
    let (Ok(method), Ok(uri)) = (Method::from_bytes(method), Uri::try_from(target)) else {
        return Err(broken);
    };
    // The answers to these two have no body, whatever their length says.
    if method == Method::HEAD || method == Method::CONNECT {
        return Err(Failure::Refused("a method that is not passed on"));
    }
    // Only a path, and the same bytes again: the parser drops a `#` and what follows.
    let same = uri
        .path_and_query()
        .is_some_and(|path| path.as_str().as_bytes() == target);
    if !same || !target.starts_with(b"/") {
        return Err(broken);
    }
    Ok((method, uri))
}

fn header(line: &[u8]) -> Result<(HeaderName, HeaderValue), Failure> {
    let mut parts = line.splitn(2, |byte| *byte == b':');
    let (Some(name), Some(value)) = (parts.next(), parts.next()) else {
        return Err(Failure::Refused("a broken header"));
    };
    match (
        HeaderName::from_bytes(name),
        HeaderValue::from_bytes(value.trim_ascii()),
    ) {
        (Ok(name), Ok(value)) => Ok((name, value)),
        _ => Err(Failure::Refused("a broken header")),
    }
}

/// Where the body ends. There must be one way to tell, not two.
fn framing(headers: &HeaderMap) -> Result<Framing, Failure> {
    let mut lengths = headers.get_all(CONTENT_LENGTH).iter();
    let mut codings = headers.get_all(TRANSFER_ENCODING).iter();
    match (
        lengths.next(),
        lengths.next(),
        codings.next(),
        codings.next(),
    ) {
        (None, _, None, _) => Ok(Framing::Length(0)),
        (Some(length), None, None, _) => number(length.as_bytes(), 10).map(Framing::Length),
        (None, _, Some(coding), None) if coding.as_bytes().eq_ignore_ascii_case(b"chunked") => {
            Ok(Framing::Chunked)
        }
        _ => Err(Failure::Refused("an unclear length")),
    }
}

/// Digits only: Rust would also read a `+`.
fn number(digits: &[u8], radix: u32) -> Result<usize, Failure> {
    std::str::from_utf8(digits)
        .ok()
        .filter(|text| text.chars().all(|c| c.is_digit(radix)))
        .and_then(|text| usize::from_str_radix(text, radix).ok())
        .ok_or(Failure::Refused("an unclear length"))
}

async fn append(
    from: &mut (impl AsyncBufRead + Unpin),
    body: &mut Vec<u8>,
    length: usize,
    limit: usize,
) -> Result<(), Failure> {
    if length > limit.saturating_sub(body.len()) {
        return Err(Failure::Refused("the body is too large"));
    }
    let read = from
        .take(u64::try_from(length).unwrap_or(u64::MAX))
        .read_to_end(body)
        .await;
    match read {
        Ok(read) if read == length => Ok(()),
        Ok(_) | Err(_) => Err(Failure::Refused("the body was cut off")),
    }
}

async fn chunk_line(from: &mut (impl AsyncBufRead + Unpin)) -> Result<Vec<u8>, Failure> {
    let mut left = CHUNK_LINE;
    line(from, &mut left).await
}

/// Chunks without extensions, and nothing after the last one: no app of ours sends more.
async fn chunks(from: &mut (impl AsyncBufRead + Unpin), limit: usize) -> Result<Vec<u8>, Failure> {
    let mut body = Vec::new();
    loop {
        let length = number(&chunk_line(from).await?, 16)?;
        append(from, &mut body, length, limit).await?;
        if !chunk_line(from).await?.is_empty() {
            return Err(Failure::Refused("a broken chunk"));
        }
        if length == 0 {
            return Ok(body);
        }
    }
}

#[cfg(test)]
mod tests;
