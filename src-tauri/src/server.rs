//! One question to the server before its page is opened: is this a PC bang server at all?

use std::io::{self, Read, Write};
use std::net::{TcpStream, ToSocketAddrs, UdpSocket};
use std::time::Duration;

const PATIENCE: Duration = Duration::from_secs(2);

pub fn answers(address: &str) -> bool {
    ask(address).is_ok_and(|reply| reply.contains("\"app\":\"pcbang\""))
}

fn ask(address: &str) -> io::Result<String> {
    // A name can stand for several addresses, and Windows lists the IPv6 one first, even for
    // `localhost`. The server listens on IPv4.
    let mut targets: Vec<_> = address.to_socket_addrs()?.collect();
    targets.sort_by_key(|target| target.is_ipv6());
    let mut stream = targets.iter().find_map(|target| TcpStream::connect_timeout(target, PATIENCE).ok()).ok_or(io::ErrorKind::NotConnected)?;
    stream.set_read_timeout(Some(PATIENCE))?;
    // In one piece: `write!` straight into the stream would send a packet for every part.
    stream.write_all(format!("GET /api/ping HTTP/1.1\r\nHost: {address}\r\nConnection: close\r\n\r\n").as_bytes())?;
    let mut reply = Vec::new();
    stream.take(8192).read_to_end(&mut reply)?;
    Ok(String::from_utf8_lossy(&reply).into_owned())
}

/// The hardware address of the network card that reaches the server, so the counter can wake this
/// PC later. Empty if it cannot be found.
pub fn mac(address: &str) -> String {
    // Connecting a UDP socket sends nothing. It only picks the network card.
    let card = UdpSocket::bind("0.0.0.0:0").and_then(|s| s.connect(address).and_then(|()| s.local_addr()));
    card.ok().and_then(|a| hardware_address(a.ip())).unwrap_or_default()
}

#[cfg(windows)]
fn hardware_address(ip: std::net::IpAddr) -> Option<String> {
    use windows::Win32::NetworkManagement::IpHelper::{
        GetAdaptersAddresses, GAA_FLAG_SKIP_ANYCAST, GAA_FLAG_SKIP_DNS_SERVER, GAA_FLAG_SKIP_MULTICAST, IP_ADAPTER_ADDRESSES_LH,
    };
    use windows::Win32::Networking::WinSock::{AF_INET, SOCKADDR_IN};

    let std::net::IpAddr::V4(ip) = ip else { return None };
    let mut size = 64 * 1024u32;
    let mut buffer = vec![0u64; size as usize / 8]; // u64 for alignment
    let flags = GAA_FLAG_SKIP_ANYCAST | GAA_FLAG_SKIP_MULTICAST | GAA_FLAG_SKIP_DNS_SERVER;
    // SAFETY: the buffer outlives every pointer read from it, and Windows terminates both lists with null.
    unsafe {
        if GetAdaptersAddresses(AF_INET.0 as u32, flags, None, Some(buffer.as_mut_ptr().cast()), &mut size) != 0 {
            return None;
        }
        let mut adapter = buffer.as_ptr().cast::<IP_ADAPTER_ADDRESSES_LH>();
        while let Some(a) = adapter.as_ref() {
            let mut unicast = a.FirstUnicastAddress;
            while let Some(u) = unicast.as_ref() {
                let socket = u.Address.lpSockaddr.cast::<SOCKADDR_IN>().read_unaligned();
                if socket.sin_family == AF_INET && u32::from_be(socket.sin_addr.S_un.S_addr) == u32::from(ip) {
                    let bytes = &a.PhysicalAddress[..(a.PhysicalAddressLength as usize).min(a.PhysicalAddress.len())];
                    return (bytes.len() == 6).then(|| bytes.iter().map(|b| format!("{b:02X}")).collect::<Vec<_>>().join(":"));
                }
                unicast = u.Next;
            }
            adapter = a.Next;
        }
    }
    None
}

#[cfg(not(windows))]
fn hardware_address(_: std::net::IpAddr) -> Option<String> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    fn serve(reply: &'static str) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap().to_string();
        std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let _ = stream.read(&mut [0; 1024]);
            let _ = stream.write_all(reply.as_bytes());
        });
        address
    }

    #[test]
    fn only_a_pc_bang_server_counts() {
        assert!(answers(&serve("HTTP/1.1 200 OK\r\n\r\n{\"app\":\"pcbang\",\"version\":\"0.1.0\"}")));
        assert!(!answers(&serve("HTTP/1.1 200 OK\r\n\r\n<title>Router login</title>")));
        assert!(!answers(&serve("")));
        assert!(!answers("127.0.0.1:1"));
        assert!(!answers("no-port"));
    }

    #[test]
    fn a_server_on_this_pc_is_found_by_name() {
        assert!(answers(&serve("HTTP/1.1 200 OK\r\n\r\n{\"app\":\"pcbang\"}").replace("127.0.0.1", "localhost")));
    }
}
