//! A PC that joined another one shows the pages of that one's server. Passing the connections on keeps their
//! address the same on every PC, 127.0.0.1, and with that what the pages may do and remember.

use std::io::{self, Read, Write};
use std::net::{Shutdown, SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

/// The server says something at least every ten seconds.
const SILENCE: Duration = Duration::from_secs(40);
const PATIENCE: Duration = Duration::from_secs(5);

pub struct Forwarder {
    here: SocketAddr,
    over: Arc<AtomicBool>,
}

impl Forwarder {
    pub fn start(here: SocketAddr, there: impl Fn() -> Option<SocketAddr> + Send + Sync + 'static) -> io::Result<Self> {
        let listener = TcpListener::bind(here)?;
        let forwarder = Self { here: listener.local_addr()?, over: Arc::default() };
        let over = forwarder.over.clone();
        let there = Arc::new(there);
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                if over.load(Ordering::Relaxed) {
                    return;
                }
                let there = there.clone();
                std::thread::spawn(move || stream.and_then(|stream| pass_on(stream, there())));
            }
        });
        Ok(forwarder)
    }
}

impl Drop for Forwarder {
    fn drop(&mut self) {
        self.over.store(true, Ordering::Relaxed);
        let _ = TcpStream::connect_timeout(&self.here, Duration::from_millis(500)); // wakes it up, to see that it is over
    }
}

fn pass_on(here: TcpStream, there: Option<SocketAddr>) -> io::Result<()> {
    let there = TcpStream::connect_timeout(&there.ok_or(io::ErrorKind::NotFound)?, PATIENCE)?;
    there.set_read_timeout(Some(SILENCE))?;
    here.set_nodelay(true)?;
    there.set_nodelay(true)?;
    let (from, to) = (here.try_clone()?, there.try_clone()?);
    std::thread::spawn(move || copy(from, to));
    copy(there, here);
    Ok(())
}

fn copy(mut from: TcpStream, mut to: TcpStream) {
    let mut piece = [0; 16 * 1024];
    while let Ok(length) = from.read(&mut piece) {
        if length == 0 || to.write_all(&piece[..length]).is_err() {
            break;
        }
    }
    // Both ways end together. Browsers do not close one half and go on with the other.
    let _ = from.shutdown(Shutdown::Both);
    let _ = to.shutdown(Shutdown::Both);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ask::{ask, tests::serve, PATIENCE};

    const ANY: SocketAddr = SocketAddr::new(std::net::IpAddr::V4(std::net::Ipv4Addr::LOCALHOST), 0);

    #[test]
    fn passes_everything_on_and_ends() {
        let (there, asked) = serve("HTTP/1.1 200 OK\r\n\r\nhello");
        let forwarder = Forwarder::start(ANY, move || Some(there)).unwrap();
        let here = forwarder.here;
        assert_eq!(ask(here, PATIENCE, None, "/x", None).unwrap().body, "hello");
        assert!(asked.recv().unwrap().starts_with("GET /x "));
        drop(forwarder);
        let free = (0..50).any(|_| {
            std::thread::sleep(Duration::from_millis(20));
            TcpListener::bind(here).is_ok()
        });
        assert!(free, "the place is free again, for a server of its own");
    }

    #[test]
    fn nobody_there() {
        let forwarder = Forwarder::start(ANY, || None).unwrap();
        assert!(ask(forwarder.here, PATIENCE, None, "/", None).is_ok_and(|r| r.status == 0) || ask(forwarder.here, PATIENCE, None, "/", None).is_err());
    }
}
