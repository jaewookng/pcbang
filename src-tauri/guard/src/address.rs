//! Where a counter is, as somebody types it in, and the way there.

use std::io;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpStream, ToSocketAddrs};
use std::time::Duration;

/// A counter that is not behind a proxy listens here.
pub const PORT: u16 = 8787;

#[derive(Clone, Debug, PartialEq)]
pub struct Address {
    pub secure: bool,
    pub host: String,
    pub port: u16,
}

impl Address {
    /// Such as `https://play.example.com`, `play.example.com`, `100.64.0.5:8787` or the name of a PC at home. Without a
    /// word about it, the internet is encrypted and home is not.
    pub fn read(text: &str) -> Option<Self> {
        let text = text.trim();
        let (scheme, rest) = match text.split_once("://") {
            Some((scheme, rest)) => (Some(scheme.to_ascii_lowercase()), rest),
            None => (None, text),
        };
        let place = rest.split(['/', '?', '#']).next()?;
        let (host, port) = match place.rsplit_once(':') {
            Some((host, port)) if !host.contains(':') || host.ends_with(']') => (host, Some(port.parse().ok()?)),
            _ => (place, None),
        };
        let host = host.trim_start_matches('[').trim_end_matches(']').to_ascii_lowercase();
        let fine = |c: char| c.is_alphanumeric() || matches!(c, '-' | '.' | ':' | '_');
        if host.is_empty() || !host.chars().all(fine) {
            return None;
        }
        let at_home = host.parse::<IpAddr>().is_ok() || !host.contains('.') || [".local", ".lan", ".home"].iter().any(|end| host.ends_with(end));
        let secure = match scheme.as_deref() {
            Some("https" | "wss") => true,
            Some("http" | "ws") => false,
            Some(_) => return None,
            None => port == Some(443) || (port.is_none() && !at_home),
        };
        Some(Self { secure, port: port.unwrap_or(if secure { 443 } else { PORT }), host })
    }

    pub fn url(&self) -> String {
        let host = if self.host.contains(':') { format!("[{}]", self.host) } else { self.host.clone() };
        format!("{}://{host}:{}/ws/pc", if self.secure { "wss" } else { "ws" }, self.port)
    }

    /// Whoever listens in would learn the key of this PC. So without encryption it only talks to places that are not
    /// on the internet: at home, and in a network such as Tailscale, which encrypts everything by itself.
    pub fn reach(&self) -> Result<TcpStream, &'static str> {
        let all: Vec<SocketAddr> = (self.host.as_str(), self.port).to_socket_addrs().map_err(|_| "away")?.collect();
        let mut fine = all.iter().filter(|a| self.secure || is_private(a.ip())).peekable();
        if fine.peek().is_none() {
            return Err(if all.is_empty() { "away" } else { "insecure" });
        }
        let found = fine.take(4).find_map(|address| open(address).ok());
        found.ok_or("away")
    }
}

fn open(address: &SocketAddr) -> io::Result<TcpStream> {
    let stream = TcpStream::connect_timeout(address, Duration::from_secs(8))?;
    stream.set_nodelay(true)?;
    Ok(stream)
}

fn is_private(address: IpAddr) -> bool {
    match address.to_canonical() {
        IpAddr::V4(a) => {
            let carrier = a & Ipv4Addr::new(255, 192, 0, 0) == Ipv4Addr::new(100, 64, 0, 0);
            a.is_private() || a.is_loopback() || a.is_link_local() || carrier
        }
        IpAddr::V6(a) => a.is_loopback() || a.is_unique_local() || a.is_unicast_link_local(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn as_somebody_types_it() {
        for (text, url) in [
            ("https://play.example.com", "wss://play.example.com:443/ws/pc"),
            (" Play.Example.com/ ", "wss://play.example.com:443/ws/pc"),
            ("https://play.example.com/counter?x=1", "wss://play.example.com:443/ws/pc"),
            ("play.example.com:8787", "ws://play.example.com:8787/ws/pc"),
            ("play.example.com:443", "wss://play.example.com:443/ws/pc"),
            ("http://192.0.2.7:8787", "ws://192.0.2.7:8787/ws/pc"),
            ("192.0.2.7", "ws://192.0.2.7:8787/ws/pc"),
            ("http://192.0.2.7", "ws://192.0.2.7:8787/ws/pc"),
            ("PC-1", "ws://pc-1:8787/ws/pc"),
            ("pc.local", "ws://pc.local:8787/ws/pc"),
            ("http://[2001:db8::7]:8787/", "ws://[2001:db8::7]:8787/ws/pc"),
            ("2001:db8::7", "ws://[2001:db8::7]:8787/ws/pc"),
        ] {
            assert_eq!(Address::read(text).map(|a| a.url()).as_deref(), Some(url), "{text}");
        }
        for text in ["", "  ", "https://", "ftp://x.example.com", "x y", "a:b", "x:99999", "user@x.example.com", ":8787"] {
            assert_eq!(Address::read(text), None, "{text}");
        }
    }

    #[test]
    fn not_over_the_internet_without_encryption() {
        for private in ["10.1.2.3", "172.16.0.1", "192.168.0.9", "100.64.0.1", "100.127.255.254", "127.0.0.1", "::1", "fd7a:115c:a1e0::1", "::ffff:10.0.0.1"] {
            assert!(is_private(private.parse().unwrap()), "{private}");
        }
        for public in ["192.0.2.7", "100.128.0.1", "100.63.0.1", "172.32.0.1", "2001:db8::1", "::ffff:192.0.2.7"] {
            assert!(!is_private(public.parse().unwrap()), "{public}");
        }
        assert_eq!(Address::read("http://192.0.2.7:8787").unwrap().reach().err(), Some("insecure"));
        assert_eq!(Address::read("127.0.0.1:1").unwrap().reach().err(), Some("away"));
    }
}
