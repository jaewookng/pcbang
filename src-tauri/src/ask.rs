//! As much HTTP as it takes to talk to the server.

use std::io::{self, Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::time::Duration;

/// On the same PC or through a home network this is plenty.
pub const PATIENCE: Duration = Duration::from_secs(2);

#[derive(Debug)]
pub struct Reply {
    /// 0 if whoever answered does not speak HTTP.
    pub status: u16,
    pub body: String,
}

/// Sends `body` as JSON, or only asks if there is none. The key belongs to a PC that joined another one: that is
/// how the server there knows its seat.
pub fn ask(address: SocketAddr, patience: Duration, key: Option<&str>, path: &str, body: Option<&str>) -> io::Result<Reply> {
    let mut stream = TcpStream::connect_timeout(&address, patience)?;
    stream.set_read_timeout(Some(patience))?;
    stream.set_write_timeout(Some(patience))?;
    let mut request = format!("{} {path} HTTP/1.1\r\nHost: {address}\r\nConnection: close\r\n", if body.is_some() { "POST" } else { "GET" });
    if let Some(key) = key {
        request += &format!("Cookie: pcbang_seat={key}\r\n");
    }
    if let Some(body) = body {
        request += &format!("Content-Type: application/json\r\nContent-Length: {}\r\n", body.len());
    }
    // In one piece: `write!` straight into the stream would send a packet for every part.
    stream.write_all((request + "\r\n" + body.unwrap_or_default()).as_bytes())?;
    let mut reply = Vec::new();
    stream.take(1 << 16).read_to_end(&mut reply)?;
    let reply = String::from_utf8_lossy(&reply);
    let (head, body) = reply.split_once("\r\n\r\n").unwrap_or((&reply, ""));
    let status = head.strip_prefix("HTTP/1.1 ").and_then(|rest| rest.get(..3)?.parse().ok()).unwrap_or(0);
    Ok(Reply { status, body: body.to_owned() })
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use std::net::TcpListener;
    use std::sync::mpsc;

    /// Answers once, and tells what it was asked.
    pub fn serve(reply: &'static str) -> (SocketAddr, mpsc::Receiver<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let (told, asked) = mpsc::channel();
        std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut request = [0; 4096];
            let length = stream.read(&mut request).unwrap_or(0);
            let _ = told.send(String::from_utf8_lossy(&request[..length]).into_owned());
            let _ = stream.write_all(reply.as_bytes());
        });
        (address, asked)
    }

    #[test]
    fn asks_and_tells() {
        let (address, asked) = serve("HTTP/1.1 401 Unauthorized\r\ncontent-type: application/json\r\n\r\n{\"error\":\"not_paired\"}");
        let reply = ask(address, PATIENCE, Some("k"), "/api/seat/pulse", Some("{\"idle\":0}")).unwrap();
        assert_eq!((reply.status, reply.body.as_str()), (401, "{\"error\":\"not_paired\"}"));
        let request = asked.recv().unwrap();
        assert!(request.starts_with("POST /api/seat/pulse HTTP/1.1\r\n") && request.ends_with("\r\nContent-Length: 10\r\n\r\n{\"idle\":0}"));
        assert!(request.contains("\r\nCookie: pcbang_seat=k\r\n"));

        let (address, asked) = serve("SSH-2.0-OpenSSH_9.5\r\n");
        assert_eq!(ask(address, PATIENCE, None, "/api/ping", None).unwrap().status, 0);
        let request = asked.recv().unwrap();
        assert!(request.starts_with("GET /api/ping HTTP/1.1\r\n") && !request.contains("Cookie") && !request.contains("Content-"));
        assert!(ask(SocketAddr::from(([127, 0, 0, 1], 1)), PATIENCE, None, "/", None).is_err());
    }
}
