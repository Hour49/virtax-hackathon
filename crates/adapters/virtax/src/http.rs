//! One HTTP/1.1 request as bytes, and the answer from bytes. The answer comes from a guest, so it
//! may be anything: slow, endless, cut off or wrong on purpose.

use yours_core::ports::guest::{APP_HOST, DialError, Method, Page, PageRequest};

/// A longer line, or more header lines, is not an answer that we want.
const LONGEST_LINE: usize = 16 << 10;
const MOST_HEADERS: usize = 100;

/// These say how one connection works. We write our own, and take the guest's out of the page.
const OF_THE_CONNECTION: [&str; 9] = [
    "connection",
    "content-length",
    "expect",
    "host",
    "keep-alive",
    "te",
    "trailer",
    "transfer-encoding",
    "upgrade",
];

fn is_name(name: &str) -> bool {
    let mark = |c| "!#$%&'*+-.^_`|~".contains(c);
    !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || mark(c))
}

fn is_value(value: &str) -> bool {
    value.chars().all(|c| c == '\t' || !c.is_control())
}

/// Nothing is sent if a part of the request could be read as something else, such as a second
/// request behind a line break.
pub(crate) fn request(request: &PageRequest) -> Result<Vec<u8>, DialError> {
    let wrong = |what: &str| DialError::NotReached {
        why: format!("the request has a wrong {what}"),
    };
    let path = &request.path;
    if !path.starts_with('/') || !path.chars().all(|c| c.is_ascii_graphic()) {
        return Err(wrong("path"));
    }
    let method = match request.method {
        Method::Get if !request.body.is_empty() => return Err(wrong("body")),
        Method::Get => "GET",
        Method::Post => "POST",
    };
    let mut head = format!("{method} {path} HTTP/1.1\r\nhost: {APP_HOST}\r\nconnection: close\r\n");
    for (name, value) in &request.headers {
        if !is_name(name) || !is_value(value) {
            return Err(wrong("header"));
        }
        if !OF_THE_CONNECTION.contains(&name.to_ascii_lowercase().as_str()) {
            head.push_str(&format!("{name}: {value}\r\n"));
        }
    }
    if request.method == Method::Post {
        head.push_str(&format!("content-length: {}\r\n", request.body.len()));
    }
    head.push_str("\r\n");
    Ok([head.as_bytes(), &request.body].concat())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Next {
    Status,
    Header,
    /// This many bytes, and the page is whole.
    Body(usize),
    ChunkSize,
    Chunk(usize),
    ChunkEnd,
    /// Header lines after the last chunk. We do not keep them.
    Trailer,
    Done,
}

/// Reads an answer piece by piece. Every byte is looked at once, however small the pieces are.
#[derive(Debug)]
pub(crate) struct Reader {
    next: Next,
    line: Vec<u8>,
    lines: usize,
    status: u16,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
    most: usize,
}

fn broken(why: &str) -> DialError {
    let why = why.to_owned();
    DialError::NoAnswer { why }
}

impl Reader {
    /// `most`: how many bytes the page may have, without its headers.
    pub(crate) fn new(most: usize) -> Self {
        Self {
            next: Next::Status,
            line: Vec::new(),
            lines: 0,
            status: 0,
            headers: Vec::new(),
            body: Vec::new(),
            most,
        }
    }

    /// The page, once it is whole. What comes after it is not looked at.
    pub(crate) fn take(&mut self, mut bytes: &[u8]) -> Result<Option<Page>, DialError> {
        loop {
            self.next = match self.next {
                Next::Done => {
                    return Ok(Some(Page {
                        status: self.status,
                        headers: std::mem::take(&mut self.headers),
                        body: std::mem::take(&mut self.body),
                    }));
                }
                Next::Body(0) => Next::Done,
                Next::Chunk(0) => Next::ChunkEnd,
                _ if bytes.is_empty() => return Ok(None),
                Next::Body(left) => Next::Body(self.fill(left, &mut bytes)),
                Next::Chunk(left) => Next::Chunk(self.fill(left, &mut bytes)),
                Next::Status | Next::Header | Next::ChunkSize | Next::ChunkEnd | Next::Trailer => {
                    match self.line(&mut bytes)? {
                        Some(line) => self.after(&line)?,
                        None => return Ok(None),
                    }
                }
            };
        }
    }

    /// Moves what is there of the next `left` bytes into the body, and says how many are missing.
    fn fill(&mut self, left: usize, bytes: &mut &[u8]) -> usize {
        let (part, rest) = bytes.split_at(left.min(bytes.len()));
        self.body.extend_from_slice(part);
        *bytes = rest;
        left - part.len()
    }

    /// The next line without its end, once all of it is there.
    fn line(&mut self, bytes: &mut &[u8]) -> Result<Option<String>, DialError> {
        let end = bytes.iter().position(|byte| *byte == b'\n');
        let (part, rest) = bytes.split_at(end.map_or(bytes.len(), |end| end + 1));
        *bytes = rest;
        if self.line.len() + part.len() > LONGEST_LINE {
            return Err(broken("a line is too long"));
        }
        self.line.extend_from_slice(part);
        if end.is_none() {
            return Ok(None);
        }
        let line = String::from_utf8(std::mem::take(&mut self.line)).ok();
        let line = line.and_then(|line| line.strip_suffix("\r\n").map(ToOwned::to_owned));
        let line = line.filter(|line| is_value(line));
        line.map(Some).ok_or_else(|| broken("a line is not text"))
    }

    fn after(&mut self, line: &str) -> Result<Next, DialError> {
        match self.next {
            Next::Status => {
                self.status = status(line).ok_or_else(|| broken("it is not HTTP"))?;
                Ok(Next::Header)
            }
            Next::Header if line.is_empty() => self.body_follows(),
            Next::Header => {
                self.count_header()?;
                let header = line.split_once(':').filter(|(name, _)| is_name(name));
                let (name, value) = header.ok_or_else(|| broken("a header is wrong"))?;
                let value = value.trim_matches([' ', '\t']).to_owned();
                self.headers.push((name.to_ascii_lowercase(), value));
                Ok(Next::Header)
            }
            Next::ChunkSize => {
                let size = line.split(';').next().unwrap_or_default().trim_end();
                match number(size, 16)? {
                    0 => Ok(Next::Trailer),
                    size => self.fits(size).map(Next::Chunk),
                }
            }
            Next::ChunkEnd if line.is_empty() => Ok(Next::ChunkSize),
            Next::Trailer if line.is_empty() => Ok(Next::Done),
            Next::Trailer => {
                self.count_header()?;
                Ok(Next::Trailer)
            }
            Next::ChunkEnd | Next::Body(_) | Next::Chunk(_) | Next::Done => {
                Err(broken("a chunk is longer than it says"))
            }
        }
    }

    fn count_header(&mut self) -> Result<(), DialError> {
        self.lines += 1;
        if self.lines > MOST_HEADERS {
            return Err(broken("too many headers"));
        }
        Ok(())
    }

    /// Would this many more bytes still be under the limit?
    fn fits(&self, more: usize) -> Result<usize, DialError> {
        if more > self.most.saturating_sub(self.body.len()) {
            return Err(DialError::TooLarge);
        }
        Ok(more)
    }

    /// An answer whose end is only the end of the connection is refused: if it is cut off, it looks
    /// whole.
    fn body_follows(&mut self) -> Result<Next, DialError> {
        let values = |wanted: &str| {
            let headers = self.headers.iter().filter(|(name, _)| name == wanted);
            headers.map(|(_, value)| value.clone()).collect::<Vec<_>>()
        };
        let lengths = values("content-length");
        let codings = values("transfer-encoding");
        self.headers
            .retain(|(name, _)| !OF_THE_CONNECTION.contains(&name.as_str()));
        if matches!(self.status, 204 | 304) {
            return Ok(Next::Done);
        }
        match (lengths.as_slice(), codings.as_slice()) {
            ([length], []) => self.fits(number(length, 10)?).map(Next::Body),
            ([], [coding]) if coding.eq_ignore_ascii_case("chunked") => Ok(Next::ChunkSize),
            _ => Err(broken("it does not say clearly where it ends")),
        }
    }
}

/// 100 to 199 are only announcements. We never ask for one.
fn status(line: &str) -> Option<u16> {
    let rest = line
        .strip_prefix("HTTP/1.1 ")
        .or_else(|| line.strip_prefix("HTTP/1.0 "))?;
    let code = rest.split(' ').next().filter(|code| code.len() == 3)?;
    let code = code.parse().ok()?;
    (200..600).contains(&code).then_some(code)
}

/// A number that is too big for us is certainly over the limit.
fn number(text: &str, radix: u32) -> Result<usize, DialError> {
    if text.is_empty() || !text.chars().all(|c| c.is_digit(radix)) {
        return Err(broken("a length is not a number"));
    }
    usize::from_str_radix(text, radix).map_err(|_| DialError::TooLarge)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(answer: &str, most: usize) -> Result<Option<Page>, DialError> {
        let whole = Reader::new(most).take(answer.as_bytes());
        // One byte at a time must give the same.
        let mut reader = Reader::new(most);
        let mut last = Ok(None);
        for byte in answer.as_bytes() {
            last = reader.take(std::slice::from_ref(byte));
            if !matches!(last, Ok(None)) {
                break;
            }
        }
        assert_eq!(whole, last, "{answer}");
        whole
    }

    fn body(answer: &str) -> String {
        let page = read(answer, 100).unwrap().expect("a whole page");
        String::from_utf8(page.body).unwrap()
    }

    fn post(headers: &[(&str, &str)]) -> PageRequest {
        let headers = headers.iter();
        PageRequest {
            method: Method::Post,
            path: "/a?b=c".to_owned(),
            headers: headers
                .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
                .collect(),
            body: b"x=1".to_vec(),
        }
    }

    #[test]
    fn a_page_is_read_with_both_ways_to_end() {
        let page = read(
            "HTTP/1.1 303 See Other\r\nLocation: /a\r\nContent-Length: 2\r\n\
             Connection: close\r\n\r\nokmore",
            100,
        );
        let page = page.unwrap().unwrap();
        assert_eq!((page.status, page.body), (303, b"ok".to_vec()));
        let location = ("location".to_owned(), "/a".to_owned());
        assert_eq!(page.headers, [location]);

        let chunks = "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n\
                      3;x=y\r\nabc\r\nA\r\n0123456789\r\n0\r\nX: y\r\n\r\n";
        assert_eq!(body(chunks), "abc0123456789");
        assert_eq!(body("HTTP/1.1 204 No Content\r\n\r\n"), "");
        assert_eq!(body("HTTP/1.1 200 OK\r\ncontent-length: 0\r\n\r\n"), "");
    }

    #[test]
    fn a_page_that_was_cut_off_is_not_whole() {
        for cut in [
            "",
            "HTTP/1.1 200 OK\r\nContent-Length: 3\r\n",
            "HTTP/1.1 200 OK\r\nContent-Length: 3\r\n\r\nab",
            "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n3\r\nabc\r\n",
            "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n3\r\nabc\r\n0\r\n",
        ] {
            assert_eq!(read(cut, 100), Ok(None), "{cut}");
        }
    }

    #[test]
    fn an_answer_without_a_clear_end_is_no_answer() {
        for headers in [
            "",
            "Content-Length: 2\r\nContent-Length: 2\r\n",
            "Content-Length: 2\r\nTransfer-Encoding: chunked\r\n",
            "Content-Length: +2\r\n",
            "Content-Length: -2\r\n",
            "Transfer-Encoding: gzip, chunked\r\n",
        ] {
            let answer = format!("HTTP/1.1 200 OK\r\n{headers}\r\nok");
            let read = read(&answer, 100);
            assert!(matches!(read, Err(DialError::NoAnswer { .. })), "{headers}");
        }
    }

    #[test]
    fn what_is_not_http_is_no_answer() {
        let long = format!("HTTP/1.1 200 OK\r\nx: {}\r\n\r\n", "y".repeat(LONGEST_LINE));
        let many = format!("HTTP/1.1 200 OK\r\n{}\r\n", "x: y\r\n".repeat(101));
        for wrong in [
            "SSH-2.0-x\r\n",
            "HTTP/1.1 100 Continue\r\n\r\n",
            "HTTP/1.1 2000 OK\r\n\r\n",
            "HTTP/1.1 200 OK\nContent-Length: 0\n\n",
            "HTTP/1.1 200 OK\r\nno header\r\n\r\n",
            "HTTP/1.1 200 OK\r\nContent-Length: 1\r\n folded\r\n\r\n",
            "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n1\r\nabc\r\n",
            &long,
            &many,
        ] {
            let read = read(wrong, 100);
            assert!(matches!(read, Err(DialError::NoAnswer { .. })), "{read:?}");
        }
    }

    /// The limit counts before the bytes are kept, so an endless page does not fill our memory.
    #[test]
    fn a_page_over_the_limit_is_cut_off() {
        let chunked = "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n4\r\nabcd\r\n2\r\n";
        for large in [
            "HTTP/1.1 200 OK\r\nContent-Length: 6\r\n\r\n",
            "HTTP/1.1 200 OK\r\nContent-Length: 99999999999999999999999\r\n\r\n",
            chunked,
        ] {
            assert_eq!(read(large, 5), Err(DialError::TooLarge));
        }
        let fits = "HTTP/1.1 200 OK\r\nContent-Length: 5\r\n\r\nabcde";
        assert!(read(fits, 5).unwrap().is_some());
    }

    #[test]
    fn a_request_says_how_long_it_is_and_closes() {
        let headers = [
            ("X-App-Pass", "p"),
            ("Host", "evil"),
            ("content-length", "9"),
        ];
        let bytes = request(&post(&headers)).unwrap();
        let expected = "POST /a?b=c HTTP/1.1\r\nhost: localhost\r\nconnection: close\r\n\
                        X-App-Pass: p\r\ncontent-length: 3\r\n\r\nx=1";
        assert_eq!(String::from_utf8(bytes).unwrap(), expected);
    }

    #[test]
    fn a_request_cannot_hide_a_second_one() {
        let path = |path: &str| PageRequest {
            path: path.to_owned(),
            ..post(&[])
        };
        let get = PageRequest {
            method: Method::Get,
            ..post(&[])
        };
        for wrong in [
            path("/a HTTP/1.1\r\nx: y"),
            path("a"),
            path("/a b"),
            post(&[("x", "y\r\nz: 1")]),
            post(&[("x: y\r\nz", "1")]),
            post(&[("", "1")]),
            get,
        ] {
            let sent = request(&wrong);
            assert!(matches!(sent, Err(DialError::NotReached { .. })));
        }
    }
}
