//! Other PCs with a PC bang, as far as Tailscale knows them.

use std::net::{IpAddr, SocketAddr, ToSocketAddrs};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::ask::ask;
use crate::server::PORT;

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Other {
    /// Where it is, as `join` wants it.
    pub at: String,
    pub name: String,
    /// Both have to be the same version, except for its last number.
    pub fits: bool,
}

#[derive(Debug, PartialEq)]
pub enum There {
    /// The version of its server.
    Open(String),
    Nobody,
    /// A server that is no PC bang for joining, or something else entirely.
    Stranger,
}

/// Those that are open right now. Asks all at the same time.
pub fn look() -> Vec<Other> {
    let peers = tailscale().map(|status| peers(&status)).unwrap_or_default();
    let mut others: Vec<Other> = std::thread::scope(|scope| {
        let asked: Vec<_> = peers.into_iter().map(|(name, at)| scope.spawn(move || match ask_at(SocketAddr::new(at, PORT)) {
            There::Open(version) => Some(Other { at: at.to_string(), name, fits: fits(&version) }),
            _ => None,
        })).collect();
        asked.into_iter().filter_map(|answer| answer.join().ok().flatten()).collect()
    });
    others.sort_by(|a, b| a.name.cmp(&b.name));
    others
}

pub fn ask_at(address: SocketAddr) -> There {
    // Through a relay of Tailscale the way can be long.
    let Ok(reply) = ask(address, Duration::from_secs(3), None, "/api/ping", None) else { return There::Nobody };
    #[derive(Deserialize)]
    struct Ping {
        app: String,
        version: String,
        host: Option<u32>,
    }
    match serde_json::from_str::<Ping>(&reply.body) {
        Ok(Ping { app, version, host: Some(_) }) if app == "pcbang" => There::Open(version),
        _ => There::Stranger,
    }
}

pub fn fits(version: &str) -> bool {
    let main = |version: &str| version.rsplit_once('.').map(|(main, _)| main.to_owned());
    main(version) == main(env!("CARGO_PKG_VERSION"))
}

/// What somebody typed or pasted: a name, an address, or all of `http://100.101.102.103:8787/counter`.
pub fn place(typed: &str) -> Option<String> {
    let text = typed.trim();
    let text = text.split_once("://").map_or(text, |(_, rest)| rest);
    let text = text.split(['/', ':', '?', '#']).next()?;
    let fine = !text.is_empty() && text.len() <= 253 && text.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'));
    fine.then(|| text.to_owned())
}

pub fn address(place: &str) -> Option<SocketAddr> {
    (place, PORT).to_socket_addrs().ok()?.find(SocketAddr::is_ipv4)
}

/// Tailscale brings along a program that tells all this.
fn tailscale() -> Option<serde_json::Value> {
    let program = PathBuf::from(std::env::var_os("ProgramFiles")?).join("Tailscale").join("tailscale.exe");
    let mut command = Command::new(program);
    command.args(["status", "--json"]).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut command, 0x0800_0000); // no console window
    let mut child = command.spawn().ok()?;
    let mut output = child.stdout.take()?;
    let reader = std::thread::spawn(move || serde_json::from_reader(&mut output).ok());
    let start = Instant::now();
    while child.try_wait().ok()?.is_none() {
        if start.elapsed() > Duration::from_secs(5) {
            let _ = child.kill();
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    reader.join().ok()?
}

/// The other Windows PCs that are online: their names and addresses.
fn peers(status: &serde_json::Value) -> Vec<(String, IpAddr)> {
    let peers = status["Peer"].as_object().into_iter().flat_map(|peers| peers.values());
    let there = peers.filter(|p| p["OS"] == "windows" && p["Online"] == true);
    there
        .filter_map(|p| {
            let addresses = p["TailscaleIPs"].as_array()?.iter().filter_map(|a| a.as_str()?.parse::<IpAddr>().ok());
            Some((p["HostName"].as_str()?.to_owned(), addresses.into_iter().find(IpAddr::is_ipv4)?))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ask::tests::serve;

    #[test]
    fn tailscale_knows_the_others() {
        let status = serde_json::json!({
            "BackendState": "Running",
            "Self": { "HostName": "ME", "OS": "windows", "TailscaleIPs": ["100.64.0.1"], "Online": true },
            "Peer": {
                "nodekey:a": { "HostName": "GAMING-PC", "OS": "windows", "TailscaleIPs": ["fd7a:115c:a1e0::2", "100.64.0.2"], "Online": true },
                "nodekey:b": { "HostName": "iPad", "OS": "iOS", "TailscaleIPs": ["100.64.0.3"], "Online": true },
                "nodekey:c": { "HostName": "OLD-PC", "OS": "windows", "TailscaleIPs": ["100.64.0.4"], "Online": false },
                "nodekey:d": { "HostName": "NO-ADDRESS", "OS": "windows", "TailscaleIPs": null, "Online": true },
            },
        });
        assert_eq!(peers(&status), [("GAMING-PC".to_owned(), "100.64.0.2".parse().unwrap())]);
        assert!(peers(&serde_json::json!({ "BackendState": "Stopped", "Peer": null })).is_empty());
    }

    #[test]
    fn who_answers() {
        let at = |body: &'static str| ask_at(serve(body).0);
        assert_eq!(at("HTTP/1.1 200 OK\r\n\r\n{\"app\":\"pcbang\",\"version\":\"0.4.1\",\"name\":{},\"host\":7}"), There::Open("0.4.1".into()));
        assert_eq!(at("HTTP/1.1 200 OK\r\n\r\n{\"app\":\"pcbang\",\"version\":\"0.3.0\",\"only\":7}"), There::Stranger);
        assert_eq!(at("HTTP/1.1 200 OK\r\n\r\n{\"app\":\"pcbang\",\"version\":\"0.4.0\",\"host\":null}"), There::Stranger);
        assert_eq!(at("HTTP/1.1 200 OK\r\n\r\n<title>A printer</title>"), There::Stranger);
        assert_eq!(ask_at(SocketAddr::from(([127, 0, 0, 1], 1))), There::Nobody);
    }

    #[test]
    fn versions_that_fit() {
        let (main, _) = env!("CARGO_PKG_VERSION").rsplit_once('.').unwrap();
        assert!(fits(&format!("{main}.99")) && !fits("0.3.0") && !fits("") && !fits("x"));
    }

    #[test]
    fn whatever_somebody_types() {
        for text in ["100.64.0.2", " http://100.64.0.2:8787 ", "100.64.0.2:8787", "http://100.64.0.2:8787/counter?x#y"] {
            assert_eq!(place(text).as_deref(), Some("100.64.0.2"), "{text}");
        }
        assert_eq!(place("gaming-pc").as_deref(), Some("gaming-pc"));
        for text in ["", "http://", "a b", "\"; calc", "가"] {
            assert_eq!(place(text), None, "{text}");
        }
        assert_eq!(address("127.0.0.1"), Some(SocketAddr::from(([127, 0, 0, 1], PORT))));
    }
}
