//! Requests as a hostile program writes them: any header, from any address of this computer.

use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpSocket, TcpStream};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Got {
    pub status: u16,
    pub head: String,
    pub body: String,
}

/// `None`: the other side hung up without an answer.
pub async fn ask(from: Ipv4Addr, to: SocketAddr, text: &str) -> Option<Got> {
    let socket = TcpSocket::new_v4().unwrap();
    socket.bind(SocketAddr::new(IpAddr::V4(from), 0)).unwrap();
    let mut stream = socket.connect(to).await.unwrap();
    // Whoever refuses us may hang up before it has read this.
    let _ = stream.write_all(text.as_bytes()).await;
    let mut answer = Vec::new();
    let _ = stream.read_to_end(&mut answer).await;
    let answer = String::from_utf8(answer).unwrap();
    let (head, body) = answer.split_once("\r\n\r\n")?;
    Some(Got {
        status: head.get(9..12)?.parse().ok()?,
        head: head.to_owned(),
        body: body.to_owned(),
    })
}

pub fn between<'a>(text: &'a str, before: &str, after: &str) -> &'a str {
    let rest = text.split_once(before);
    let found = rest.and_then(|(_, rest)| rest.split_once(after));
    found.unwrap_or_else(|| panic!("no {before:?} in {text}")).0
}

/// A doorman that asks nobody. It passes on what it gets, and adds only the key.
pub async fn trusting_doorman(door: tokio::net::TcpListener, control: SocketAddr, key: String) {
    loop {
        let (mut caller, _) = door.accept().await.unwrap();
        let key = key.clone();
        tokio::spawn(async move {
            let mut request = Vec::new();
            // The attacks that come here have no body.
            while !request.ends_with(b"\r\n\r\n") {
                request.push(caller.read_u8().await.unwrap());
            }
            request.truncate(request.len() - 2);
            request.extend(format!("X-Doorman-Key: {key}\r\n\r\n").bytes());
            let mut control = TcpStream::connect(control).await.unwrap();
            control.write_all(&request).await.unwrap();
            tokio::io::copy(&mut control, &mut caller).await.unwrap();
        });
    }
}
